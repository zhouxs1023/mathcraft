//! C/C++ Foreign Function Interface.
//!
//! Exposes a flat, `extern "C"` API surface using opaque handles and
//! `MathStatus` error codes.  All types are `cbindgen`-compatible for
//! automatic C header generation.
//!
//! ## Module layout
//!
//! | Module | Contents |
//! |--------|----------|
//! | `types` | `MathStatus` error enum and primitive C-compatible types |
//! | `c_api` | Synchronous DAG building, simplification, JIT compile/execute |
//! | `jit_context` | Persistent `MathJitContext` handle (amortises Cranelift init) |
//! | `async_bridge` | Fiber-backed async variants: simplify, compile, eval |
//!
//! ## API stability tiers
//!
//! **Canonical (preferred):** `*_v2` functions return `MathStatus` and write
//! their output through an `out_*` pointer.  New code should use these.
//!
//! **Legacy (deprecated):** the non-suffixed variants (`math_dag_add`, etc.)
//! return `u32::MAX` or `0.0` on error — ambiguous when `0` is a valid result.
//! They are retained for ABI compatibility and will not be removed before a
//! major version bump.

pub mod async_bridge;
pub mod c_api;
pub mod jit_context;
pub mod types;

pub use async_bridge::{
    // Compile async (simplify + JIT compile)
    MathAsyncCompileHandle,
    // Eval async (simplify + JIT compile + execute)
    MathAsyncEvalHandle,
    // Simplify async
    MathAsyncHandle,
    math_async_compile_join,
    math_async_eval_join,
    math_async_join,
    math_dag_compile_async,
    math_dag_eval_async,
    math_dag_simplify_async,
};
pub use c_api::{
    // ── Custom batch operators ───────────────────────────────────────────
    MathBatchOpCallback,
    // ── Type definitions ──────────────────────────────────────────────────
    MathEGraphConfig,
    MathEGraphRuleCallback,
    MathKind,
    MathNodeDesc,
    MathRuleCallback,
    MathRuleRegistry,
    MathSimplifyConfig,

    math_batch_op_register,
    math_batch_op_unregister,

    // ── Binary operators (legacy, deprecated) ─────────────────────────────
    math_dag_add,
    // ── Binary operators (canonical _v2) ──────────────────────────────────
    math_dag_add_v2,
    // ── Batch build (reduced FFI overhead) ───────────────────────────────
    math_dag_batch_build,
    math_dag_call_fn, // legacy

    math_dag_call_fn_v2,
    math_dag_compile,             // legacy (still returns MathStatus)
    math_dag_compile_batch,       // compiles 2-row ILP-vectorised version
    math_dag_compile_batch_f64x4, // compiles 4-row (2×F64X2) vectorised version
    math_dag_compile_batch_f64x8, // compiles 8-row (4×F64X2 ILP-8) vectorised version

    // ── JIT compile / execute (canonical) ───────────────────────────────
    math_dag_compile_v2,
    math_dag_constant,

    math_dag_constant_v2,

    math_dag_div,
    math_dag_div_v2,
    // ── E-graph equality saturation ──────────────────────────────────────
    math_dag_egraph_saturate_extract,

    math_dag_execute, // legacy (returns f64, 0.0 on error)

    math_dag_execute_batch,          // dispatches the vectorised batch fn
    math_dag_execute_batch_parallel, // multi-core dtact-fiber dispatch
    // ── Bulk / batch evaluation (amortises FFI overhead) ─────────────────
    math_dag_execute_bulk, // scalar JIT fn called in a tight Rust loop
    math_dag_execute_v2,
    math_dag_free,

    math_dag_get_packed,

    // ── Function nodes ────────────────────────────────────────────────────
    math_dag_intern_function,
    math_dag_mod,

    math_dag_mod_v2,

    math_dag_mul,
    math_dag_mul_v2,
    // ── Unary operators (legacy, deprecated) ─────────────────────────────
    math_dag_neg,

    // ── Unary operators (canonical _v2) ───────────────────────────────────
    math_dag_neg_v2,

    // ── DAG lifecycle ─────────────────────────────────────────────────────
    math_dag_new,
    // ── Expression parsing ────────────────────────────────────────────────
    math_dag_parse,

    math_dag_pow,
    math_dag_pow_v2,
    math_dag_simplify, // legacy

    // ── Simplification ───────────────────────────────────────────────────
    math_dag_simplify_v2,
    math_dag_simplify_with_config,
    math_dag_simplify_with_egraph,
    math_dag_simplify_with_rules,
    math_dag_sub,
    math_dag_sub_v2,
    // ── Leaf nodes (legacy, deprecated — u32::MAX sentinel) ───────────────
    math_dag_variable,
    // ── Leaf nodes (canonical _v2 — preferred) ────────────────────────────
    math_dag_variable_v2,
    // ── JIT custom function registration ─────────────────────────────────
    math_jit_register_fn_1,
    math_jit_register_fn_2,
    math_jit_register_fn_3,

    math_rule_register,
    math_rule_registry_free,
    // ── C-side rewrite rule registry ─────────────────────────────────────
    math_rule_registry_new,
};
pub use jit_context::{math_dag_compile_with_ctx, math_jit_context_free, math_jit_context_new};
pub use types::MathStatus;

// Re-export the JIT-gated compile-with-opts and its config type.
#[cfg(feature = "cranelift-jit")]
pub use c_api::{MathOptConfig, math_dag_compile_with_opts};

// ── Unified custom-operator registry (Rust + C FFI) ──────────────────────
pub use c_api::{
    // Opaque handle for C callers.
    MathCustomOpRegistry,
    // Rule attachment.
    math_custom_op_add_egraph_rule,
    math_custom_op_add_simplify_rule,
    // Operator registration.
    math_custom_op_register_fn1,
    math_custom_op_register_fn2,
    math_custom_op_register_fn3,
    // Lifecycle.
    math_custom_op_registry_free,
    math_custom_op_registry_new,
    // Pipeline integration.
    math_dag_compile_with_custom_ops,
    math_dag_egraph_with_custom_ops,
    math_dag_simplify_with_custom_ops,
};
