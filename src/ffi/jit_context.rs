//! Persistent JIT compilation context exposed over the C ABI.
//!
//! `math_dag_compile` in `c_api` constructs a fresh `JitCompiler` on
//! every call — paying Cranelift initialisation cost (ISA detection +
//! JIT module setup) each time. This module exposes an opaque
//! `MathJitContext` handle that wraps a long-lived `JitCompiler`, letting
//! callers amortise that cost across many compile calls.
//!
//! Typical usage from C:
//! ```c
//! MathJitContext *ctx = math_jit_context_new();
//! void *fn_ptr = NULL;
//! MathStatus s = math_dag_compile_with_ctx(ctx, builder, root_id, &fn_ptr);
//! if (s == MATH_SUCCESS) { double r = ((double(*)(const double*))fn_ptr)(vars); }
//! math_jit_context_free(ctx);
//! ```

#![allow(unsafe_code)]
#![allow(clippy::not_unsafe_ptr_arg_deref)]

use std::os::raw::c_void;

use crate::dag::builder::DagBuilder;
use crate::ffi::types::MathStatus;

#[cfg(feature = "cranelift-jit")]
use std::sync::{Mutex, OnceLock};

// =========================================================================
// JIT-enabled build
// =========================================================================

/// Opaque persistent JIT context. Holds the Cranelift `JitCompiler` so it
/// can be reused across multiple `math_dag_compile_with_ctx` calls without
/// re-paying the per-call ISA detection / module initialisation cost.
#[cfg(feature = "cranelift-jit")]
pub struct MathJitContext {
    compiler: crate::jit::compiler::JitCompiler,
}

/// Process-level shared JIT context.
///
/// `math_dag_compile` routes here instead of creating a fresh `JitCompiler`
/// on every call. Cranelift ISA detection and module setup happen exactly
/// once, on first use. `JitCompiler` is `!Sync` so we wrap in `Mutex`.
#[cfg(feature = "cranelift-jit")]
static GLOBAL_JIT_CTX: OnceLock<Mutex<MathJitContext>> = OnceLock::new();

/// Returns a reference to the process-level `Mutex<MathJitContext>`,
/// initialising it on first call.
#[cfg(feature = "cranelift-jit")]
pub(crate) fn global_jit_ctx() -> &'static Mutex<MathJitContext> {
    GLOBAL_JIT_CTX.get_or_init(|| {
        Mutex::new(MathJitContext {
            compiler: crate::jit::compiler::JitCompiler::new(),
        })
    })
}

/// Implementation block — internal access used by `c_api.rs`.
#[cfg(feature = "cranelift-jit")]
impl MathJitContext {
    /// Returns a mutable reference to the underlying `JitCompiler`.
    #[inline]
    pub(crate) const fn compiler_mut(&mut self) -> &mut crate::jit::compiler::JitCompiler {
        &mut self.compiler
    }
}

/// Creates a new persistent JIT context.
///
/// Returns a raw pointer to the context, or NULL if construction panicked.
/// The caller must free the returned context with [`math_jit_context_free`].
#[cfg(feature = "cranelift-jit")]
#[unsafe(no_mangle)]
pub extern "C" fn math_jit_context_new() -> *mut MathJitContext {
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        Box::into_raw(Box::new(MathJitContext {
            compiler: crate::jit::compiler::JitCompiler::new(),
        }))
    }));
    result.unwrap_or(std::ptr::null_mut())
}

/// Frees a persistent JIT context previously created by
/// [`math_jit_context_new`]. Passing NULL is a safe no-op.
#[cfg(feature = "cranelift-jit")]
#[unsafe(no_mangle)]
pub extern "C" fn math_jit_context_free(ctx: *mut MathJitContext) {
    if ctx.is_null() {
        return;
    }
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let _ = unsafe { Box::from_raw(ctx) };
    }));
}

/// Compiles a DAG expression using a persistent JIT context.
///
/// Reuses the Cranelift module stored in `ctx`, skipping the per-call
/// ISA detection + module setup that `math_dag_compile` pays. On
/// `Success`, writes the compiled function pointer to `*out_fn`.
#[cfg(feature = "cranelift-jit")]
#[unsafe(no_mangle)]
pub extern "C" fn math_dag_compile_with_ctx(
    ctx: *mut MathJitContext,
    builder: *mut DagBuilder,
    root: u32,
    out_fn: *mut *mut c_void,
) -> MathStatus {
    if ctx.is_null() || builder.is_null() || out_fn.is_null() {
        return MathStatus::NullPointer;
    }
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let ctx_ref = unsafe { &mut *ctx };
        let builder_ref = unsafe { &mut *builder };
        let root_id = crate::dag::node::DagNodeId::new(root);
        let ast = crate::ast::convert::dag_to_ast(builder_ref.arena(), root_id);
        ctx_ref
            .compiler_mut()
            .compile(&ast)
            .map_or(MathStatus::CompilationError, |compiled_fn| {
                unsafe { *out_fn = compiled_fn as *mut c_void };
                MathStatus::Success
            })
    }));
    result.unwrap_or(MathStatus::Panic)
}

// =========================================================================
// Non-JIT stubs
// =========================================================================

/// Opaque persistent JIT context. Dummy definition for non-JIT builds.
#[cfg(not(feature = "cranelift-jit"))]
pub struct MathJitContext;

/// Stub for non-JIT builds: always returns NULL.
#[cfg(not(feature = "cranelift-jit"))]
#[unsafe(no_mangle)]
pub extern "C" fn math_jit_context_new() -> *mut MathJitContext {
    std::ptr::null_mut()
}

/// Stub for non-JIT builds: no-op.
#[cfg(not(feature = "cranelift-jit"))]
#[unsafe(no_mangle)]
pub extern "C" fn math_jit_context_free(_ctx: *mut MathJitContext) {}

/// Stub for non-JIT builds: always returns `CompilationError`.
#[cfg(not(feature = "cranelift-jit"))]
#[unsafe(no_mangle)]
pub extern "C" fn math_dag_compile_with_ctx(
    _ctx: *mut MathJitContext,
    _builder: *mut DagBuilder,
    _root: u32,
    _out_fn: *mut *mut c_void,
) -> MathStatus {
    MathStatus::CompilationError
}

// =========================================================================
// Tests
// =========================================================================

#[cfg(all(test, feature = "cranelift-jit"))]
mod tests {
    use super::*;
    use crate::dag::builder::DagBuilder;
    use crate::parser::expr::parse_expression;

    #[test]
    fn jit_context_compile_and_execute() {
        let ctx = math_jit_context_new();
        assert!(!ctx.is_null());

        let mut b = DagBuilder::new();
        let _id = parse_expression("x + 1.0", &mut b).expect("parse");
        let builder_ptr: *mut DagBuilder = &mut b;

        // Compile with the persistent context.
        let mut fn_ptr: *mut c_void = std::ptr::null_mut();
        let status =
            math_dag_compile_with_ctx(ctx, builder_ptr, b.arena().len() as u32 - 1, &mut fn_ptr);
        assert_eq!(status, MathStatus::Success);
        assert!(!fn_ptr.is_null());

        math_jit_context_free(ctx);
    }

    #[test]
    fn null_context_returns_null_pointer_status() {
        let mut b = DagBuilder::new();
        let _ = b.variable("x");
        let mut fn_ptr: *mut c_void = std::ptr::null_mut();
        let status = math_dag_compile_with_ctx(std::ptr::null_mut(), &mut b, 0, &mut fn_ptr);
        assert_eq!(status, MathStatus::NullPointer);
    }
}
