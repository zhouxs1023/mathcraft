# Implemented functions by source folder

Generated from `src/**/*.rs` by scanning function definitions with a body. Test modules (`#[cfg(test)]`) are excluded. Line numbers refer to the current working tree.

Total: **1904** functions in **21** folders.

## Summary

| folder | functions |
|--------|-----------|
| `asm_presets` | 25 |
| `ast` | 40 |
| `bin` | 11 |
| `custom` | 26 |
| `dag` | 129 |
| `egraph` | 30 |
| `error` | 1 |
| `ffi` | 121 |
| `gpu` | 6 |
| `heuristic` | 42 |
| `jit` | 51 |
| `parallel` | 33 |
| `parser` | 31 |
| `rubi` | 192 |
| `runtime` | 15 |
| `simd` | 58 |
| `storage` | 35 |
| `symbolic` | 944 |
| `tensor` | 70 |
| `util` | 2 |
| `zerocopy` | 42 |

## `asm_presets` (25)

### `asm_presets/abs_f64x2.rs`

- `pub fn apply(inp: &[f64; 2], out: &mut [f64; 2])` (line 20)
- `pub unsafe fn apply_neon(inp: &[f64; 2], out: &mut [f64; 2])` (line 92)

### `asm_presets/abs_f64x4.rs`

- `pub fn apply(inp: &[f64], out: &mut [f64])` (line 21)

### `asm_presets/add_f64x2.rs`

- `pub fn apply(lhs: &[f64; 2], rhs: &[f64; 2], out: &mut [f64; 2])` (line 13)
- `pub unsafe fn apply_neon(lhs: &[f64; 2], rhs: &[f64; 2], out: &mut [f64; 2])` (line 88)

### `asm_presets/add_f64x4.rs`

- `pub fn apply(lhs: &[f64], rhs: &[f64], out: &mut [f64])` (line 22)

### `asm_presets/cmp_eq_f64x4.rs`

- `pub fn apply(lhs: &[f64], rhs: &[f64], mask: &mut [u8])` (line 24)

### `asm_presets/coef_merge_f64x4.rs`

- `pub fn apply(c1: &[f64], c2: &[f64], x: &[f64], y: &[f64], out: &mut [f64])` (line 22)

### `asm_presets/div_f64x2.rs`

- `pub fn apply(lhs: &[f64; 2], rhs: &[f64; 2], out: &mut [f64; 2])` (line 15)
- `pub unsafe fn apply_neon(lhs: &[f64; 2], rhs: &[f64; 2], out: &mut [f64; 2])` (line 90)

### `asm_presets/div_f64x4.rs`

- `pub fn apply(lhs: &[f64], rhs: &[f64], out: &mut [f64])` (line 16)

### `asm_presets/fma_f64x4.rs`

- `pub fn apply(a: &[f64], b: &[f64], c: &[f64], out: &mut [f64])` (line 22)

### `asm_presets/hash_u64x2_aesni.rs`

- `pub fn apply(lhs: u64, rhs: u64) -> (u64, u64)` (line 32)

### `asm_presets/mul_f64x2.rs`

- `pub fn apply(lhs: &[f64; 2], rhs: &[f64; 2], out: &mut [f64; 2])` (line 13)
- `pub unsafe fn apply_neon(lhs: &[f64; 2], rhs: &[f64; 2], out: &mut [f64; 2])` (line 88)

### `asm_presets/mul_f64x4.rs`

- `pub fn apply(lhs: &[f64], rhs: &[f64], out: &mut [f64])` (line 18)

### `asm_presets/neg_f64x2.rs`

- `pub fn apply(inp: &[f64; 2], out: &mut [f64; 2])` (line 20)
- `pub unsafe fn apply_neon(inp: &[f64; 2], out: &mut [f64; 2])` (line 92)

### `asm_presets/neg_f64x4.rs`

- `pub fn apply(inp: &[f64], out: &mut [f64])` (line 24)

### `asm_presets/sqrt_f64x2.rs`

- `pub fn apply(inp: &[f64; 2], out: &mut [f64; 2])` (line 15)
- `pub unsafe fn apply_neon(inp: &[f64; 2], out: &mut [f64; 2])` (line 81)

### `asm_presets/sqrt_f64x4.rs`

- `pub fn apply(inp: &[f64], out: &mut [f64])` (line 16)

### `asm_presets/sub_f64x2.rs`

- `pub fn apply(lhs: &[f64; 2], rhs: &[f64; 2], out: &mut [f64; 2])` (line 13)
- `pub unsafe fn apply_neon(lhs: &[f64; 2], rhs: &[f64; 2], out: &mut [f64; 2])` (line 88)

### `asm_presets/sub_f64x4.rs`

- `pub fn apply(lhs: &[f64], rhs: &[f64], out: &mut [f64])` (line 14)

## `ast` (40)

### `ast/convert.rs`

- `pub fn dag_to_ast(arena: &DagArena, root: DagNodeId) -> AstProjection` (line 54)
- `fn push_dag_frame( arena: &DagArena, projection: &mut AstProjection, stack: &mut Vec<DagFrame>, child_pool: &mut Vec<usize>, dag_id: DagNodeId, ) -> bool` (line 114)
- `fn backpatch_children(projection: &mut AstProjection, ast_idx: usize, child_indices: &[usize])` (line 151)
- `pub fn ast_to_dag(ast: &AstProjection, builder: &mut DagBuilder) -> DagNodeId` (line 193)
- `fn build_dag_node( ast: &AstProjection, builder: &mut DagBuilder, idx: usize, child_ids: &[DagNodeId], ) -> DagNodeId` (line 250)
- `pub fn dag_to_ast_checked( arena: &DagArena, root: DagNodeId, ) -> Result<AstProjection, crate::error::AstError>` (line 303)

### `ast/mod.rs`

- `fn visit_variable( &mut self, _idx: usize, _sym_id: crate::dag::symbol::SymbolId, _dag_id: crate::dag::node::DagNodeId, )` (line 25)
- `fn visit_constant(&mut self, _idx: usize, _val: f64, _dag_id: crate::dag::node::DagNodeId)` (line 33)
- `fn visit_operator( &mut self, _idx: usize, _op: crate::dag::symbol::OpKind, _children: &AstChildList, _dag_id: crate::dag::node::DagNodeId, )` (line 35)
- `fn visit_function( &mut self, _idx: usize, _fn_id: crate::dag::symbol::FnId, _children: &AstChildList, _dag_id: crate::dag::node::DagNodeId, )` (line 44)
- `pub fn walk_projection<V: AstVisitor>(proj: &AstProjection, visitor: &mut V)` (line 56)

### `ast/pointer.rs`

- `RelPtr<T, O>::clone(&self) -> Self` (line 40) — impl `Clone`
- `RelPtr<T, O>::eq(&self, other: &Self) -> bool` (line 51) — impl `PartialEq`
- `RelPtr<T, O>::hash<H: std::hash::Hasher>(&self, state: &mut H)` (line 59) — impl `std::hash::Hash`
- `RelPtr<T, O>::encode<E: bincode_next::enc::Encoder>( &self, encoder: &mut E, ) -> Result<(), bincode_next::error::EncodeError>` (line 65) — impl `bincode_next::enc::Encode`
- `fn decode<D: bincode_next::de::Decoder<Context = C>>( decoder: &mut D, ) -> Result<Self, bincode_next::error::DecodeError>` (line 74)
- `fn borrow_decode<D: bincode_next::de::BorrowDecoder<'de, Context = C>>( decoder: &mut D, ) -> Result<Self, bincode_next::error::DecodeError>` (line 88)
- `RelPtr<T, O>::fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result` (line 100) — impl `fmt::Debug`
- `RelPtr<T, i64>::null() -> Self` (line 122)
- `RelPtr<T, i64>::is_null(self) -> bool` (line 131)
- `RelPtr<T, i64>::from_indices(source: usize, target: usize) -> Self` (line 141)
- `RelPtr<T, i64>::from_indices_checked(source: usize, target: usize) -> Option<Self>` (line 148)
- `RelPtr<T, i64>::resolve(self, source: usize) -> Option<usize>` (line 164)
- `RelPtr<T, i32>::null() -> Self` (line 190)
- `RelPtr<T, i32>::is_null(self) -> bool` (line 199)
- `RelPtr<T, i32>::from_indices(source: usize, target: usize) -> Self` (line 210)
- `RelPtr<T, i32>::from_indices_checked(source: usize, target: usize) -> Option<Self>` (line 217)
- `RelPtr<T, i32>::resolve(self, source: usize) -> Option<usize>` (line 236)

### `ast/projection.rs`

- `AstChildList::len(&self) -> usize` (line 48)
- `AstChildList::is_empty(&self) -> bool` (line 61)
- `AstChildList::as_slice_with_pool<'a>(&'a self, pool: &'a [RelPtr<AstNode>]) -> &'a [RelPtr<AstNode>]` (line 68)
- `AstChildList::as_slice(&self) -> &[RelPtr<AstNode>]` (line 86)
- `AstProjection::new() -> Self` (line 139)
- `AstProjection::root(&self) -> Option<&AstNode>` (line 148)
- `AstProjection::resolve(&self, source_idx: usize, ptr: RelPtr<AstNode>) -> Option<&AstNode>` (line 154)
- `AstProjection::children_pool(&self) -> &[RelPtr<AstNode>]` (line 160)
- `AstProjection::clear(&mut self)` (line 165)
- `AstProjection::len(&self) -> usize` (line 172)
- `AstProjection::is_empty(&self) -> bool` (line 178)
- `AstProjection::visit_post<V: PostOrderVisitor>(&self, visitor: &mut V)` (line 206)

## `bin` (11)

### `bin/mathcraft-calc.rs`

- `fn main()` (line 72)
- `fn run()` (line 87)
- `fn interactive()` (line 113)
- `fn command(cmd: &str, env: &mut Env) -> Flow` (line 197)
- `fn print_help()` (line 243)
- `Env::new() -> Self` (line 418)
- `Env::resolve(&self, name: &str) -> Term` (line 427)
- `Env::run(&mut self, src: &str)` (line 438)
- `Env::prepare(&mut self, src: &str) -> Prepared` (line 448)
- `Env::display(&self, term: &Term) -> Result<String, EvalError>` (line 469)
- `fn split_assignment(src: &str) -> Option<(&str, &str)>` (line 497)

## `custom` (26)

### `custom/descriptor.rs`

- `EvalFn::arity(self) -> u8` (line 70)
- `EvalFn::call(self, args: &[f64]) -> f64` (line 84)
- `SimplifyRule::clone(&self) -> Self` (line 118) — impl `Clone`
- `EGraphRule::clone(&self) -> Self` (line 137) — impl `Clone`
- `CustomOpDescriptor::clone(&self) -> Self` (line 171) — impl `Clone`
- `CustomOpDescriptor::builder( fn_id: impl Into<FnId>, name: impl Into<String>, eval_fn: EvalFn, ) -> CustomOpDescriptorBuilder` (line 200)
- `CustomOpDescriptor::arity(&self) -> u8` (line 210)
- `CustomOpDescriptorBuilder::new(fn_id: FnId, name: String, eval_fn: EvalFn) -> Self` (line 231)
- `CustomOpDescriptorBuilder::vectorizable(mut self) -> Self` (line 248)
- `CustomOpDescriptorBuilder::simplify_rule<F>(mut self, name: impl Into<String>, priority: i32, rule: F) -> Self where F: Fn(&mut DagBuilder, SymbolKind, &[DagNodeId]) -> Option<DagNodeId> + Send + Sync + 'static,` (line 259)
- `CustomOpDescriptorBuilder::egraph_rule<F>(mut self, after_builtins: bool, rule: F) -> Self where F: Fn(&mut DagBuilder, &SymbolKind, &[DagNodeId]) -> Option<DagNodeId> + Send + Sync + 'static,` (line 279)
- `CustomOpDescriptorBuilder::cost(mut self, c: f64) -> Self` (line 295)
- `CustomOpDescriptorBuilder::build(self) -> CustomOpDescriptor` (line 302)
- `CustomOpError::fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result` (line 327) — impl `std::fmt::Display`
- `CustomOpRegistry::default() -> Self` (line 388) — impl `Default`
- `CustomOpRegistry::new() -> Self` (line 396)
- `CustomOpRegistry::register(&mut self, desc: CustomOpDescriptor) -> Result<(), CustomOpError>` (line 409)
- `CustomOpRegistry::get(&self, fn_id: FnId) -> Option<&CustomOpDescriptor>` (line 423)
- `CustomOpRegistry::get_by_name(&self, name: &str) -> Option<&CustomOpDescriptor>` (line 429)
- `CustomOpRegistry::get_mut(&mut self, fn_id: FnId) -> Option<&mut CustomOpDescriptor>` (line 439)
- `CustomOpRegistry::is_vectorizable(&self, fn_id: FnId) -> bool` (line 449)
- `CustomOpRegistry::ops_iter(&self) -> impl Iterator<Item = &CustomOpDescriptor>` (line 457)
- `CustomOpRegistry::register_with_builder(&self, builder: &mut DagBuilder)` (line 465)
- `CustomOpRegistry::apply_to_jit( self: &std::sync::Arc<Self>, compiler: &mut crate::jit::compiler::JitCompiler, )` (line 479)
- `CustomOpRegistry::build_rule_registry(&self) -> RuleRegistry` (line 492)
- `CustomOpRegistry::apply_to_egraph(&self, egraph: &mut crate::egraph::egraph::EGraph<'_>)` (line 510)

## `dag` (129)

### `dag/arena.rs`

- `DagArena::new() -> Self` (line 21)
- `DagArena::alloc(&mut self, node: DagNode) -> DagNodeId` (line 26)
- `DagArena::get(&self, id: DagNodeId) -> Option<&DagNode>` (line 37)
- `DagArena::get_mut(&mut self, id: DagNodeId) -> Option<&mut DagNode>` (line 47)
- `DagArena::len(&self) -> usize` (line 56)
- `DagArena::is_empty(&self) -> bool` (line 62)
- `DagArena::clear(&mut self)` (line 67)
- `DagArena::default() -> Self` (line 73) — impl `Default`

### `dag/builder.rs`

- `DagBuilder::new() -> Self` (line 33)
- `DagBuilder::arena(&self) -> &DagArena` (line 44)
- `DagBuilder::arena_mut(&mut self) -> &mut DagArena` (line 49)
- `DagBuilder::registry(&self) -> &SymbolRegistry` (line 55)
- `DagBuilder::fn_registry(&self) -> &SymbolRegistry` (line 61)
- `DagBuilder::dedup(&self) -> &DedupMap` (line 67)
- `DagBuilder::variable(&mut self, name: &str) -> DagNodeId` (line 72)
- `DagBuilder::variable_bytes(&mut self, name_bytes: &[u8]) -> Option<DagNodeId>` (line 81)
- `DagBuilder::variable_with_sym_id(&mut self, sym_id: crate::dag::symbol::SymbolId) -> DagNodeId` (line 86)
- `DagBuilder::constant(&mut self, val: f64) -> DagNodeId` (line 100)
- `DagBuilder::add(&mut self, left: DagNodeId, right: DagNodeId) -> DagNodeId` (line 115)
- `DagBuilder::sub(&mut self, left: DagNodeId, right: DagNodeId) -> DagNodeId` (line 126)
- `DagBuilder::mul(&mut self, left: DagNodeId, right: DagNodeId) -> DagNodeId` (line 136)
- `DagBuilder::div(&mut self, left: DagNodeId, right: DagNodeId) -> DagNodeId` (line 147)
- `DagBuilder::pow(&mut self, left: DagNodeId, right: DagNodeId) -> DagNodeId` (line 157)
- `DagBuilder::modulo(&mut self, left: DagNodeId, right: DagNodeId) -> DagNodeId` (line 170)
- `DagBuilder::neg(&mut self, operand: DagNodeId) -> DagNodeId` (line 180)
- `DagBuilder::intern_function(&mut self, name: &str) -> FnId` (line 193)
- `DagBuilder::function_name(&self, fn_id: FnId) -> Option<&str>` (line 200)
- `DagBuilder::function_call(&mut self, fn_id: FnId, args: &[DagNodeId]) -> DagNodeId` (line 209)
- `DagBuilder::operator( &mut self, kind: SymbolKind, children: &[DagNodeId], flags: NodeFlags, ) -> DagNodeId` (line 214)
- `DagBuilder::select( &mut self, cond: DagNodeId, then_val: DagNodeId, else_val: DagNodeId, ) -> DagNodeId` (line 233)
- `DagBuilder::if_else( &mut self, cond: DagNodeId, then_expr: DagNodeId, else_expr: DagNodeId, ) -> DagNodeId` (line 253)
- `DagBuilder::for_loop( &mut self, init: DagNodeId, limit: DagNodeId, step: DagNodeId, body: DagNodeId, ) -> DagNodeId` (line 274)
- `DagBuilder::clear(&mut self)` (line 287)
- `DagBuilder::node_count(&self) -> usize` (line 296)
- `DagBuilder::is_empty(&self) -> bool` (line 302)
- `DagBuilder::packed_snapshot(&self) -> super::packed::PackedArenaImage` (line 317)
- `DagBuilder::for_each_node<F>(&self, mut f: F) where F: FnMut(DagNodeId, &super::node::DagNode),` (line 326)
- `DagBuilder::parse( &mut self, expr: &str, ) -> Result<super::node::DagNodeId, crate::parser::error::ParseError>` (line 347)
- `DagBuilder::add_many(&mut self, terms: &[super::node::DagNodeId]) -> Option<super::node::DagNodeId>` (line 361)
- `DagBuilder::mul_many( &mut self, factors: &[super::node::DagNodeId], ) -> Option<super::node::DagNodeId>` (line 374)
- `DagBuilder::square(&mut self, base: super::node::DagNodeId) -> super::node::DagNodeId` (line 387)
- `DagBuilder::sub_rev( &mut self, lhs: super::node::DagNodeId, rhs: super::node::DagNodeId, ) -> super::node::DagNodeId` (line 392)
- `DagBuilder::lookup_variable(&self, name: &str) -> Option<super::symbol::SymbolId>` (line 404)
- `DagBuilder::lookup_function(&self, name: &str) -> Option<super::symbol::FnId>` (line 410)

### `dag/dedup.rs`

- `DedupMap::default() -> Self` (line 41) — impl `Default`
- `DedupMap::fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result` (line 47) — impl `std::fmt::Debug`
- `DedupMap::new() -> Self` (line 58)
- `DedupMap::hash_variable(kind: &SymbolKind) -> NodeHash` (line 69)
- `DedupMap::hash_constant(kind: &SymbolKind) -> NodeHash` (line 81)
- `DedupMap::hash_operator(kind: &SymbolKind, children: &ChildList) -> NodeHash` (line 99)
- `DedupMap::hash_operator_full( kind: &SymbolKind, children: &ChildList, coefficient: f64, flags: super::metadata::NodeFlags, ) -> NodeHash` (line 106)
- `DedupMap::start_idx(&self, raw_hash: u64) -> usize` (line 125)
- `DedupMap::get_or_insert( &mut self, arena: &mut DagArena, kind: SymbolKind, hash: NodeHash, children: ChildList, coefficient: f64, flags: super::metadata::NodeFlags, ) -> DagNodeId` (line 132)
- `DedupMap::grow(&mut self)` (line 190)
- `DedupMap::clear(&mut self)` (line 214)

### `dag/metadata.rs`

- `NodeFlags::commutative() -> Self` (line 40)
- `NodeFlags::commutative_associative() -> Self` (line 48)
- `NodeFlags::is_commutative(self) -> bool` (line 56)
- `NodeFlags::is_associative(self) -> bool` (line 62)
- `NodeFlags::is_canonical(self) -> bool` (line 68)
- `NodeFlags::with_canonical(self) -> Self` (line 74)
- `NodeFlags::without_canonical(self) -> Self` (line 85)
- `NodeFlags::bits(self) -> u8` (line 94)
- `NodeFlags::from_bits(bits: u8) -> Self` (line 102)
- `NodeMetadata::leaf(hash: NodeHash) -> Self` (line 128)
- `NodeMetadata::operator(hash: NodeHash, flags: NodeFlags) -> Self` (line 138)
- `NodeMetadata::with_coefficient(mut self, coeff: f64) -> Self` (line 148)

### `dag/node.rs`

- `DagNodeId::new(id: u32) -> Self` (line 23)
- `DagNodeId::value(self) -> u32` (line 29)
- `DagNodeId::index(self) -> usize` (line 38)
- `DagNodeId::is_none(self) -> bool` (line 44)
- `DagNodeId::fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result` (line 50) — impl `fmt::Debug`
- `DagNodeId::fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result` (line 60) — impl `fmt::Display`
- `ChildList::from_slice(ids: &[DagNodeId]) -> Self` (line 97)
- `ChildList::len(&self) -> usize` (line 110)
- `ChildList::is_empty(&self) -> bool` (line 123)
- `ChildList::as_slice(&self) -> &[DagNodeId]` (line 129)
- `ChildList::iter(&self) -> impl Iterator<Item = DagNodeId> + '_` (line 141)
- `DagNode::variable(kind: SymbolKind, meta: NodeMetadata) -> Self` (line 168)
- `DagNode::constant(val: f64, meta: NodeMetadata) -> Self` (line 178)
- `DagNode::operator(kind: SymbolKind, meta: NodeMetadata, children: ChildList) -> Self` (line 188)
- `DagNode::is_leaf(&self) -> bool` (line 198)

### `dag/packed.rs`

- `PackedDagNode::kind(&self) -> Option<SymbolKind>` (line 147)
- `PackedDagNode::value(&self) -> Option<f64>` (line 168)
- `PackedDagNode::meta(&self) -> NodeMetadata` (line 178)
- `PackedArenaImage::from_arena(arena: &DagArena) -> Self` (line 221)
- `PackedArenaImage::len(&self) -> usize` (line 264)
- `PackedArenaImage::is_empty(&self) -> bool` (line 270)
- `PackedArenaImage::nodes(&self) -> &[PackedDagNode]` (line 276)
- `PackedArenaImage::children_pool(&self) -> &[u32]` (line 282)
- `PackedArenaImage::encode(&self) -> Result<AlignedBytes, EncodeError>` (line 292)
- `PackedArenaImage::write_to<W: std::io::Write>(&self, writer: W) -> Result<(), EncodeError>` (line 311)
- `IoWriter<W>::write(&mut self, bytes: &[u8]) -> Result<(), EncodeError>` (line 319) — impl `BincodeWriter`
- `fn pack_one_node_ref(node: &DagNode) -> PackOne` (line 338)
- `const fn empty_placeholder() -> PackOne` (line 414)
- `SerializableView<'_>::encode<E: Encoder>(&self, encoder: &mut E) -> Result<(), EncodeError>` (line 440) — impl `Encode`
- `BorrowedArenaView<'a>::decode(bytes: &'a AlignedBytes) -> Result<Self, DecodeError>` (line 474)
- `BorrowedArenaView<'a>::nodes(&self) -> &'a [PackedDagNode]` (line 480)
- `BorrowedArenaView<'a>::get(&self, id: DagNodeId) -> Option<&'a PackedDagNode>` (line 488)
- `BorrowedArenaView<'a>::children(&self, node: &PackedDagNode) -> Children<'a>` (line 502)
- `BorrowedArenaView<'a>::len(&self) -> usize` (line 544)
- `BorrowedArenaView<'a>::is_empty(&self) -> bool` (line 550)
- `BorrowedArenaView<'a>::to_owned_arena(&self) -> DagArena` (line 560)
- `BorrowedArenaView<'de>::borrow_decode<D: BorrowDecoder<'de, Context = ()>>( decoder: &mut D, ) -> Result<Self, DecodeError>` (line 589) — impl `BorrowDecode<'de, ()>`
- `Children<'a>::len(&self) -> usize` (line 624)
- `Children<'a>::is_empty(&self) -> bool` (line 633)
- `Children<'a>::iter(&self) -> ChildIter<'a>` (line 639)
- `&Children<'a>::into_iter(self) -> Self::IntoIter` (line 655) — impl `IntoIterator`
- `ChildIter<'_>::next(&mut self) -> Option<DagNodeId>` (line 678) — impl `Iterator`
- `pub fn children_to_child_list(children: Children<'_>) -> ChildList` (line 700)

### `dag/symbol.rs`

- `SymbolId::new(id: u32) -> Self` (line 21)
- `SymbolId::value(self) -> u32` (line 27)
- `SymbolId::fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result` (line 33) — impl `fmt::Debug`
- `SymbolId::fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result` (line 39) — impl `fmt::Display`
- `OpKind::fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result` (line 45) — impl `fmt::Display`
- `FnId::from_op(op: OpKind) -> Self` (line 82)
- `FnId::to_op(self) -> Option<OpKind>` (line 90)
- `FnId::is_intrinsic(self) -> bool` (line 105)
- `SymbolKind::eq(&self, other: &Self) -> bool` (line 181) — impl `PartialEq`
- `SymbolKind::hash<H: std::hash::Hasher>(&self, state: &mut H)` (line 196) — impl `std::hash::Hash`
- `SymbolRegistry::new() -> Self` (line 234)
- `SymbolRegistry::intern(&mut self, name: &str) -> SymbolId` (line 246)
- `SymbolRegistry::name(&self, id: SymbolId) -> Option<&str>` (line 262)
- `SymbolRegistry::lookup(&self, name: &str) -> Option<SymbolId>` (line 270)
- `SymbolRegistry::lookup_bytes(&self, bytes: &[u8]) -> Option<SymbolId>` (line 281)
- `SymbolRegistry::intern_bytes(&mut self, bytes: &[u8]) -> Option<SymbolId>` (line 294)
- `SymbolRegistry::len(&self) -> usize` (line 301)
- `SymbolRegistry::is_empty(&self) -> bool` (line 307)
- `SymbolRegistry::default() -> Self` (line 313) — impl `Default`

## `egraph` (30)

### `egraph/cost.rs`

- `CostWeights::default() -> Self` (line 52) — impl `Default`
- `pub fn node_cost<S: ::std::hash::BuildHasher>( builder: &DagBuilder, id: DagNodeId, child_costs: &std::collections::HashMap<u32, f64, S>, weights: &CostWeights, ) -> f64` (line 79)

### `egraph/egraph.rs`

- `EGraphConfig::default() -> Self` (line 103) — impl `Default`
- `EGraph<'b>::new(builder: &'b mut DagBuilder, cfg: EGraphConfig) -> Self` (line 148)
- `EGraph<'b>::add_rule<F>(&mut self, rule: F) where F: Fn(&mut DagBuilder, &SymbolKind, &[DagNodeId]) -> Option<DagNodeId> + Send + Sync + 'static,` (line 193)
- `EGraph<'b>::add_rule_after_builtins<F>(&mut self, rule: F) where F: Fn(&mut DagBuilder, &SymbolKind, &[DagNodeId]) -> Option<DagNodeId> + Send + Sync + 'static,` (line 209)
- `EGraph<'b>::find(&mut self, id: DagNodeId) -> DagNodeId` (line 220)
- `EGraph<'b>::merge(&mut self, a: DagNodeId, b: DagNodeId) -> bool` (line 231)
- `EGraph<'b>::equivalent(&mut self, a: DagNodeId, b: DagNodeId) -> bool` (line 243)
- `EGraph<'b>::saturate(&mut self, root: DagNodeId)` (line 258)
- `EGraph<'b>::extract(&mut self, id: DagNodeId) -> DagNodeId` (line 318)
- `EGraph<'b>::is_identity_zero(&self, v: f64) -> bool` (line 359)
- `EGraph<'b>::collect_reachable(&self, root: DagNodeId, node_count: usize) -> Vec<DagNodeId>` (line 369)
- `EGraph<'b>::apply_rules(&mut self, id: DagNodeId)` (line 396)
- `EGraph<'b>::do_merge(&mut self, a: DagNodeId, b: DagNodeId)` (line 468)
- `EGraph<'b>::rules_add(&mut self, id: DagNodeId, ch: &[DagNodeId], cv: &[Option<f64>])` (line 478)
- `EGraph<'b>::rules_sub(&mut self, id: DagNodeId, ch: &[DagNodeId], cv: &[Option<f64>])` (line 518)
- `EGraph<'b>::rules_mul(&mut self, id: DagNodeId, ch: &[DagNodeId], cv: &[Option<f64>])` (line 558)
- `EGraph<'b>::rules_div(&mut self, id: DagNodeId, ch: &[DagNodeId], cv: &[Option<f64>])` (line 653)
- `EGraph<'b>::rules_pow(&mut self, id: DagNodeId, ch: &[DagNodeId], cv: &[Option<f64>])` (line 706)
- `EGraph<'b>::rules_neg(&mut self, id: DagNodeId, ch: &[DagNodeId])` (line 874)
- `EGraph<'b>::rebuild(&mut self, reachable: &[DagNodeId])` (line 916)

### `egraph/union_find.rs`

- `UnionFind::new(n: usize) -> Self` (line 20)
- `UnionFind::reserve(&mut self, additional: usize)` (line 30)
- `UnionFind::grow_to(&mut self, n: usize)` (line 37)
- `UnionFind::find(&mut self, mut x: u32) -> u32` (line 51)
- `UnionFind::union(&mut self, x: u32, y: u32) -> u32` (line 70)
- `UnionFind::same(&mut self, x: u32, y: u32) -> bool` (line 94)
- `UnionFind::len(&self) -> usize` (line 100)
- `UnionFind::is_empty(&self) -> bool` (line 106)

## `error` (1)

### `error/mod.rs`

- `$t::fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result` (line 188) — impl `fmt::Display`

## `ffi` (121)

### `ffi/async_bridge.rs`

- `pub extern "C" fn math_dag_simplify_async( builder: *mut DagBuilder, root: u32, ) -> *mut MathAsyncHandle` (line 65)
- `pub extern "C" fn math_async_join(handle: *mut MathAsyncHandle, out_root: *mut u32) -> MathStatus` (line 130)
- `pub extern "C" fn math_dag_compile_async( builder: *mut DagBuilder, root: u32, ) -> *mut MathAsyncCompileHandle` (line 204)
- `pub extern "C" fn math_dag_compile_async( _builder: *mut DagBuilder, _root: u32, ) -> *mut MathAsyncCompileHandle` (line 265)
- `pub extern "C" fn math_async_compile_join( handle: *mut MathAsyncCompileHandle, out_fn: *mut *mut c_void, ) -> MathStatus` (line 289)
- `pub extern "C" fn math_dag_eval_async( builder: *mut DagBuilder, root: u32, vars: *const f64, ) -> *mut MathAsyncEvalHandle` (line 358)
- `pub extern "C" fn math_dag_eval_async( _builder: *mut DagBuilder, _root: u32, _vars: *const f64, ) -> *mut MathAsyncEvalHandle` (line 427)
- `pub extern "C" fn math_async_eval_join( handle: *mut MathAsyncEvalHandle, out_val: *mut f64, ) -> MathStatus` (line 450)

### `ffi/c_api.rs`

- `pub extern "C" fn math_dag_new() -> *mut DagBuilder` (line 23)
- `pub extern "C" fn math_dag_free(builder: *mut DagBuilder)` (line 36)
- `pub extern "C" fn math_dag_variable(builder: *mut DagBuilder, name: *const c_char) -> u32` (line 58)
- `pub extern "C" fn math_dag_constant(builder: *mut DagBuilder, val: f64) -> u32` (line 80)
- `pub extern "C" fn math_dag_add(builder: *mut DagBuilder, lhs: u32, rhs: u32) -> u32` (line 99)
- `pub extern "C" fn math_dag_simplify(builder: *mut DagBuilder, root: u32) -> u32` (line 121)
- `pub extern "C" fn math_dag_compile( builder: *mut DagBuilder, root: u32, out_fn: *mut *mut c_void, ) -> MathStatus` (line 149)
- `pub extern "C" fn math_dag_compile( _builder: *mut DagBuilder, _root: u32, _out_fn: *mut *mut c_void, ) -> MathStatus` (line 185)
- `pub extern "C" fn math_dag_execute(func: *const c_void, variables: *const f64) -> f64` (line 207)
- `pub extern "C" fn math_dag_execute(_func: *const c_void, _variables: *const f64) -> f64` (line 222)
- `pub extern "C" fn math_dag_variable_v2( builder: *mut DagBuilder, name: *const c_char, out_id: *mut u32, ) -> MathStatus` (line 248)
- `pub extern "C" fn math_dag_constant_v2( builder: *mut DagBuilder, val: f64, out_id: *mut u32, ) -> MathStatus` (line 276)
- `pub extern "C" fn math_dag_add_v2( builder: *mut DagBuilder, lhs: u32, rhs: u32, out_id: *mut u32, ) -> MathStatus` (line 300)
- `pub extern "C" fn math_dag_execute_v2( func: *const c_void, variables: *const f64, out_val: *mut f64, ) -> MathStatus` (line 334)
- `pub extern "C" fn math_dag_execute_v2( _func: *const c_void, _variables: *const f64, _out_val: *mut f64, ) -> MathStatus` (line 356)
- `pub extern "C" fn math_dag_execute_bulk( func: *const c_void, vars_cols: *const *const f64, n_vars: u32, n_rows: usize, out: *mut f64, ) -> MathStatus` (line 405)
- `pub extern "C" fn math_dag_execute_bulk( _func: *const c_void, _vars_cols: *const *const f64, _n_vars: u32, _n_rows: usize, _out: *mut f64, ) -> MathStatus` (line 493)
- `pub extern "C" fn math_dag_compile_batch( builder: *mut DagBuilder, root: u32, out_fn: *mut *mut c_void, ) -> MathStatus` (line 523)
- `pub extern "C" fn math_dag_compile_batch( _builder: *mut DagBuilder, _root: u32, _out_fn: *mut *mut c_void, ) -> MathStatus` (line 556)
- `pub extern "C" fn math_dag_compile_batch_f64x4( builder: *mut DagBuilder, root: u32, out_fn: *mut *mut c_void, ) -> MathStatus` (line 574)
- `pub extern "C" fn math_dag_compile_batch_f64x4( _builder: *mut DagBuilder, _root: u32, _out_fn: *mut *mut c_void, ) -> MathStatus` (line 607)
- `pub extern "C" fn math_dag_compile_batch_f64x8( builder: *mut DagBuilder, root: u32, out_fn: *mut *mut c_void, ) -> MathStatus` (line 627)
- `pub extern "C" fn math_dag_compile_batch_f64x8( _builder: *mut DagBuilder, _root: u32, _out_fn: *mut *mut c_void, ) -> MathStatus` (line 660)
- `pub extern "C" fn math_dag_execute_batch( batch_fn: *const c_void, vars_cols: *const *const f64, n_rows: usize, out: *mut f64, ) -> MathStatus` (line 682)
- `pub extern "C" fn math_dag_execute_batch( _batch_fn: *const c_void, _vars_cols: *const *const f64, _n_rows: usize, _out: *mut f64, ) -> MathStatus` (line 702)
- `pub extern "C" fn math_dag_execute_batch_parallel( batch_fn: *const c_void, vars_cols: *const *const f64, n_vars: u32, n_rows: usize, out: *mut f64, n_workers: u32, ) -> MathStatus` (line 749)
- `pub extern "C" fn math_dag_execute_batch_parallel( _batch_fn: *const c_void, _vars_cols: *const *const f64, _n_vars: u32, _n_rows: usize, _out: *mut f64, _n_workers: u32, ) -> MathStatus` (line 840)
- `pub extern "C" fn math_dag_simplify_v2( builder: *mut DagBuilder, root: u32, out_id: *mut u32, ) -> MathStatus` (line 858)
- `pub extern "C" fn math_dag_compile_v2( builder: *mut DagBuilder, root: u32, out_fn: *mut *mut c_void, ) -> MathStatus` (line 892)
- `pub extern "C" fn math_dag_compile_v2( _builder: *mut DagBuilder, _root: u32, _out_fn: *mut *mut c_void, ) -> MathStatus` (line 928)
- `pub extern "C" fn math_dag_simplify_with_config( builder: *mut DagBuilder, root: u32, config: *const MathSimplifyConfig, out_id: *mut u32, ) -> MathStatus` (line 960)
- `pub extern "C" fn math_dag_sub(builder: *mut DagBuilder, lhs: u32, rhs: u32) -> u32` (line 1016)
- `pub extern "C" fn math_dag_sub_v2( builder: *mut DagBuilder, lhs: u32, rhs: u32, out_id: *mut u32, ) -> MathStatus` (line 1034)
- `pub extern "C" fn math_dag_mul(builder: *mut DagBuilder, lhs: u32, rhs: u32) -> u32` (line 1063)
- `pub extern "C" fn math_dag_mul_v2( builder: *mut DagBuilder, lhs: u32, rhs: u32, out_id: *mut u32, ) -> MathStatus` (line 1081)
- `pub extern "C" fn math_dag_div(builder: *mut DagBuilder, lhs: u32, rhs: u32) -> u32` (line 1110)
- `pub extern "C" fn math_dag_div_v2( builder: *mut DagBuilder, lhs: u32, rhs: u32, out_id: *mut u32, ) -> MathStatus` (line 1128)
- `pub extern "C" fn math_dag_pow(builder: *mut DagBuilder, base: u32, exp: u32) -> u32` (line 1157)
- `pub extern "C" fn math_dag_pow_v2( builder: *mut DagBuilder, base: u32, exp: u32, out_id: *mut u32, ) -> MathStatus` (line 1175)
- `pub extern "C" fn math_dag_mod(builder: *mut DagBuilder, lhs: u32, rhs: u32) -> u32` (line 1204)
- `pub extern "C" fn math_dag_mod_v2( builder: *mut DagBuilder, lhs: u32, rhs: u32, out_id: *mut u32, ) -> MathStatus` (line 1222)
- `pub extern "C" fn math_dag_neg(builder: *mut DagBuilder, operand: u32) -> u32` (line 1251)
- `pub extern "C" fn math_dag_neg_v2( builder: *mut DagBuilder, operand: u32, out_id: *mut u32, ) -> MathStatus` (line 1269)
- `pub extern "C" fn math_dag_parse( builder: *mut DagBuilder, expr: *const c_char, out_id: *mut u32, ) -> MathStatus` (line 1308)
- `pub extern "C" fn math_dag_intern_function(builder: *mut DagBuilder, name: *const c_char) -> u32` (line 1347)
- `pub extern "C" fn math_dag_call_fn( builder: *mut DagBuilder, fn_id: u32, args: *const u32, n_args: u32, ) -> u32` (line 1375)
- `pub extern "C" fn math_dag_call_fn_v2( builder: *mut DagBuilder, fn_id: u32, args: *const u32, n_args: u32, out_id: *mut u32, ) -> MathStatus` (line 1413)
- `pub extern "C" fn math_jit_register_fn_1( ctx: *mut super::jit_context::MathJitContext, fn_id: u32, func: Option<extern "C" fn(f64) -> f64>, ) -> MathStatus` (line 1470)
- `pub extern "C" fn math_jit_register_fn_1( _ctx: *mut super::jit_context::MathJitContext, _fn_id: u32, _func: Option<extern "C" fn(f64) -> f64>, ) -> MathStatus` (line 1494)
- `pub extern "C" fn math_jit_register_fn_2( ctx: *mut super::jit_context::MathJitContext, fn_id: u32, func: Option<extern "C" fn(f64, f64) -> f64>, ) -> MathStatus` (line 1509)
- `pub extern "C" fn math_jit_register_fn_2( _ctx: *mut super::jit_context::MathJitContext, _fn_id: u32, _func: Option<extern "C" fn(f64, f64) -> f64>, ) -> MathStatus` (line 1533)
- `pub extern "C" fn math_jit_register_fn_3( ctx: *mut super::jit_context::MathJitContext, fn_id: u32, func: Option<extern "C" fn(f64, f64, f64) -> f64>, ) -> MathStatus` (line 1548)
- `pub extern "C" fn math_jit_register_fn_3( _ctx: *mut super::jit_context::MathJitContext, _fn_id: u32, _func: Option<extern "C" fn(f64, f64, f64) -> f64>, ) -> MathStatus` (line 1572)
- `pub extern "C" fn math_dag_compile_with_opts( ctx: *mut super::jit_context::MathJitContext, builder: *mut DagBuilder, root: u32, opts: *const MathOptConfig, out_fn: *mut *mut c_void, ) -> MathStatus` (line 1622)
- `pub extern "C" fn math_dag_compile_with_opts( _ctx: *mut super::jit_context::MathJitContext, _builder: *mut DagBuilder, _root: u32, _opts: *const MathOptConfig, _out_fn: *mut *mut c_void, ) -> MathStatus` (line 1668)
- `pub extern "C" fn math_rule_registry_new() -> *mut MathRuleRegistry` (line 1745)
- `pub extern "C" fn math_rule_registry_free(registry: *mut MathRuleRegistry)` (line 1762)
- `pub extern "C" fn math_rule_register( registry: *mut MathRuleRegistry, name: *const c_char, callback: Option<MathRuleCallback>, priority: i32, kind_filter: i32, user_data: *mut c_void, ) -> MathStatus` (line 1787)
- `pub extern "C" fn math_dag_simplify_with_rules( builder: *mut DagBuilder, root: u32, registry: *mut MathRuleRegistry, config: *const MathSimplifyConfig, out_id: *mut u32, ) -> MathStatus` (line 1882)
- `const fn kind_to_discriminant(kind: &crate::dag::symbol::SymbolKind) -> u8` (line 1935)
- `MathEGraphConfig::to_rust(self) -> crate::egraph::EGraphConfig` (line 2158)
- `pub extern "C" fn math_dag_egraph_saturate_extract( builder: *mut DagBuilder, root: u32, cfg: MathEGraphConfig, rules: *const MathEGraphRuleCallback, n_rules: u32, out: *mut u32, ) -> MathStatus` (line 2219)
- `pub extern "C" fn math_dag_simplify_with_egraph( builder: *mut DagBuilder, root: u32, egraph_cfg: MathEGraphConfig, out: *mut u32, ) -> MathStatus` (line 2282)
- `fn batch_op_registry() -> &'static std::sync::RwLock<StdHashMap<u8, BatchOpEntry>>` (line 2357)
- `pub extern "C" fn math_batch_op_register( kind: u8, n_children: u32, callback: Option<MathBatchOpCallback>, user_data: *mut c_void, ) -> MathStatus` (line 2381)
- `pub extern "C" fn math_batch_op_unregister(kind: u8) -> MathStatus` (line 2420)
- `pub extern "C" fn math_dag_batch_build( builder: *mut crate::dag::builder::DagBuilder, descs: *const MathNodeDesc, n: u32, out_ids: *mut u32, ) -> MathStatus` (line 2512)
- `pub extern "C" fn math_dag_get_packed( builder: *const crate::dag::builder::DagBuilder, buf: *mut u8, buf_len: usize, bytes_written: *mut usize, ) -> MathStatus` (line 2675)
- `pub extern "C" fn math_custom_op_registry_new() -> *mut MathCustomOpRegistry` (line 2946)
- `pub extern "C" fn math_custom_op_registry_free(reg: *mut MathCustomOpRegistry)` (line 2962)
- `fn registry_mut(reg: *mut MathCustomOpRegistry) -> Option<&'static mut CustomOpRegistry>` (line 2978)
- `pub extern "C" fn math_custom_op_register_fn1( reg: *mut MathCustomOpRegistry, fn_id: u32, name: *const c_char, eval_fn: Option<extern "C" fn(f64) -> f64>, vectorizable: u8, ) -> MathStatus` (line 3001)
- `pub extern "C" fn math_custom_op_register_fn2( reg: *mut MathCustomOpRegistry, fn_id: u32, name: *const c_char, eval_fn: Option<extern "C" fn(f64, f64) -> f64>, vectorizable: u8, ) -> MathStatus` (line 3047)
- `pub extern "C" fn math_custom_op_register_fn3( reg: *mut MathCustomOpRegistry, fn_id: u32, name: *const c_char, eval_fn: Option<extern "C" fn(f64, f64, f64) -> f64>, vectorizable: u8, ) -> MathStatus` (line 3093)
- `const fn symbol_kind_to_u8(kind: &crate::dag::symbol::SymbolKind) -> u8` (line 3137)
- `pub extern "C" fn math_custom_op_add_simplify_rule( reg: *mut MathCustomOpRegistry, fn_id: u32, rule_name: *const c_char, priority: i32, callback: Option<MathRuleCallback>, user_data: *mut c_void, ) -> MathStatus` (line 3166)
- `pub extern "C" fn math_custom_op_add_egraph_rule( reg: *mut MathCustomOpRegistry, fn_id: u32, after_builtins: u8, callback: Option<MathEGraphRuleCallback>, user_data: *mut c_void, ) -> MathStatus` (line 3237)
- `pub extern "C" fn math_dag_compile_with_custom_ops( builder: *mut DagBuilder, root: u32, reg: *mut MathCustomOpRegistry, out_fn: *mut *mut c_void, ) -> MathStatus` (line 3305)
- `pub extern "C" fn math_dag_compile_with_custom_ops( _builder: *mut DagBuilder, _root: u32, _reg: *mut MathCustomOpRegistry, _out_fn: *mut *mut c_void, ) -> MathStatus` (line 3349)
- `pub extern "C" fn math_dag_simplify_with_custom_ops( builder: *mut DagBuilder, root: u32, reg: *mut MathCustomOpRegistry, out_id: *mut u32, ) -> MathStatus` (line 3368)
- `pub extern "C" fn math_dag_egraph_with_custom_ops( builder: *mut DagBuilder, root: u32, config: MathEGraphConfig, reg: *mut MathCustomOpRegistry, out_id: *mut u32, ) -> MathStatus` (line 3410)
- `pub extern "C" fn math_string_free(s: *mut c_char)` (line 3474)
- `pub extern "C" fn math_gpu_executor_new() -> *mut GpuExecutor` (line 3489)
- `pub extern "C" fn math_gpu_executor_free(executor: *mut GpuExecutor)` (line 3502)
- `pub extern "C" fn math_gpu_compile_wgsl( builder: *mut DagBuilder, root: u32, var_order: *const *const c_char, n_vars: u32, out_wgsl: *mut *mut c_char, ) -> MathStatus` (line 3526)
- `pub extern "C" fn math_gpu_execute_batch( executor: *mut GpuExecutor, wgsl_src: *const c_char, n_rows: usize, vars_cols: *const *const f64, n_vars: u32, out: *mut f64, ) -> MathStatus` (line 3587)
- `pub extern "C" fn math_shape_new(dims: *const usize, n_dims: u32) -> *mut Shape` (line 3641)
- `pub extern "C" fn math_shape_free(shape: *mut Shape)` (line 3658)
- `pub extern "C" fn math_shape_rank(shape: *mut Shape, out_rank: *mut u32) -> MathStatus` (line 3674)
- `pub extern "C" fn math_shape_numel(shape: *mut Shape, out_numel: *mut usize) -> MathStatus` (line 3693)
- `pub extern "C" fn math_shape_dims( shape: *mut Shape, out_dims: *mut *const usize, out_n_dims: *mut u32, ) -> MathStatus` (line 3714)
- `pub extern "C" fn math_shape_row_major_strides(shape: *mut Shape) -> *mut Strides` (line 3741)
- `pub extern "C" fn math_strides_free(strides: *mut Strides)` (line 3758)
- `pub extern "C" fn math_strides_as_slice( strides: *mut Strides, out_strides: *mut *const usize, out_n_strides: *mut u32, ) -> MathStatus` (line 3776)
- `pub extern "C" fn math_strides_flat_index( strides: *mut Strides, idx: *const usize, n_idx: u32, out_flat_idx: *mut usize, ) -> MathStatus` (line 3803)
- `pub extern "C" fn math_tensor_view_new( data: *const f64, n_data: usize, shape: *mut Shape, storage_offset: usize, ) -> *mut TensorView<'static>` (line 3831)
- `pub extern "C" fn math_tensor_view_free(view: *mut TensorView<'static>)` (line 3853)
- `pub extern "C" fn math_tensor_view_mut_new( data: *mut f64, n_data: usize, shape: *mut Shape, storage_offset: usize, ) -> *mut TensorViewMut<'static>` (line 3872)
- `pub extern "C" fn math_tensor_view_mut_free(view_mut: *mut TensorViewMut<'static>)` (line 3894)
- `pub extern "C" fn math_tensor_view_get( view: *mut TensorView<'static>, idx: *const usize, n_idx: u32, out_val: *mut f64, ) -> MathStatus` (line 3911)
- `pub extern "C" fn math_tensor_view_mut_set( view_mut: *mut TensorViewMut<'static>, idx: *const usize, n_idx: u32, val: f64, ) -> MathStatus` (line 3940)
- `pub extern "C" fn math_tensor_view_mut_get( view_mut: *mut TensorViewMut<'static>, idx: *const usize, n_idx: u32, out_val: *mut f64, ) -> MathStatus` (line 3969)
- `pub extern "C" fn math_tensor_elementwise_binary_op( a: *const TensorView<'static>, b: *const TensorView<'static>, out: *mut TensorViewMut<'static>, op: Option<MathBinaryOpFn>, ) -> MathStatus` (line 4003)

### `ffi/jit_context.rs`

- `pub(crate) fn global_jit_ctx() -> &'static Mutex<MathJitContext>` (line 52)
- `MathJitContext::compiler_mut(&mut self) -> &mut crate::jit::compiler::JitCompiler` (line 65)
- `pub extern "C" fn math_jit_context_new() -> *mut MathJitContext` (line 76)
- `pub extern "C" fn math_jit_context_free(ctx: *mut MathJitContext)` (line 89)
- `pub extern "C" fn math_dag_compile_with_ctx( ctx: *mut MathJitContext, builder: *mut DagBuilder, root: u32, out_fn: *mut *mut c_void, ) -> MathStatus` (line 105)
- `pub extern "C" fn math_jit_context_new() -> *mut MathJitContext` (line 141)
- `pub extern "C" fn math_jit_context_free(_ctx: *mut MathJitContext)` (line 148)
- `pub extern "C" fn math_dag_compile_with_ctx( _ctx: *mut MathJitContext, _builder: *mut DagBuilder, _root: u32, _out_fn: *mut *mut c_void, ) -> MathStatus` (line 153)
- `fn jit_context_compile_and_execute()` (line 173)
- `fn null_context_returns_null_pointer_status()` (line 192)

## `gpu` (6)

### `gpu/compiler.rs`

- `pub fn compile_to_wgsl( ast: &AstProjection, var_registry: &SymbolRegistry, fn_registry: &SymbolRegistry, var_order: &[&str], ) -> Result<String, String>` (line 23)
- `fn main(@builtin(global_invocation_id) global_id: vec3<u32>)` (line 58)
- `fn format_node( projection: &AstProjection, node_idx: usize, var_registry: &SymbolRegistry, fn_registry: &SymbolRegistry, var_order: &[&str], ) -> Result<String, String>` (line 74)
- `fn hash_shader_src(src: &str) -> u64` (line 221)
- `GpuExecutor::new() -> Option<Self>` (line 233)
- `GpuExecutor::execute_batch( &mut self, shader_src: &str, n_rows: usize, vars_cols: &[&[f64]], out: &mut [f64], ) -> Result<(), String>` (line 282)

## `heuristic` (42)

### `heuristic/engine.rs`

- `HeuristicEngine::new(config: HeuristicConfig, strategy: SearchStrategy) -> Self` (line 55)
- `HeuristicEngine::with_rule_registry(mut self, registry: Arc<RuleRegistry>) -> Self` (line 68)
- `HeuristicEngine::simplify(&mut self, builder: &mut DagBuilder, root: DagNodeId) -> DagNodeId` (line 82)
- `HeuristicEngine::run_egraph_pass(&self, builder: &mut DagBuilder, root: DagNodeId) -> DagNodeId` (line 104)
- `HeuristicEngine::rewrite_iterative( &mut self, builder: &mut DagBuilder, root: DagNodeId, start_time: Instant, ) -> DagNodeId` (line 110)
- `fn rebuild_or_match( registry: &RuleRegistry, builder: &mut DagBuilder, kind: SymbolKind, new_children: &[DagNodeId], original: DagNodeId, ) -> DagNodeId` (line 237)

### `heuristic/knobs.rs`

- `HeuristicConfig::default() -> Self` (line 31) — impl `Default`
- `HeuristicConfig::new() -> Self` (line 46)
- `HeuristicConfig::with_egraph(mut self, cfg: EGraphConfig) -> Self` (line 52)
- `HeuristicConfig::max_depth(mut self, depth: usize) -> Self` (line 60)
- `HeuristicConfig::branch_factor(mut self, factor: usize) -> Self` (line 67)
- `HeuristicConfig::timeout(mut self, timeout: Duration) -> Self` (line 74)
- `HeuristicConfig::simplification_aggressiveness(mut self, aggressiveness: f64) -> Self` (line 81)

### `heuristic/patterns.rs`

- `fn constant_value(builder: &DagBuilder, id: DagNodeId) -> Option<f64>` (line 26)
- `pub fn add_zero(builder: &DagBuilder, children: &[DagNodeId]) -> PatternResult` (line 38)
- `pub fn sub_identity(builder: &mut DagBuilder, children: &[DagNodeId]) -> PatternResult` (line 54)
- `pub fn mul_identity(builder: &mut DagBuilder, children: &[DagNodeId]) -> PatternResult` (line 77)
- `pub fn div_identity(builder: &mut DagBuilder, children: &[DagNodeId]) -> PatternResult` (line 106)
- `pub fn pow_identity(builder: &mut DagBuilder, children: &[DagNodeId]) -> PatternResult` (line 131)
- `pub fn neg_double(builder: &DagBuilder, children: &[DagNodeId]) -> PatternResult` (line 161)
- `pub fn constant_fold( builder: &mut DagBuilder, kind: SymbolKind, children: &[DagNodeId], ) -> PatternResult` (line 179)
- `pub fn mul_coef_merge(builder: &mut DagBuilder, children: &[DagNodeId]) -> PatternResult` (line 209)
- `pub fn add_coef_merge(builder: &mut DagBuilder, children: &[DagNodeId]) -> PatternResult` (line 253)
- `pub fn try_apply( builder: &mut DagBuilder, kind: SymbolKind, children: &[DagNodeId], ) -> PatternResult` (line 285)

### `heuristic/rule_registry.rs`

- `RuleRegistry::fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result` (line 75) — impl `std::fmt::Debug`
- `RuleRegistry::default() -> Self` (line 83) — impl `Default`
- `const fn kind_disc(k: &SymbolKind) -> u8` (line 89)
- `RuleRegistry::new() -> Self` (line 102)
- `RuleRegistry::register<F>(&mut self, rule: F) where F: Fn(&mut DagBuilder, SymbolKind, &[DagNodeId]) -> Option<DagNodeId> + Send + Sync + 'static,` (line 111)
- `RuleRegistry::register_with_priority<F>( &mut self, rule: F, priority: i32, kind_filter: Option<SymbolKind>, ) where F: Fn(&mut DagBuilder, SymbolKind, &[DagNodeId]) -> Option<DagNodeId> + Send + Sync + 'static,` (line 126)
- `RuleRegistry::register_named<F>( &mut self, name: &str, rule: F, priority: i32, kind_filter: Option<SymbolKind>, ) where F: Fn(&mut DagBuilder, SymbolKind, &[DagNodeId]) -> Option<DagNodeId> + Send + Sync + 'static,` (line 149)
- `RuleRegistry::register_named_impl<F>( &mut self, name: String, rule: F, priority: i32, kind_filter: Option<SymbolKind>, ) where F: Fn(&mut DagBuilder, SymbolKind, &[DagNodeId]) -> Option<DagNodeId> + Send + Sync + 'static,` (line 164)
- `RuleRegistry::rule_set_fingerprint(&self) -> u64` (line 211)
- `RuleRegistry::named_rules(&self) -> impl Iterator<Item = &str>` (line 225)
- `RuleRegistry::len(&self) -> usize` (line 231)
- `RuleRegistry::is_empty(&self) -> bool` (line 237)
- `RuleRegistry::try_apply( &self, builder: &mut DagBuilder, kind: SymbolKind, children: &[DagNodeId], ) -> Option<DagNodeId>` (line 247)

### `heuristic/simplifier.rs`

- `pub fn approximate_simplify( builder: &mut DagBuilder, root: DagNodeId, aggressiveness: f64, ) -> DagNodeId` (line 29)
- `fn coefficient_threshold(aggressiveness: f64) -> f64` (line 42)
- `fn prune_additive_chain(builder: &mut DagBuilder, root: DagNodeId, threshold: f64) -> DagNodeId` (line 54)
- `fn balanced_add(builder: &mut DagBuilder, terms: &[DagNodeId]) -> DagNodeId` (line 101)
- `fn magnitude_of_term(builder: &DagBuilder, id: DagNodeId) -> f64` (line 115)

## `jit` (51)

### `jit/analysis.rs`

- `NodeAnalysis::is_nonzero(&self) -> bool` (line 35)
- `NodeAnalysis::unknown() -> Self` (line 42)
- `pub fn analyze(ast: &AstProjection) -> Vec<NodeAnalysis>` (line 73)
- `fn child_analysis<'a>( results: &'a [NodeAnalysis], children: &[crate::ast::pointer::RelPtr<crate::ast::projection::AstNode>], parent_idx: usize, pos: usize, ) -> &'a NodeAnalysis` (line 345)
- `pub fn classify_exponent(exp: f64) -> PowExpansion` (line 372)

### `jit/cache.rs`

- `CacheStats::default() -> Self` (line 49) — impl `Default`
- `JitCache::new() -> Self` (line 72)
- `JitCache::get(&self, key: &str) -> Option<CompiledExprFn>` (line 83)
- `JitCache::insert(&self, key: String, func: CompiledExprFn)` (line 101)
- `JitCache::clear(&self)` (line 114)
- `JitCache::stats(&self) -> (u64, u64, u64)` (line 124)

### `jit/codegen.rs`

- `pub fn calculate_absolute_address( builder: &mut FunctionBuilder<'_>, base_ptr: Value, offset: i64, ) -> Value` (line 15)

### `jit/compiler.rs`

- `OptConfig::default() -> Self` (line 92) — impl `Default`
- `extern "C" fn jit_powf(base: f64, exp: f64) -> f64` (line 103)
- `extern "C" fn jit_fmod(lhs: f64, rhs: f64) -> f64` (line 107)
- `JitCompiler::fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result` (line 160) — impl `std::fmt::Debug`
- `JitCompiler::default() -> Self` (line 166) — impl `Default`
- `JitCompiler::try_new() -> Result<Self, crate::error::JitError>` (line 183)
- `JitCompiler::new() -> Self` (line 272)
- `JitCompiler::register_custom_function(&self, fn_id: FnId, func: CustomFn1)` (line 282)
- `JitCompiler::register_custom_function_2(&self, fn_id: FnId, func: CustomFn2)` (line 304)
- `JitCompiler::register_custom_function_3(&self, fn_id: FnId, func: CustomFn3)` (line 323)
- `JitCompiler::set_custom_op_registry( &mut self, registry: Arc<crate::custom::descriptor::CustomOpRegistry>, )` (line 350)
- `JitCompiler::compile( &mut self, ast: &AstProjection, ) -> Result<CompiledExprFn, crate::error::JitError>` (line 378)
- `JitCompiler::compile_with_opts( &mut self, ast: &AstProjection, opts: &OptConfig, ) -> Result<CompiledExprFn, crate::error::JitError>` (line 390)
- `JitCompiler::compile_batch_f64x2( &mut self, ast: &AstProjection, ) -> Result<Option<CompiledBatchFn>, crate::error::JitError>` (line 570)
- `JitCompiler::compile_batch_f64x4( &mut self, ast: &AstProjection, ) -> Result<Option<CompiledBatchFn>, crate::error::JitError>` (line 847)
- `JitCompiler::compile_batch_f64x8( &mut self, ast: &AstProjection, ) -> Result<Option<CompiledBatchFn>, crate::error::JitError>` (line 1133)
- `JitCompiler::compile_dag( &mut self, arena: &crate::dag::arena::DagArena, root: crate::dag::node::DagNodeId, ) -> Result<CompiledExprFn, crate::error::JitError>` (line 1428)
- `fn compile_ast_iterative( ast: &AstProjection, analysis: &[NodeAnalysis], opts: &OptConfig, builder: &mut FunctionBuilder<'_>, vars_ptr: Value, powf_func_ref: cranelift_codegen::ir::FuncRef, fmod_func_ref: cranelift_codegen::ir::FuncRef, custom_refs: &HashMap<u32, cranelift_codegen::ir::FuncRef>, stack: &mut Vec<Frame>, values: &mut Vec<Value>, ) -> Result<Value, crate::error::JitError>` (line 1454)
- `fn emit_one_node( ast: &AstProjection, analysis: &[NodeAnalysis], opts: &OptConfig, idx: usize, arity: usize, builder: &mut FunctionBuilder<'_>, vars_ptr: Value, powf_func_ref: cranelift_codegen::ir::FuncRef, fmod_func_ref: cranelift_codegen::ir::FuncRef, custom_refs: &HashMap<u32, cranelift_codegen::ir::FuncRef>, values: &mut Vec<Value>, mul_factors: &mut HashMap<Value, (Value, Value)>, ) -> Result<(), crate::error::JitError>` (line 1594)
- `fn emit_variable_load(builder: &mut FunctionBuilder<'_>, vars_ptr: Value, sym_idx: u32) -> Value` (line 1820)
- `fn emit_operator( builder: &mut FunctionBuilder<'_>, op: OpKind, child_vals: &[Value], powf_func_ref: cranelift_codegen::ir::FuncRef, fmod_func_ref: cranelift_codegen::ir::FuncRef, ast_node: &AstNode, child_analyses: &[Option<&NodeAnalysis>], opts: &OptConfig, mul_factors: &mut HashMap<Value, (Value, Value)>, ) -> Result<Value, crate::error::JitError>` (line 1833)
- `fn f64x2_const(builder: &mut FunctionBuilder<'_>, v: f64) -> Value` (line 2162)
- `fn emit_ast_simd_f64x2( ast: &AstProjection, analysis: &[NodeAnalysis], opts: &OptConfig, builder: &mut FunctionBuilder<'_>, var_vals_vec: &HashMap<u32, Value>, _powf_func_ref: cranelift_codegen::ir::FuncRef, ) -> Result<Value, crate::error::JitError>` (line 2185)
- `fn emit_operator_simd_f64x2( builder: &mut FunctionBuilder<'_>, op: OpKind, child_vals: &[Value], ast_node: &AstNode, child_analyses: &[Option<&NodeAnalysis>], opts: &OptConfig, mul_factors: &mut HashMap<Value, (Value, Value)>, ) -> Result<Value, crate::error::JitError>` (line 2304)
- `fn f64x4_const(builder: &mut FunctionBuilder<'_>, v: f64) -> Value` (line 2446)
- `fn emit_ast_simd_f64x4( ast: &AstProjection, analysis: &[NodeAnalysis], opts: &OptConfig, builder: &mut FunctionBuilder<'_>, var_vals_vec: &HashMap<u32, Value>, _powf_func_ref: cranelift_codegen::ir::FuncRef, ) -> Result<Value, crate::error::JitError>` (line 2470)
- `fn emit_operator_simd_f64x4( builder: &mut FunctionBuilder<'_>, op: OpKind, child_vals: &[Value], ast_node: &AstNode, child_analyses: &[Option<&NodeAnalysis>], opts: &OptConfig, mul_factors: &mut HashMap<Value, (Value, Value)>, ) -> Result<Value, crate::error::JitError>` (line 2587)
- `fn f64x8_const(builder: &mut FunctionBuilder<'_>, v: f64) -> Value` (line 2725)
- `fn emit_ast_simd_f64x8( ast: &AstProjection, analysis: &[NodeAnalysis], opts: &OptConfig, builder: &mut FunctionBuilder<'_>, var_vals_vec: &HashMap<u32, Value>, _powf_func_ref: cranelift_codegen::ir::FuncRef, ) -> Result<Value, crate::error::JitError>` (line 2742)
- `fn emit_operator_simd_f64x8( builder: &mut FunctionBuilder<'_>, op: OpKind, child_vals: &[Value], ast_node: &AstNode, child_analyses: &[Option<&NodeAnalysis>], opts: &OptConfig, mul_factors: &mut HashMap<Value, (Value, Value)>, ) -> Result<Value, crate::error::JitError>` (line 2853)
- `fn constant_behind(builder: &FunctionBuilder<'_>, v: Value) -> Option<f64>` (line 2980)
- `fn is_vectorizable_ast( ast: &AstProjection, analysis: &[NodeAnalysis], custom_ops: Option<&crate::custom::descriptor::CustomOpRegistry>, ) -> bool` (line 3001)
- `fn emit_ast_scalar_with_vars( ast: &AstProjection, analysis: &[NodeAnalysis], opts: &OptConfig, builder: &mut FunctionBuilder<'_>, var_vals: &HashMap<u32, Value>, powf_func_ref: cranelift_codegen::ir::FuncRef, custom_refs: &HashMap<u32, cranelift_codegen::ir::FuncRef>, stack: &mut Vec<Frame>, values: &mut Vec<Value>, ) -> Result<Value, crate::error::JitError>` (line 3033)

### `jit/passes.rs`

- `pub fn emit_int_pow(builder: &mut FunctionBuilder<'_>, lhs: Value, n: u32) -> Value` (line 53)
- `pub fn emit_sqrt(builder: &mut FunctionBuilder<'_>, lhs: Value) -> Value` (line 170)
- `pub fn emit_neg_int_pow(builder: &mut FunctionBuilder<'_>, lhs: Value, n: u32) -> Value` (line 184)

### `jit/primitives.rs`

- `pub fn simplify_add(lhs: f64, rhs: f64) -> Option<f64>` (line 12)
- `pub fn simplify_mul(lhs: f64, rhs: f64) -> Option<f64>` (line 27)
- `pub fn simplify_div(lhs: f64, rhs: f64) -> Result<f64, String>` (line 47)

## `parallel` (33)

### `parallel/permission.rs`

- `SymbolPermissions::new() -> Self` (line 26)
- `SymbolPermissions::set_commutative(&self, sym: SymbolId, commutative: bool)` (line 33)
- `SymbolPermissions::is_commutative(&self, sym: SymbolId) -> bool` (line 47)

### `parallel/simplify.rs`

- `SimplifyConfig::default() -> Self` (line 33) — impl `Default`
- `SimplifyConfig::new() -> Self` (line 44)
- `SimplifyConfig::intermediate_rounds(mut self, rounds: usize) -> Self` (line 53)
- `ThreadLocalState::default() -> Self` (line 81) — impl `Default`
- `ThreadLocalState::new() -> Self` (line 93)
- `ThreadLocalState::increment(&self)` (line 102)
- `ThreadLocalState::get_count(&self) -> u64` (line 108)
- `ThreadLocalState::record_nodes_visited(&self, n: u64)` (line 113)
- `ThreadLocalState::record_rewrites(&self, n: u64)` (line 118)
- `ThreadLocalState::get_nodes_visited(&self) -> u64` (line 124)
- `ThreadLocalState::get_rewrites_applied(&self) -> u64` (line 130)
- `ThreadLocalState::reset(&self)` (line 135)
- `pub fn run_staged_simplification( builder: &mut DagBuilder, root: DagNodeId, cfg: SimplifyConfig, ) -> DagNodeId` (line 159)

### `parallel/solver.rs`

- `FnEvalRegistry::new() -> Self` (line 44)
- `FnEvalRegistry::register(&mut self, fn_id: crate::dag::symbol::FnId, f: fn(*const f64) -> f64)` (line 51)
- `FnEvalRegistry::get(&self, fn_id: crate::dag::symbol::FnId) -> Option<fn(*const f64) -> f64>` (line 57)
- `OpEvalRegistry::new() -> Self` (line 74)
- `OpEvalRegistry::register(&mut self, op: crate::dag::symbol::OpKind, f: fn(&[f64]) -> f64)` (line 81)
- `OpEvalRegistry::get(&self, op: crate::dag::symbol::OpKind) -> Option<fn(&[f64]) -> f64>` (line 87)
- `pub fn evaluate_node_with_overrides( arena: &DagArena, id: DagNodeId, vars: &[f64], fn_registry: &FnEvalRegistry, op_registry: &OpEvalRegistry, ) -> f64` (line 98)
- `fn reduce_frame_with_overrides( arena: &DagArena, id: DagNodeId, arity: usize, values: &mut Vec<f64>, vars: &[f64], fn_registry: &FnEvalRegistry, op_registry: &OpEvalRegistry, ) -> f64` (line 151)
- `pub fn parallel_evaluate(arena: &DagArena, chunks: Vec<Vec<DagNodeId>>, variables: &[f64]) -> f64` (line 227)
- `pub fn parallel_evaluate_shared( arena: &Arc<DagArena>, chunks: Vec<Vec<DagNodeId>>, variables: &[f64], ) -> f64` (line 239)
- `pub fn evaluate_node(arena: &DagArena, id: DagNodeId, vars: &[f64]) -> f64` (line 283)
- `fn reduce_frame( arena: &DagArena, id: DagNodeId, arity: usize, values: &mut Vec<f64>, vars: &[f64], ) -> f64` (line 334)
- `pub fn evaluate_node_with_fns( arena: &DagArena, id: DagNodeId, vars: &[f64], registry: &FnEvalRegistry, ) -> f64` (line 410)
- `fn reduce_frame_with_fns( arena: &DagArena, id: DagNodeId, arity: usize, values: &mut Vec<f64>, vars: &[f64], registry: &FnEvalRegistry, ) -> f64` (line 455)
- `fn apply_op(op: OpKind, child_vals: &[f64]) -> f64` (line 521)

### `parallel/splitter.rs`

- `pub fn collect_commutative_add_leaves( arena: &DagArena, node_id: DagNodeId, permissions: &SymbolPermissions, leaves: &mut Vec<DagNodeId>, )` (line 14)
- `pub fn split_commutative_tree( arena: &DagArena, root: DagNodeId, permissions: &SymbolPermissions, num_chunks: usize, ) -> Vec<Vec<DagNodeId>>` (line 45)

## `parser` (31)

### `parser/error.rs`

- `Span::from_offset(source: &str, offset: usize, len: usize) -> Self` (line 27)
- `Span::fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result` (line 51) — impl `fmt::Display`
- `ParseError::fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result` (line 66) — impl `fmt::Display`
- `pub fn cold_parse_error_unexpected_eof(span: Span) -> ParseError` (line 79)
- `pub fn cold_parse_error_unexpected_token(span: Span, bad: char) -> ParseError` (line 92)

### `parser/expr.rs`

- `PrecedenceTable::default_table() -> Self` (line 57)
- `PrecedenceTable::empty() -> Self` (line 73)
- `PrecedenceTable::register_op(&mut self, op: impl Into<String>, precedence: u8, right_associative: bool)` (line 87)
- `PrecedenceTable::register(&mut self, op: char, precedence: u8, right_associative: bool)` (line 96)
- `PrecedenceTable::precedence(&self, op: char) -> Option<u8>` (line 102)
- `PrecedenceTable::precedence_str(&self, op: &str) -> Option<u8>` (line 108)
- `PrecedenceTable::is_right_associative(&self, op: char) -> bool` (line 114)
- `PrecedenceTable::is_right_associative_str(&self, op: &str) -> bool` (line 120)
- `PrecedenceTable::named_ops(&self) -> impl Iterator<Item = &str>` (line 128)
- `PrecedenceTable::register_unary_op(&mut self, prefix: impl Into<String>, kind: SymbolKind)` (line 141)
- `PrecedenceTable::unary_ops(&self) -> impl Iterator<Item = (&str, &SymbolKind)>` (line 149)
- `const fn op_precedence(op: char) -> Option<u8>` (line 155)
- `const fn op_right_associative(op: char) -> bool` (line 165)
- `fn too_deep(input: &str) -> nom::Err<nom::error::Error<&str>>` (line 175)
- `fn parse_atom<'a>( input: &'a str, builder: &mut DagBuilder, depth: u16, ) -> IResult<&'a str, DagNodeId, nom::error::Error<&'a str>>` (line 182)
- `fn parse_expr_climbing<'a>( input: &'a str, builder: &mut DagBuilder, min_prec: u8, depth: u16, ) -> IResult<&'a str, DagNodeId, nom::error::Error<&'a str>>` (line 282)
- `fn parse_atom_with_table<'a>( input: &'a str, builder: &mut DagBuilder, depth: u16, table: &PrecedenceTable, ) -> IResult<&'a str, DagNodeId, nom::error::Error<&'a str>>` (line 352)
- `fn parse_expr_climbing_with_table<'a>( input: &'a str, builder: &mut DagBuilder, min_prec: u8, depth: u16, table: &PrecedenceTable, ) -> IResult<&'a str, DagNodeId, nom::error::Error<&'a str>>` (line 507)
- `pub fn parse_with_table( input: &str, builder: &mut DagBuilder, table: &PrecedenceTable, ) -> Result<DagNodeId, super::error::ParseError>` (line 628)
- `fn offset_in(whole: &str, slice: &str) -> Option<usize>` (line 685)
- `pub fn parse_expression(input: &str, builder: &mut DagBuilder) -> Result<DagNodeId, ParseError>` (line 701)

### `parser/lexer.rs`

- `pub fn ws<'a, F, O, E>(mut inner: F) -> impl FnMut(&'a str) -> IResult<&'a str, O, E> where F: FnMut(&'a str) -> IResult<&'a str, O, E>, E: NomParseError<&'a str>,` (line 19)
- `pub fn parse_constant(input: &str) -> IResult<&str, f64, nom::error::Error<&str>>` (line 33)
- `pub fn parse_char(c: char) -> impl Fn(&str) -> IResult<&str, char, nom::error::Error<&str>>` (line 38)
- `pub fn parse_identifier(input: &str) -> IResult<&str, &str, nom::error::Error<&str>>` (line 48)
- `pub fn parse_variable(input: &str) -> IResult<&str, &str, nom::error::Error<&str>>` (line 62)

## `rubi` (192)

### `rubi/condition.rs`

- `Tri::is_true(self) -> bool` (line 51)
- `Tri::and(self, other: Self) -> Self` (line 56)
- `Tri::or(self, other: Self) -> Self` (line 65)
- `Tri::not(self) -> Self` (line 74)
- `pub fn eval(condition: &Expr, bindings: &Bindings) -> Tri` (line 84)
- `pub(crate) fn test(name: &str, subject: &Expr) -> bool` (line 89)
- `fn resolve(expr: &Expr, bindings: &Bindings) -> Expr` (line 94)
- `fn evaluate(condition: &Expr) -> Tri` (line 113)
- `fn predicate(head: &str, arguments: &[Expr]) -> Tri` (line 131)
- `fn unary_predicate(head: &str, arguments: &[Expr]) -> Tri` (line 158)
- `fn settle(value: bool) -> Tri` (line 193)
- `fn head_in(subject: &Expr, heads: &[&str]) -> bool` (line 199)
- `fn is_trig(subject: &Expr) -> bool` (line 208)
- `fn is_inverse_trig(subject: &Expr) -> bool` (line 213)
- `fn is_hyperbolic(subject: &Expr) -> bool` (line 221)
- `fn is_inverse_hyperbolic(subject: &Expr) -> bool` (line 226)
- `fn symbolic_test(variable: &Expr, test: impl FnOnce(&str) -> Option<bool>) -> Tri` (line 239)
- `fn free_of(subject: &Expr, name: &Expr) -> Tri` (line 248)
- `fn equal(left: &Expr, right: &Expr) -> Tri` (line 257)
- `fn ordering(left: &Expr, right: &Expr, predicate: impl FnOnce(Ordering) -> bool) -> Tri` (line 270)
- `fn ordering_against_zero(subject: &Expr) -> Option<Ordering>` (line 278)
- `fn compare(left: &Expr, right: &Expr) -> Option<Ordering>` (line 284)
- `fn number(expr: &Expr) -> Option<f64>` (line 294)

### `rubi/expr.rs`

- `Expr::sym(name: impl Into<String>) -> Self` (line 73)
- `Expr::call(head: impl Into<String>, args: Vec<Self>) -> Self` (line 78)
- `Expr::from_int(v: i128) -> Self` (line 83)
- `Expr::head(&self) -> &str` (line 89)
- `Expr::mentions(&self, name: &str) -> bool` (line 99)
- `Expr::normalize(self) -> Self` (line 109)
- `Expr::from_term(term: &Term) -> Self` (line 135)
- `Expr::to_term(&self) -> Option<Term>` (line 155)
- `Expr::from_operator(op: OpKind, args: &[Term]) -> Self` (line 187)
- `Expr::flat_plus(args: Vec<Self>) -> Self` (line 241)
- `Expr::flat_times(args: Vec<Self>) -> Self` (line 263)
- `Expr::flat_power(mut args: Vec<Self>) -> Self` (line 287)
- `fn single_or(mut args: Vec<Expr>, head: &str, identity: i128) -> Expr` (line 304)
- `fn half_ratio() -> Rat` (line 313)
- `fn half() -> Expr` (line 318)
- `fn times_to_term(args: &[Expr]) -> Option<Term>` (line 323)
- `fn power_to_term(args: &[Expr]) -> Option<Term>` (line 348)
- `fn mathematica_name(name: &str) -> String` (line 370)
- `fn maple_name(name: &str) -> String` (line 403)
- `fn is_zero(expr: &Expr) -> bool` (line 439)
- `fn is_one(expr: &Expr) -> bool` (line 444)
- `fn is_zero_value(value: Value) -> bool` (line 449)
- `fn is_one_value(value: Value) -> bool` (line 458)
- `Expr::fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result` (line 467) — impl `fmt::Display`

### `rubi/m3_translator.rs`

- `RuleData::to_rule(&self) -> Option<Rule>` (line 24)
- `pub fn algebraic_function_rules() -> Vec<RuleData>` (line 38)
- `pub fn load_table() -> RuleSet` (line 84)
- `pub fn pass_rate() -> f64` (line 91)
- `fn parse_lhs_simple(s: &str) -> Expr` (line 98)
- `fn parse_rhs_simple(s: &str) -> Expr` (line 113)
- `fn parse_condition_simple(s: &str) -> Option<Expr>` (line 117)
- `pub fn extended_rules() -> Vec<RuleData>` (line 145)
- `pub fn load_extended_table() -> RuleSet` (line 199)
- `pub fn extended_pass_rate() -> f64` (line 207)

### `rubi/mod.rs`

- `pub fn integrate(expression: &Term, variable: &str) -> Option<Term>` (line 79)
- `pub fn integrate_with(rules: &RuleSet, expression: &Term, variable: &str) -> Option<Term>` (line 85)
- `fn solve( rules: &RuleSet, integrand: &Expr, variable: &Expr, depth: u32, budget: &mut Budget, ) -> Option<Expr>` (line 97)
- `fn symbol_name(variable: &Expr) -> Option<&str>` (line 142)
- `fn substitute(expression: &Expr, bindings: &Bindings) -> Option<Expr>` (line 150)
- `fn resolve_nested( rules: &RuleSet, expression: &Expr, depth: u32, budget: &mut Budget, ) -> Option<Expr>` (line 177)
- `Budget::new() -> Self` (line 209)
- `Budget::spend(&mut self) -> bool` (line 221)

### `rubi/parse.rs`

- `ParseError::fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result` (line 27) — impl `fmt::Display`
- `pub fn parse_definition(source: &str) -> Result<(Expr, Expr, Option<Expr>), ParseError>` (line 107)
- `pub fn parse_expr(source: &str) -> Result<Expr, ParseError>` (line 128)
- `Parser::new(source: &str) -> Result<Self, ParseError>` (line 147)
- `Parser::peek(&self) -> Option<&Kind>` (line 155)
- `Parser::advance(&mut self) -> Option<Kind>` (line 160)
- `Parser::eat(&mut self, kind: &Kind) -> bool` (line 169)
- `Parser::expect(&mut self, kind: &Kind, expected: &str) -> Result<(), ParseError>` (line 179)
- `Parser::at_end(&self) -> bool` (line 188)
- `Parser::error(&self, message: &str) -> ParseError` (line 193)
- `Parser::expression(&mut self) -> Result<Expr, ParseError>` (line 204)
- `Parser::conjunction(&mut self) -> Result<Expr, ParseError>` (line 214)
- `Parser::negation(&mut self) -> Result<Expr, ParseError>` (line 224)
- `Parser::comparison(&mut self) -> Result<Expr, ParseError>` (line 232)
- `Parser::additive(&mut self) -> Result<Expr, ParseError>` (line 251)
- `Parser::multiplicative(&mut self) -> Result<Expr, ParseError>` (line 265)
- `Parser::unary(&mut self) -> Result<Expr, ParseError>` (line 279)
- `Parser::power(&mut self) -> Result<Expr, ParseError>` (line 290)
- `Parser::postfix(&mut self) -> Result<Expr, ParseError>` (line 300)
- `Parser::pattern(&mut self, name: Option<String>) -> Result<Expr, ParseError>` (line 315)
- `Parser::primary(&mut self) -> Result<Expr, ParseError>` (line 343)
- `fn combine(head: &str, left: Expr, right: Expr) -> Expr` (line 392)
- `fn add(left: Expr, right: Expr) -> Expr` (line 403)
- `fn negate(expression: Expr) -> Expr` (line 411)
- `fn multiply(left: Expr, right: Expr) -> Expr` (line 419)
- `fn divide(left: Expr, right: Expr) -> Expr` (line 427)
- `fn raised(base: Expr, exponent: Expr) -> Expr` (line 444)
- `fn lex(source: &str) -> Result<Vec<Token>, ParseError>` (line 460)
- `fn lex_number(characters: &[char], start: usize) -> Result<(Kind, usize), ParseError>` (line 537)
- `fn is_ident_start(character: char) -> bool` (line 565)
- `fn is_ident_continue(character: char) -> bool` (line 570)
- `fn bad(position: usize, message: &str) -> ParseError` (line 575)

### `rubi/pattern.rs`

- `pub fn matches(pattern: &Expr, subject: &Expr, bindings: &mut Bindings) -> bool` (line 48)
- `fn match_expr( pattern: &Expr, subject: &Expr, bindings: &Bindings, budget: &Cell<u32>, accept: Continuation<'_>, ) -> bool` (line 59)
- `fn match_variable( variable: &Pattern, subject: &Expr, bindings: &Bindings, _budget: &Cell<u32>, accept: Continuation<'_>, ) -> bool` (line 94)
- `fn constraint_holds(head: Option<&PatternHead>, subject: &Expr) -> bool` (line 122)
- `fn head_matches(name: &str, subject: &Expr) -> bool` (line 131)
- `fn is_optional(argument: &Expr) -> bool` (line 148)
- `fn identity_of(head: &str) -> Option<i128>` (line 160)
- `fn match_arguments( head: &str, patterns: &[Expr], subjects: &[Expr], bindings: &Bindings, budget: &Cell<u32>, accept: Continuation<'_>, ) -> bool` (line 169)
- `fn match_positional( head: &str, patterns: &[Expr], subjects: &[Expr], bindings: &Bindings, budget: &Cell<u32>, accept: Continuation<'_>, ) -> bool` (line 185)
- `fn match_orderless( head: &str, patterns: &[Expr], subjects: &[Expr], bindings: &Bindings, budget: &Cell<u32>, accept: Continuation<'_>, ) -> bool` (line 243)
- `fn sequence_variable(pattern: &Expr) -> Option<&Pattern>` (line 283)
- `fn optional_variable(pattern: &Expr) -> Option<&Pattern>` (line 298)
- `pub fn matches_atoms(pattern: &Expr) -> bool` (line 313)
- `fn bind_variable(variable: &Pattern, subject: &Expr, bindings: &mut Bindings) -> bool` (line 319)
- `fn bind_sequence(variable: &Pattern, subjects: &[Expr], bindings: &mut Bindings) -> bool` (line 337)
- `fn optional_default(variable: &Pattern, head: &str) -> Option<Expr>` (line 359)
- `fn spend(budget: &Cell<u32>) -> bool` (line 368)

### `rubi/rule.rs`

- `Rule::parse(id: impl Into<String>, source: &str) -> Result<Self, ParseError>` (line 35)
- `Rule::subject(&self) -> Option<(&Expr, &Expr)>` (line 46)
- `Rule::subject_keys(&self) -> Vec<&str>` (line 64)
- `RuleSet::new(rules: Vec<Rule>) -> Self` (line 89)
- `RuleSet::len(&self) -> usize` (line 112)
- `RuleSet::is_empty(&self) -> bool` (line 117)
- `RuleSet::rules(&self) -> &[Rule]` (line 122)
- `RuleSet::skipped(&self) -> &[String]` (line 127)
- `RuleSet::candidates(&self, head: &str) -> Vec<&Rule>` (line 133)

### `rubi/runtime.rs`

- `pub fn eval(expression: &Expr) -> Option<Expr>` (line 58)
- `pub fn expand(expression: &Expr) -> Expr` (line 128)
- `fn subst_call(arguments: &[Expr]) -> Option<Expr>` (line 186)
- `fn subst(expression: &Expr, name: &str, replacement: &Expr) -> Expr` (line 206)
- `fn coefficient(subject: &Expr, name: &str, degree: u32) -> Option<Expr>` (line 222)
- `fn exponent(subject: &Expr, name: &str) -> Option<Expr>` (line 233)
- `fn remove_content(subject: &Expr, name: &str) -> Option<Expr>` (line 243)
- `pub fn together(subject: &Expr) -> Expr` (line 270)
- `pub fn cancel(subject: &Expr) -> Expr` (line 309)
- `fn cancel_structural(subject: &Expr) -> Expr` (line 314)
- `pub fn simplify(subject: &Expr) -> Expr` (line 321)
- `pub fn simp(subject: &Expr) -> Expr` (line 331)
- `pub fn denest(subject: &Expr) -> Expr` (line 340)
- `fn distribute_integer_powers(expression: &Expr) -> Expr` (line 345)
- `pub fn numerator(subject: &Expr) -> Expr` (line 376)
- `pub fn denominator(subject: &Expr) -> Expr` (line 381)
- `fn reduce_fraction(subject: &Expr) -> Option<Expr>` (line 388)
- `fn common_symbols(left: &Expr, right: &Expr) -> Vec<String>` (line 422)
- `fn collect_symbols(expression: &Expr, names: &mut Vec<String>)` (line 431)
- `fn rational_coefficients(coefficients: &[Expr]) -> Option<Vec<Rat>>` (line 443)
- `fn expression_coefficients(coefficients: &[Rat]) -> Vec<Expr>` (line 453)
- `fn polynomial_gcd(left: &[Rat], right: &[Rat]) -> Option<Vec<Rat>>` (line 461)
- `fn trim_polynomial(polynomial: &[Rat]) -> Vec<Rat>` (line 472)
- `fn monic(polynomial: &[Rat]) -> Option<Vec<Rat>>` (line 483)
- `fn polynomial_remainder(dividend: &[Rat], divisor: &[Rat]) -> Option<Vec<Rat>>` (line 493)
- `fn polynomial_div(dividend: &[Rat], divisor: &[Rat]) -> Option<Vec<Rat>>` (line 512)
- `pub fn free_factors(subject: &Expr, name: &str) -> Expr` (line 536)
- `pub fn nonfree_factors(subject: &Expr, name: &str) -> Expr` (line 553)
- `pub fn numeric_factor(subject: &Expr) -> Expr` (line 569)
- `pub fn nonnumeric_factors(subject: &Expr) -> Expr` (line 581)
- `fn product_factors(subject: &Expr) -> Vec<Expr>` (line 593)
- `fn unary(arguments: &[Expr], transform: impl Fn(&Expr) -> Expr) -> Option<Expr>` (line 601)
- `fn with_symbol(arguments: &[Expr], transform: impl Fn(&Expr, &str) -> Expr) -> Option<Expr>` (line 609)
- `fn fraction_parts(term: &Expr) -> (Expr, Factors)` (line 623)
- `fn cancel_combined(subject: &Expr) -> Expr` (line 646)
- `fn combine_fraction(numerator: Expr, denominator: &Factors) -> Expr` (line 654)
- `fn cancel_common(numerator: &mut Factors, denominator: &mut Factors)` (line 669)
- `Factors::from_product(subject: &Expr) -> Self` (line 694)
- `Factors::push_factor(&mut self, factor: &Expr)` (line 703)
- `Factors::push(&mut self, base: Expr, exponent: i128)` (line 719)
- `Factors::merge_max(&mut self, other: &Self)` (line 737)
- `Factors::difference(&self, other: &Self) -> Self` (line 748)
- `Factors::to_expr(&self) -> Expr` (line 759)
- `Factors::len(&self) -> usize` (line 771)
- `Factors::is_empty(&self) -> bool` (line 776)
- `fn power_expr(base: &Expr, exponent: i128) -> Expr` (line 782)
- `fn power_value(base: &Expr, exponent: Value) -> Expr` (line 787)
- `fn is_one(expression: &Expr) -> bool` (line 802)
- `pub(crate) fn polynomial_q(subject: &Expr, name: &str) -> Option<bool>` (line 807)
- `pub(crate) fn linear_q(subject: &Expr, name: &str) -> Option<bool>` (line 812)
- `fn coefficients(subject: &Expr, name: &str) -> Option<Vec<Expr>>` (line 821)
- `fn term_coefficient(term: &Expr, name: &str) -> Option<(Expr, u32)>` (line 852)
- `fn power_of(exponent: &Expr) -> Option<u32>` (line 898)
- `fn degree_of(exponent: &Expr) -> Option<u32>` (line 908)
- `fn rational_content(coefficients: &[Expr]) -> Option<Rat>` (line 914)
- `fn lcm(left: i128, right: i128) -> Option<i128>` (line 932)
- `fn build_polynomial(coefficients: &[Expr], name: &str) -> Expr` (line 942)
- `fn power_of_symbol(name: &str, power: u32) -> Expr` (line 963)
- `fn is_zero(expression: &Expr) -> bool` (line 976)

### `rubi/table.rs`

- `pub fn rules() -> &'static RuleSet` (line 18)

### `rubi/verify.rs`

- `Verdict::is_verified(self) -> bool` (line 51)
- `pub fn check(integrand: &Expr, candidate: &Expr, variable: &str) -> Verdict` (line 58)
- `fn close(expected: f64, actual: f64) -> bool` (line 107)
- `fn evaluate( term: &Term, variable: &str, point: Rat, values: &HashMap<String, Value>, ) -> Option<f64>` (line 112)
- `fn substitute( term: &Term, variable: &str, point: Value, values: &HashMap<String, Value>, ) -> Term` (line 131)
- `fn free_parameters(terms: &[&Term], variable: &str) -> Vec<String>` (line 161)
- `fn collect_names(term: &Term, names: &mut Vec<String>)` (line 173)
- `fn parameter_value(name: &str, round: i128) -> Value` (line 187)
- `fn hash(name: &str) -> u32` (line 213)

## `runtime` (15)

### `runtime/mod.rs`

- `pub fn ensure_runtime() -> RuntimeGate` (line 85)
- `pub fn runtime_gate() -> Result<RuntimeGate, FfiError>` (line 115)
- `extern "C" fn task_trampoline(arg: *mut c_void)` (line 138)
- `fn pack(ptr: *mut PoolNode, tag: u16) -> u64` (line 221)
- `const fn unpack(val: u64) -> (*mut PoolNode, u16)` (line 229)
- `fn alloc_pool_node() -> Box<PoolNode>` (line 245)
- `fn pool_acquire() -> Box<PoolNode>` (line 266)
- `fn pool_release(node: Box<PoolNode>)` (line 301)
- `unsafe fn invoke_and_drop_pooled<F: FnOnce() + Send + 'static>(raw: *mut ())` (line 333)
- `TaskEnvelope<F>::invoke_and_drop(raw: *mut ())` (line 379)
- `TaskHandle::raw_id(self) -> u64` (line 401)
- `TaskHandle::from_raw(id: u64) -> Self` (line 409)
- `pub fn spawn_task<F: FnOnce() + Send + 'static>(_gate: RuntimeGate, f: F) -> TaskHandle` (line 426)
- `pub fn join(handle: TaskHandle)` (line 465)
- `pub fn parallel_for_each<I, F, T>(gate: RuntimeGate, tasks: I) -> Vec<Option<T>> where I: IntoIterator<Item = F>, F: FnOnce() -> T + Send + 'static, T: Send + 'static,` (line 489)

## `simd` (58)

### `simd/arithmetic.rs`

- `fn scalar_add_lanes(lhs: &[f64], rhs: &[f64], out: &mut [f64])` (line 34)
- `fn scalar_mul_lanes(lhs: &[f64], rhs: &[f64], out: &mut [f64])` (line 43)
- `fn scalar_sub_lanes(lhs: &[f64], rhs: &[f64], out: &mut [f64])` (line 52)
- `fn scalar_div_lanes(lhs: &[f64], rhs: &[f64], out: &mut [f64])` (line 61)
- `fn scalar_sqrt_lanes(inp: &[f64], out: &mut [f64])` (line 70)
- `fn scalar_neg_lanes(inp: &[f64], out: &mut [f64])` (line 78)
- `fn scalar_abs_lanes(inp: &[f64], out: &mut [f64])` (line 86)
- `fn avx2_available() -> bool` (line 106)
- `fn neon_available() -> bool` (line 112)
- `pub fn batch_add(lhs: &[f64], rhs: &[f64], result: &mut [f64]) -> Result<(), BatchError>` (line 138)
- `pub fn batch_mul(lhs: &[f64], rhs: &[f64], result: &mut [f64]) -> Result<(), BatchError>` (line 218)
- `pub fn batch_add_scalar(lhs: &[f64], scalar: f64, result: &mut [f64]) -> Result<(), BatchError>` (line 279)
- `pub fn batch_sub(lhs: &[f64], rhs: &[f64], result: &mut [f64]) -> Result<(), BatchError>` (line 331)
- `pub fn batch_div(lhs: &[f64], rhs: &[f64], result: &mut [f64]) -> Result<(), BatchError>` (line 393)
- `pub fn batch_sqrt(inp: &[f64], result: &mut [f64]) -> Result<(), BatchError>` (line 459)
- `pub fn batch_neg(inp: &[f64], result: &mut [f64]) -> Result<(), BatchError>` (line 510)
- `pub fn batch_abs(inp: &[f64], result: &mut [f64]) -> Result<(), BatchError>` (line 561)
- `pub fn batch_pow(base: &[f64], exp: &[f64], result: &mut [f64]) -> Result<(), BatchError>` (line 621)
- `pub fn batch_cmp_eq(lhs: &[f64], rhs: &[f64], mask: &mut [u8]) -> Result<(), BatchError>` (line 639)
- `pub fn batch_coef_merge( coef_a: &[f64], coef_b: &[f64], var_x: &[f64], var_y: &[f64], out: &mut [f64], ) -> Result<(), BatchError>` (line 700)
- `pub fn batch_fma( lhs: &[f64], rhs: &[f64], addend: &[f64], out: &mut [f64], ) -> Result<(), BatchError>` (line 744)
- `pub fn batch_eval( func: crate::jit::compiler::CompiledExprFn, var_sets: &[f64], num_vars: usize, results: &mut [f64], ) -> Result<(), BatchError>` (line 824)
- `pub fn batch_eval( _func: *const (), _var_sets: &[f64], _num_vars: usize, results: &mut [f64], ) -> Result<(), BatchError>` (line 842)
- `pub fn batch_eval_parallel( func: crate::jit::compiler::CompiledExprFn, var_sets: &[f64], num_vars: usize, results: &mut [f64], chunk_size: usize, ) -> Result<(), BatchError>` (line 864)
- `pub fn batch_eval_parallel( _func: *const (), _var_sets: &[f64], _num_vars: usize, results: &mut [f64], _chunk_size: usize, ) -> Result<(), BatchError>` (line 927)

### `simd/detect.rs`

- `pub fn has_avx2() -> bool` (line 10)
- `pub fn has_sse42() -> bool` (line 24)
- `pub fn has_neon() -> bool` (line 41)

### `simd/hash.rs`

- `pub fn batch_hash(keys: &[u64], hashes: &mut [u64]) -> Result<(), BatchError>` (line 27)

### `simd/kernel.rs`

- `ScalarKernel::batch_add(&self, a: &[f64], b: &[f64], out: &mut [f64])` (line 49) — impl `SimdKernel`
- `ScalarKernel::batch_sub(&self, a: &[f64], b: &[f64], out: &mut [f64])` (line 55) — impl `SimdKernel`
- `ScalarKernel::batch_mul(&self, a: &[f64], b: &[f64], out: &mut [f64])` (line 61) — impl `SimdKernel`
- `ScalarKernel::batch_div(&self, a: &[f64], b: &[f64], out: &mut [f64])` (line 67) — impl `SimdKernel`
- `ScalarKernel::batch_fma(&self, a: &[f64], b: &[f64], c: &[f64], out: &mut [f64])` (line 73) — impl `SimdKernel`
- `ScalarKernel::batch_sqrt(&self, a: &[f64], out: &mut [f64])` (line 79) — impl `SimdKernel`
- `ScalarKernel::batch_neg(&self, a: &[f64], out: &mut [f64])` (line 85) — impl `SimdKernel`
- `ScalarKernel::batch_abs(&self, a: &[f64], out: &mut [f64])` (line 91) — impl `SimdKernel`
- `ScalarKernel::name(&self) -> &'static str` (line 97) — impl `SimdKernel`
- `Avx2Kernel::batch_add(&self, a: &[f64], b: &[f64], out: &mut [f64])` (line 115) — impl `SimdKernel`
- `Avx2Kernel::batch_sub(&self, a: &[f64], b: &[f64], out: &mut [f64])` (line 130) — impl `SimdKernel`
- `Avx2Kernel::batch_mul(&self, a: &[f64], b: &[f64], out: &mut [f64])` (line 145) — impl `SimdKernel`
- `Avx2Kernel::batch_div(&self, a: &[f64], b: &[f64], out: &mut [f64])` (line 160) — impl `SimdKernel`
- `Avx2Kernel::batch_fma(&self, a: &[f64], b: &[f64], c: &[f64], out: &mut [f64])` (line 175) — impl `SimdKernel`
- `Avx2Kernel::batch_sqrt(&self, a: &[f64], out: &mut [f64])` (line 195) — impl `SimdKernel`
- `Avx2Kernel::batch_neg(&self, a: &[f64], out: &mut [f64])` (line 210) — impl `SimdKernel`
- `Avx2Kernel::batch_abs(&self, a: &[f64], out: &mut [f64])` (line 225) — impl `SimdKernel`
- `Avx2Kernel::name(&self) -> &'static str` (line 240) — impl `SimdKernel`
- `NeonKernel::batch_add(&self, a: &[f64], b: &[f64], out: &mut [f64])` (line 255) — impl `SimdKernel`
- `NeonKernel::batch_sub(&self, a: &[f64], b: &[f64], out: &mut [f64])` (line 273) — impl `SimdKernel`
- `NeonKernel::batch_mul(&self, a: &[f64], b: &[f64], out: &mut [f64])` (line 291) — impl `SimdKernel`
- `NeonKernel::batch_div(&self, a: &[f64], b: &[f64], out: &mut [f64])` (line 309) — impl `SimdKernel`
- `NeonKernel::batch_fma(&self, a: &[f64], b: &[f64], c: &[f64], out: &mut [f64])` (line 327) — impl `SimdKernel`
- `NeonKernel::batch_sqrt(&self, a: &[f64], out: &mut [f64])` (line 334) — impl `SimdKernel`
- `NeonKernel::batch_neg(&self, a: &[f64], out: &mut [f64])` (line 351) — impl `SimdKernel`
- `NeonKernel::batch_abs(&self, a: &[f64], out: &mut [f64])` (line 368) — impl `SimdKernel`
- `NeonKernel::name(&self) -> &'static str` (line 385) — impl `SimdKernel`
- `pub fn global_kernel() -> &'static dyn SimdKernel` (line 403)
- `fn select_best_kernel() -> Box<dyn SimdKernel>` (line 407)

## `storage` (35)

### `storage/cache.rs`

- `DiskCache::new<P: AsRef<Path>>(cache_dir: P) -> std::io::Result<Self>` (line 35)
- `DiskCache::key_path(&self, key: &str) -> PathBuf` (line 41)
- `DiskCache::spill(&self, key: &str, arena: &DagArena) -> Result<(), String>` (line 54)
- `DiskCache::restore(&self, key: &str) -> Result<DagArena, String>` (line 73)
- `DiskCache::load_borrowed<R>( &self, key: &str, f: impl FnOnce(BorrowedArenaView<'_>) -> R, ) -> Result<R, String>` (line 97)
- `DiskCache::delete(&self, key: &str) -> Result<(), String>` (line 117)
- `LazyDiskArena::open<P: AsRef<Path>>(path: P) -> Self` (line 154)
- `LazyDiskArena::with_view<R>(&self, f: impl FnOnce(BorrowedArenaView<'_>) -> R) -> Result<R, String>` (line 168)
- `LazyDiskArena::load(&self) -> Result<DagArena, String>` (line 186)
- `LazyDiskArena::path(&self) -> &Path` (line 192)

### `storage/eviction.rs`

- `CompactRemap::build(n_slots: usize, kept: impl Iterator<Item = usize>) -> Self` (line 56)
- `CompactRemap::translate(&self, old_id: DagNodeId) -> Option<DagNodeId>` (line 86)
- `CompactRemap::n_kept(&self) -> u32` (line 108)
- `EvictionResult::translate(&self, old: DagNodeId) -> Option<DagNodeId>` (line 133)
- `FrequencyPolicy::new(threshold: u64) -> Self` (line 163)
- `FrequencyPolicy::is_hot( &self, hotspots: &super::hotspot::DynamicHotspotTable, id: crate::dag::node::DagNodeId, ) -> bool` (line 169) — impl `EvictionPolicy`
- `RecencyWeightedPolicy::new(min_freq: u64, min_ratio: f64) -> Self` (line 192)
- `RecencyWeightedPolicy::is_hot( &self, hotspots: &super::hotspot::DynamicHotspotTable, id: crate::dag::node::DagNodeId, ) -> bool` (line 202) — impl `EvictionPolicy`
- `CompositePolicy<A, B>::and(a: A, b: B) -> Self` (line 232)
- `CompositePolicy<A, B>::or(a: A, b: B) -> Self` (line 241)
- `CompositePolicy<A, B>::is_hot( &self, hotspots: &super::hotspot::DynamicHotspotTable, id: crate::dag::node::DagNodeId, ) -> bool` (line 251) — impl `EvictionPolicy`
- `pub fn evict_cold_nodes( arena: &DagArena, hotspots: &DynamicHotspotTable, keep_threshold: u64, ) -> EvictionResult` (line 271)
- `pub fn evict_nodes_with_policy<P: EvictionPolicy>( arena: &DagArena, hotspots: &DynamicHotspotTable, policy: &P, ) -> EvictionResult` (line 286)
- `pub fn evict_cold_nodes_budgeted( arena: &DagArena, hotspots: &DynamicHotspotTable, keep_threshold: u64, budget: usize, ) -> EvictionResult` (line 299)
- `pub fn evict_nodes_budgeted_with_policy<P: EvictionPolicy>( arena: &DagArena, hotspots: &DynamicHotspotTable, policy: &P, budget: usize, ) -> EvictionResult` (line 317)

### `storage/hotspot.rs`

- `DynamicHotspotTable::default() -> Self` (line 57) — impl `Default`
- `DynamicHotspotTable::new() -> Self` (line 69)
- `DynamicHotspotTable::shard_idx(id: DagNodeId) -> usize` (line 85)
- `DynamicHotspotTable::shard(&self, id: DagNodeId) -> &Shard` (line 91)
- `DynamicHotspotTable::record_access(&self, id: DagNodeId)` (line 102)
- `DynamicHotspotTable::get_frequency(&self, id: DagNodeId) -> u64` (line 137)
- `DynamicHotspotTable::is_hot(&self, id: DagNodeId, threshold: u64) -> bool` (line 148)
- `DynamicHotspotTable::total_accesses(&self) -> u64` (line 155)
- `DynamicHotspotTable::snapshot(&self) -> Vec<(DagNodeId, u64)>` (line 167)
- `DynamicHotspotTable::clear(&self)` (line 180)

## `symbolic` (944)

### `symbolic/bigfloat.rs`

- `pub fn render(term: &Term, default_digits: usize) -> Option<String>` (line 90)
- `pub fn digits_for(term: &Term, default: usize) -> usize` (line 113)
- `fn requested_digits(term: &Term, default_digits: usize) -> Option<usize>` (line 122)
- `fn collect(term: &Term, found: &mut bool, best: &mut Option<usize>)` (line 131)
- `fn partial(term: &Term, digits: usize) -> Term` (line 161)
- `fn term_of_cx(value: &Cx) -> Term` (line 195)
- `fn evaluate(term: &Term, digits: usize) -> Result<Cx, HpError>` (line 207)
- `Calc::new(precision: u64) -> Self` (line 222)
- `Calc::add(&self, a: &BigDecimal, b: &BigDecimal) -> BigDecimal` (line 231)
- `Calc::sub(&self, a: &BigDecimal, b: &BigDecimal) -> BigDecimal` (line 235)
- `Calc::mul(&self, a: &BigDecimal, b: &BigDecimal) -> BigDecimal` (line 240)
- `Calc::div(&self, a: &BigDecimal, b: &BigDecimal) -> BigDecimal` (line 244)
- `Calc::sqrt(&self, a: &BigDecimal) -> Option<BigDecimal>` (line 249)
- `Calc::exp(&self, a: &BigDecimal) -> BigDecimal` (line 253)
- `Calc::epsilon(&self) -> BigDecimal` (line 258)
- `Cx::real(re: BigDecimal) -> Self` (line 277)
- `Cx::zero() -> Self` (line 284)
- `Cx::is_real(&self) -> bool` (line 288)
- `Calc::cx(&self, re: BigDecimal, im: BigDecimal) -> Cx` (line 298)
- `Calc::cx_real(&self, re: BigDecimal) -> Cx` (line 302)
- `Calc::cx_add(&self, a: &Cx, b: &Cx) -> Cx` (line 306)
- `Calc::cx_neg(&self, a: &Cx) -> Cx` (line 313)
- `Calc::cx_sub(&self, a: &Cx, b: &Cx) -> Cx` (line 320)
- `Calc::cx_mul(&self, a: &Cx, b: &Cx) -> Cx` (line 324)
- `Calc::cx_scale(&self, s: &BigDecimal, z: &Cx) -> Cx` (line 332)
- `Calc::cx_div(&self, a: &Cx, b: &Cx) -> Option<Cx>` (line 340)
- `Calc::cx_abs(&self, z: &Cx) -> BigDecimal` (line 357)
- `Calc::cx_arg(&self, z: &Cx) -> BigDecimal` (line 363)
- `Calc::cx_exp(&self, z: &Cx) -> Cx` (line 390)
- `Calc::cx_ln(&self, z: &Cx) -> Result<Cx, HpError>` (line 402)
- `Calc::cx_sqrt(&self, z: &Cx) -> Result<Cx, HpError>` (line 420)
- `Calc::cx_sin(&self, z: &Cx) -> Cx` (line 441)
- `Calc::cx_cos(&self, z: &Cx) -> Cx` (line 452)
- `Calc::cx_sinh(&self, z: &Cx) -> Cx` (line 463)
- `Calc::cx_cosh(&self, z: &Cx) -> Cx` (line 474)
- `Calc::cx_asin(&self, z: &Cx) -> Result<Cx, HpError>` (line 485)
- `Calc::cx_acos(&self, z: &Cx) -> Result<Cx, HpError>` (line 500)
- `Calc::cx_atan(&self, z: &Cx) -> Result<Cx, HpError>` (line 506)
- `Calc::cx_asinh(&self, z: &Cx) -> Result<Cx, HpError>` (line 525)
- `Calc::cx_acosh(&self, z: &Cx) -> Result<Cx, HpError>` (line 536)
- `Calc::cx_atanh(&self, z: &Cx) -> Result<Cx, HpError>` (line 548)
- `Calc::cx_int_power(&self, base: &Cx, exponent: i64) -> Cx` (line 561)
- `Calc::cx_power(&self, base: &Cx, exponent: &Cx) -> Result<Cx, HpError>` (line 584)
- `Calc::cx_nroot(&self, z: &Cx, degree: i64) -> Result<Cx, HpError>` (line 610)
- `fn int(n: i64) -> BigDecimal` (line 620)
- `fn exact_rational(term: &Term) -> Option<Rat>` (line 630)
- `fn eval(term: &Term, calc: &Calc) -> Result<Cx, HpError>` (line 651)
- `fn number_cx(value: Value, calc: &Calc) -> Result<Cx, HpError>` (line 711)
- `fn number(value: Value, calc: &Calc) -> Result<BigDecimal, HpError>` (line 723)
- `fn algebraic_to_decimal(a: Algebraic, calc: &Calc) -> Result<BigDecimal, HpError>` (line 733)
- `fn float(f: f64) -> Result<BigDecimal, HpError>` (line 754)
- `fn apply_op( op: OpKind, a: Option<BigDecimal>, b: Option<BigDecimal>, calc: &Calc, ) -> Result<BigDecimal, HpError>` (line 762)
- `fn apply_op_cx(op: OpKind, a: Option<Cx>, b: Option<Cx>, calc: &Calc) -> Result<Cx, HpError>` (line 797)
- `fn constant(name: &str, calc: &Calc) -> Result<BigDecimal, HpError>` (line 831)
- `fn catalan(calc: &Calc) -> BigDecimal` (line 851)
- `fn euler_mascheroni(calc: &Calc) -> BigDecimal` (line 879)
- `fn constant_cx(name: &str, calc: &Calc) -> Result<Cx, HpError>` (line 906)
- `fn pi(calc: &Calc) -> BigDecimal` (line 914)
- `fn ln(x: &BigDecimal, calc: &Calc) -> Result<BigDecimal, HpError>` (line 922)
- `fn ln2(calc: &Calc) -> BigDecimal` (line 957)
- `fn atanh_series(t: &BigDecimal, calc: &Calc) -> BigDecimal` (line 963)
- `fn atan(x: &BigDecimal, calc: &Calc) -> BigDecimal` (line 982)
- `fn sin(x: &BigDecimal, calc: &Calc) -> BigDecimal` (line 1039)
- `fn cos(x: &BigDecimal, calc: &Calc) -> BigDecimal` (line 1063)
- `fn reduce_angle(x: &BigDecimal, calc: &Calc) -> BigDecimal` (line 1087)
- `fn erf(x: &BigDecimal, calc: &Calc) -> BigDecimal` (line 1096)
- `fn erfc(x: &BigDecimal, calc: &Calc) -> BigDecimal` (line 1111)
- `fn erf_taylor(x: &BigDecimal, calc: &Calc) -> BigDecimal` (line 1130)
- `fn erfc_fraction(x: &BigDecimal, calc: &Calc) -> BigDecimal` (line 1155)
- `fn gamma_fn(z: &BigDecimal, outer: &Calc) -> Result<BigDecimal, HpError>` (line 1199)
- `fn gamma_spouge(z: &BigDecimal, calc: &Calc, a: u64) -> BigDecimal` (line 1245)
- `fn beta_fn(a: &BigDecimal, b: &BigDecimal, calc: &Calc) -> Result<BigDecimal, HpError>` (line 1283)
- `fn series_epsilon(calc: &Calc) -> BigDecimal` (line 1299)
- `fn integer_order_decimal(nu: &BigDecimal) -> Option<i64>` (line 1305)
- `fn bessel_asymptotic_jy_hp( nu: &BigDecimal, x: &BigDecimal, calc: &Calc, ) -> Result<(BigDecimal, BigDecimal), HpError>` (line 1310)
- `fn bessel_asymptotic_ik_hp( nu: &BigDecimal, x: &BigDecimal, calc: &Calc, ) -> Result<(BigDecimal, BigDecimal), HpError>` (line 1369)
- `fn bessel_j_or_i_hp( nu: &BigDecimal, x: &BigDecimal, calc: &Calc, alternating: bool, ) -> Result<BigDecimal, HpError>` (line 1418)
- `fn bessel_y0_hp(x: &BigDecimal, calc: &Calc) -> Result<BigDecimal, HpError>` (line 1491)
- `fn bessel_y1_hp(x: &BigDecimal, calc: &Calc) -> Result<BigDecimal, HpError>` (line 1524)
- `fn bessel_k0_hp(x: &BigDecimal, calc: &Calc) -> Result<BigDecimal, HpError>` (line 1562)
- `fn bessel_k1_hp(x: &BigDecimal, calc: &Calc) -> Result<BigDecimal, HpError>` (line 1590)
- `fn bessel_y_hp(nu: &BigDecimal, x: &BigDecimal, calc: &Calc) -> Result<BigDecimal, HpError>` (line 1625)
- `fn bessel_k_hp(nu: &BigDecimal, x: &BigDecimal, calc: &Calc) -> Result<BigDecimal, HpError>` (line 1661)
- `fn power(base: &BigDecimal, exponent: &BigDecimal, calc: &Calc) -> Result<BigDecimal, HpError>` (line 1692)
- `fn int_power(base: &BigDecimal, exponent: i64, calc: &Calc) -> BigDecimal` (line 1719)
- `fn floored_mod(a: &BigDecimal, b: &BigDecimal, calc: &Calc) -> Result<BigDecimal, HpError>` (line 1734)
- `fn truncate(x: &BigDecimal) -> BigDecimal` (line 1743)
- `fn floor(x: &BigDecimal) -> BigDecimal` (line 1748)
- `fn ceil(x: &BigDecimal) -> BigDecimal` (line 1759)
- `fn sign(x: &BigDecimal) -> BigDecimal` (line 1771)
- `fn reciprocal(x: &BigDecimal, calc: &Calc) -> Result<BigDecimal, HpError>` (line 1783)
- `fn apply_call(name: &str, values: &[BigDecimal], calc: &Calc) -> Result<BigDecimal, HpError>` (line 1793)
- `fn apply_call_cx(name: &str, values: &[Cx], calc: &Calc) -> Result<Cx, HpError>` (line 1933)
- `fn exact_special_cx(name: &str, args: &[Term], calc: &Calc) -> Option<Result<Cx, HpError>>` (line 2079)
- `fn imaginary_pi_multiple(term: &Term) -> Option<crate::symbolic::value::Rat>` (line 2137)
- `fn imaginary_product(factors: &[Term]) -> Option<crate::symbolic::value::Rat>` (line 2153)
- `fn flatten_product<'a>(term: &'a Term, out: &mut Vec<&'a Term>)` (line 2181)
- `fn all_real(values: &[Cx]) -> Option<Vec<BigDecimal>>` (line 2193)
- `fn real_int(z: &Cx) -> Result<i64, HpError>` (line 2201)
- `fn unary_cx<F>(values: &[Cx], f: F) -> Result<Cx, HpError> where F: FnOnce(&Cx) -> Result<Cx, HpError>,` (line 2211)
- `fn binary_cx<F>(values: &[Cx], f: F) -> Result<Cx, HpError> where F: FnOnce(&Cx, &Cx) -> Result<Cx, HpError>,` (line 2221)
- `fn unary<F>(values: &[BigDecimal], f: F) -> Result<BigDecimal, HpError> where F: FnOnce(&BigDecimal) -> Result<BigDecimal, HpError>,` (line 2231)
- `fn binary<F>(values: &[BigDecimal], f: F) -> Result<BigDecimal, HpError> where F: FnOnce(&BigDecimal, &BigDecimal) -> Result<BigDecimal, HpError>,` (line 2241)
- `fn sinh(x: &BigDecimal, calc: &Calc) -> BigDecimal` (line 2251)
- `fn cosh(x: &BigDecimal, calc: &Calc) -> BigDecimal` (line 2257)
- `fn asin(x: &BigDecimal, calc: &Calc) -> Result<BigDecimal, HpError>` (line 2263)
- `fn asinh(x: &BigDecimal, calc: &Calc) -> BigDecimal` (line 2281)
- `fn acosh(x: &BigDecimal, calc: &Calc) -> Result<BigDecimal, HpError>` (line 2289)
- `fn atanh(x: &BigDecimal, calc: &Calc) -> Result<BigDecimal, HpError>` (line 2300)
- `fn nroot(x: &BigDecimal, n: &BigDecimal, calc: &Calc) -> Result<BigDecimal, HpError>` (line 2310)
- `fn fold_compare(values: &[BigDecimal], smallest: bool) -> BigDecimal` (line 2322)
- `fn factorial(values: &[BigDecimal]) -> Result<BigDecimal, HpError>` (line 2342)
- `fn binomial(values: &[BigDecimal]) -> Result<BigDecimal, HpError>` (line 2360)
- `fn integer_op(a: &BigDecimal, b: &BigDecimal, quotient: bool) -> Result<BigDecimal, HpError>` (line 2384)
- `fn format_complex(value: &Cx, digits: usize) -> String` (line 2402)
- `fn format_imaginary(im: &BigDecimal, digits: usize) -> String` (line 2433)
- `fn format_decimal(value: &BigDecimal, digits: usize) -> String` (line 2444)

### `symbolic/builtins.rs`

- `pub fn constant_name(name: &str) -> Option<&'static str>` (line 20)
- `pub fn constant_symbol(canonical: &str) -> Value` (line 44)
- `pub fn constant_value(canonical: &str) -> f64` (line 52)
- `pub fn call_builtin(name: &str, args: &[Value]) -> Result<Value, String>` (line 71)
- `fn complex_log(name: &str, value: Value, base: Value, n: usize) -> Value` (line 526)
- `pub const fn sub(a: Z, b: Z) -> Z` (line 555)
- `pub fn div(a: Z, b: Z) -> Z` (line 559)
- `pub fn exp(a: Z) -> Z` (line 568)
- `pub fn sin(a: Z) -> Z` (line 573)
- `pub fn cos(a: Z) -> Z` (line 577)
- `pub fn tan(a: Z) -> Z` (line 581)
- `pub fn cot(a: Z) -> Z` (line 585)
- `pub fn sinh(a: Z) -> Z` (line 589)
- `pub fn cosh(a: Z) -> Z` (line 593)
- `pub fn tanh(a: Z) -> Z` (line 597)
- `pub fn coth(a: Z) -> Z` (line 601)
- `fn complex_transcendental(name: &str, a: Value) -> Option<Value>` (line 609)
- `pub fn gamma(x: f64) -> f64` (line 648)
- `pub fn erf(x: f64) -> f64` (line 693)
- `pub fn erfc(x: f64) -> f64` (line 718)
- `fn gser(x: f64) -> f64` (line 739)
- `fn gcf(x: f64) -> f64` (line 760)
- `fn integer_order(nu: f64) -> Option<i64>` (line 799)
- `fn bessel_j_series(nu: f64, x: f64) -> f64` (line 811)
- `fn bessel_i_series(nu: f64, x: f64) -> f64` (line 827)
- `fn bessel_j0_series(x: f64) -> f64` (line 843)
- `fn bessel_j1_series(x: f64) -> f64` (line 859)
- `fn bessel_i0_series(x: f64) -> f64` (line 876)
- `fn bessel_i1_series(x: f64) -> f64` (line 892)
- `fn bessel_y0_series(x: f64) -> f64` (line 909)
- `fn bessel_y1_series(x: f64) -> f64` (line 930)
- `fn bessel_k0_series(x: f64) -> f64` (line 952)
- `fn bessel_k1_series(x: f64) -> f64` (line 971)
- `fn bessel_k_order(n: i64, x: f64) -> f64` (line 991)
- `fn bessel_jy_asymptotic(nu: f64, x: f64) -> (f64, f64)` (line 1015)
- `fn bessel_ik_asymptotic(nu: f64, x: f64) -> (f64, f64)` (line 1050)
- `pub fn bessel_j(nu: f64, x: f64) -> f64` (line 1074)
- `pub fn bessel_i(nu: f64, x: f64) -> f64` (line 1106)
- `pub fn bessel_y(nu: f64, x: f64) -> f64` (line 1137)
- `fn bessel_y0_y1(n: i64, x: f64) -> f64` (line 1154)
- `pub fn bessel_k(nu: f64, x: f64) -> f64` (line 1179)
- `pub fn fold( args: &[Value], cmp: fn(Value, Value) -> Ordering, keep: Ordering, ) -> Result<Value, String>` (line 1195)
- `pub fn cmp_values(a: Value, b: Value) -> Ordering` (line 1217)
- `pub fn sign_value(v: Value) -> Value` (line 1233)
- `pub fn csgn_value(v: Value) -> Value` (line 1268)
- `pub fn binomial_value(n: Value, k: Value) -> Value` (line 1298)
- `fn binomial_exact(n: Rat, k: i128) -> Option<Rat>` (line 1317)
- `pub fn iquo_value(a: Value, b: Value) -> Value` (line 1334)
- `pub fn irem_value(a: Value, b: Value) -> Value` (line 1349)
- `pub fn gcd_value(a: Value, b: Value) -> Value` (line 1355)
- `pub fn lcm_value(a: Value, b: Value) -> Value` (line 1366)
- `pub const fn integer_gcd(mut x: u128, mut y: u128) -> u128` (line 1375)
- `pub fn gcd(mut x: f64, mut y: f64) -> f64` (line 1385)
- `pub(crate) fn is_prime(n: i128) -> bool` (line 1405)
- `pub(crate) fn nth_prime(n: usize) -> i128` (line 1427)
- `pub(crate) fn integer_sqrt(n: i128) -> i128` (line 1440)
- `pub(crate) fn next_prime(n: i128) -> i128` (line 1454)
- `pub(crate) fn prev_prime(n: i128) -> i128` (line 1464)

### `symbolic/calculus.rs`

- `pub fn command(name: &str, children: &[Term]) -> Option<Term>` (line 33)
- `fn keep(term: Term) -> Term` (line 121)
- `fn value_of(term: &Term) -> Option<Value>` (line 128)
- `fn as_equation(term: &Term) -> Option<(&str, &Term)>` (line 133)
- `fn substitute(term: &Term, name: &str, value: &Term) -> Term` (line 145)
- `fn substitute_all(terms: &[Term], name: &str, value: &Term) -> Vec<Term>` (line 155)
- `const fn undefined() -> Term` (line 162)
- `fn infinity(positive: bool) -> Term` (line 166)
- `fn eval(children: &[Term]) -> Option<Term>` (line 182)
- `fn simplify(children: &[Term]) -> Option<Term>` (line 205)
- `fn limit_of(f: &Term, var: &str, point: &Term) -> Term` (line 231)
- `fn eval_at(f: &Term, var: &str, at: f64) -> Option<f64>` (line 273)
- `fn analyze(samples: &[f64]) -> Side` (line 283)
- `fn merge_sides(left: &Side, right: &Side) -> Term` (line 303)
- `fn snap(value: f64) -> Term` (line 326)
- `fn named_constant(value: f64) -> Option<Term>` (line 341)
- `fn point_value(point: &Term) -> Option<f64>` (line 366)
- `fn solve(children: &[Term]) -> Option<Term>` (line 378)
- `fn as_function(term: &Term) -> Term` (line 413)
- `fn solve_linear_system(equations: &[&Term], vars: &[&str]) -> Option<Term>` (line 426)
- `fn eval_at_all(term: &Term, vars: &[&str], values: &[Rat]) -> Option<Rat>` (line 476)
- `fn gauss_eliminate(matrix: &[Vec<Rat>], right: &[Rat]) -> Option<Vec<Rat>>` (line 489)
- `fn solve_for(f: &Term, var: &str) -> Option<Term>` (line 525)
- `fn linear(b: &Value, c: &Value) -> Option<Term>` (line 563)
- `fn set_or_single(first: Value, second: Value, discriminant: Value) -> Term` (line 574)
- `fn root_of(expr: &Term, var: &str) -> Term` (line 584)
- `fn close_enough(a: &Value, b: &Value) -> bool` (line 591)
- `fn fits(predicted: &Value, actual: &Value) -> bool` (line 598)
- `fsolve` is dispatched here but implemented in `symbolic/fsolve.rs`.
- `fn dsolve(children: &[Term]) -> Option<Term>` (line 726)
- `fn is_derivative_eq(term: &Term) -> bool` (line 880)
- `fn contains_dep_call(term: &Term, dep_name: &str) -> bool` (line 896)
- `fn separable_factor<'a>(term: &'a Term, dep_name: &str, _ind_name: &str) -> Option<&'a Term>` (line 908)
- `fn is_dep_call(term: &Term, dep_name: &str) -> bool` (line 938)
- `fn linear_coeff_in_y<'a>(term: &'a Term, dep_name: &str) -> Option<Term>` (line 947)
- `fn integrate_wrt(expr: &Term, var: &str) -> Option<Term>` (line 988)
- `fn solve_for_constant(term: &Term, name: &str) -> Option<Rat>` (line 1111)
- `fn rsolve(children: &[Term]) -> Option<Term>` (line 1145)
- `fn parse_recurrence_side(rhs: &Term, fname: &str, nvar: &str) -> Option<(Vec<Rat>, Rat)>` (line 1211)
- `fn collect_signed_terms(term: &Term, sign: i128, out: &mut Vec<(i128, Term)>)` (line 1245)
- `fn classify_recurrence_term(term: &Term, fname: &str, nvar: &str) -> Option<RecurrenceTerm>` (line 1272)
- `fn recurrence_lag(term: &Term, fname: &str, nvar: &str) -> Option<usize>` (line 1302)
- `fn signed_rat(sign: i128, value: Rat) -> Option<Rat>` (line 1343)
- `fn exact_rat(term: &Term) -> Option<Rat>` (line 1347)
- `fn exact_index(term: &Term) -> Option<usize>` (line 1354)
- `fn solve_first_order( a1: Rat, constant: Rat, initials: &std::collections::BTreeMap<usize, Rat>, nvar: &str, ) -> Option<Term>` (line 1363)
- `fn solve_second_order( a1: Rat, a2: Rat, constant: Rat, initials: &std::collections::BTreeMap<usize, Rat>, nvar: &str, ) -> Option<Term>` (line 1396)
- `fn algebraic_pow(mut base: Algebraic, mut exponent: usize) -> Option<Algebraic>` (line 1481)
- `fn algebraic_mul_int(value: Algebraic, integer: usize) -> Option<Algebraic>` (line 1495)
- `fn rational_power_term(root: Algebraic, nvar: &str) -> Term` (line 1501)
- `fn scale_exact_term(coefficient: Rat, term: Term) -> Option<Term>` (line 1514)
- `fn scale_algebraic_term(coefficient: Algebraic, term: Term) -> Option<Term>` (line 1518)
- `fn add_terms(parts: Vec<Term>) -> Term` (line 1534)
- `fn isolve(children: &[Term]) -> Option<Term>` (line 1552)
- `fn collect_vars<'a>(term: &'a Term, out: &mut Vec<&'a str>)` (line 1599)
- `fn linear_in_var(lhs: &Term, rhs: &Term, var: &str) -> Option<(Rat, Rat)>` (line 1614)
- `fn linear_in_two(lhs: &Term, rhs: &Term, v1: &str, v2: &str) -> Option<(Rat, Rat, Rat)>` (line 1631)
- `fn solve_diophantine(v1: &str, v2: &str, a1: Rat, a2: Rat, c: Rat) -> Option<Term>` (line 1653)
- `fn extended_gcd(a: i128, b: i128) -> Option<(i128, i128)>` (line 1741)
- `fn msolve(children: &[Term]) -> Option<Term>` (line 1773)
- `fn mod_inverse(a: i128, m: i128) -> Option<i128>` (line 1869)
- `fn diff_command(children: &[Term]) -> Option<Term>` (line 1880)
- `fn int_command(children: &[Term]) -> Option<Term>` (line 1917)
- `fn limit(children: &[Term]) -> Option<Term>` (line 1957)
- `fn limit_of_one_sided(f: &Term, var: &str, point: &Term, side: LimitSide) -> Term` (line 1982)
- `fn series_command(children: &[Term]) -> Option<Term>` (line 2032)
- `fn taylor_command(children: &[Term]) -> Option<Term>` (line 2147)
- `fn parse_series_args(children: &[Term]) -> Option<(&Term, &str, &Term, usize)>` (line 2152)
- `fn sum_command(children: &[Term]) -> Option<Term>` (line 2181)
- `fn product_command(children: &[Term]) -> Option<Term>` (line 2266)
- `fn sum_inert(children: &[Term]) -> Option<Term>` (line 2311)
- `fn product_inert(children: &[Term]) -> Option<Term>` (line 2319)
- `fn sum_formula_linear_symbolic(n: &Term) -> Option<Term>` (line 2329)
- `fn sum_formula_square_symbolic(n: &Term) -> Option<Term>` (line 2339)
- `fn sum_formula_cube_symbolic(n: &Term) -> Option<Term>` (line 2359)
- `fn sum_formula_linear(n: i128) -> Option<Term>` (line 2373)
- `fn sum_formula_square(n: i128) -> Option<Term>` (line 2385)
- `fn sum_formula_cube(n: i128) -> Option<Term>` (line 2398)
- `fn is_power_of_var(term: &Term, var: &str) -> bool` (line 2407)
- `fn power_of_var(term: &Term, var: &str) -> Option<i128>` (line 2422)
- `fn D_command(children: &[Term]) -> Option<Term>` (line 2449)
- `fn lazy_command(name: &str, children: &[Term]) -> Option<Term>` (line 2490)
- `fn value_command(children: &[Term]) -> Option<Term>` (line 2498)
- `fn numer(children: &[Term]) -> Option<Term>` (line 2526)
- `fn denom(children: &[Term]) -> Option<Term>` (line 2538)
- `fn coeff(children: &[Term]) -> Option<Term>` (line 2550)
- `fn coeff_of(p: &Term, x: &str, n: i64) -> Term` (line 2567)
- `fn coeff_value(p: &Term, x: &str, n: i64) -> Term` (line 2587)
- `const fn is_zero_term(term: &Term) -> bool` (line 2680)
- `fn subs(children: &[Term]) -> Option<Term>` (line 2686)
- `fn collect(children: &[Term]) -> Option<Term>` (line 2711)
- `fn combine(children: &[Term]) -> Option<Term>` (line 2727)
- `fn factor_command(children: &[Term]) -> Option<Term>` (line 2740)
- `fn normal_command(children: &[Term]) -> Option<Term>` (line 2753)
- `fn convert_command(children: &[Term]) -> Option<Term>` (line 2766)
- `fn ifactor_command(children: &[Term]) -> Option<Term>` (line 2791)
- `fn polynomial_rem_command(children: &[Term]) -> Option<Term>` (line 2870)
- `fn polynomial_gcd_command(children: &[Term]) -> Option<Term>` (line 2897)
- `fn polynomial_lcm_command(children: &[Term]) -> Option<Term>` (line 2903)
- `fn polynomial_common_command(children: &[Term], combine: ContentCombine) -> Option<Term>` (line 2913)
- `fn numeric_term(term: &Term) -> bool` (line 2944)
- `fn numeric_builtin(name: &str, children: &[Term]) -> Option<Term>` (line 2950)
- `fn single_variable(children: &[Term]) -> Option<String>` (line 2961)
- `fn poly_is_zero(poly: &[Rat]) -> bool` (line 2973)
- `fn poly_gcd(left: &[Rat], right: &[Rat]) -> Option<Vec<Rat>>` (line 2978)
- `fn monic(poly: &[Rat]) -> Option<Vec<Rat>>` (line 2992)
- `fn normalize_polynomial( poly: &[Rat], left: &[Rat], right: &[Rat], combine: ContentCombine, ) -> Option<Vec<Rat>>` (line 3009)
- `fn integer_content(poly: &[Rat]) -> Option<u128>` (line 3036)
- `fn primitive_integer(poly: &[Rat]) -> Option<Vec<Rat>>` (line 3052)
- `const fn gcd_u128(mut a: u128, mut b: u128) -> u128` (line 3086)
- `fn lcm_u128(a: u128, b: u128) -> Option<u128>` (line 3095)
- `fn number_theory_command(name: &str, children: &[Term]) -> Option<Term>` (line 3109)
- `pub fn fdiscont_command(children: &[Term]) -> Option<Term>` (line 3230)
- `pub fn discont_command(children: &[Term]) -> Option<Term>` (line 3239)
- `pub fn iscont_command(children: &[Term]) -> Option<Term>` (line 3252)

### `symbolic/collect.rs`

- `pub fn collected(term: &Term) -> Option<&Term>` (line 30)
- `pub fn collect(p: &Term, var: &str) -> Term` (line 43)
- `fn flatten(term: &Term, positive: bool, out: &mut Vec<Term>)` (line 74)
- `fn degree_and_coeff(term: &Term, var: &str) -> (i64, Term)` (line 97)
- `fn x_power(term: &Term, var: &str) -> Option<i64>` (line 127)
- `fn product(factors: Vec<Term>) -> Term` (line 150)
- `fn power_product(coeff: Term, var: &str, degree: i64) -> Term` (line 164)
- `fn sum_terms(terms: &[Term]) -> Term` (line 184)
- `fn split_sign(term: &Term) -> (bool, Term)` (line 210)
- `fn negate(term: &Term) -> Term` (line 240)

### `symbolic/combine.rs`

- `pub fn combine(term: &Term) -> Term` (line 12)
- `fn fold_power(args: &[Term]) -> Term` (line 32)
- `fn fold_ln_call(args: &[Term]) -> Term` (line 43)
- `fn as_log(term: &Term) -> Option<(Base<'_>, &Term)>` (line 63)
- `fn same_base(left: &Base<'_>, right: &Base<'_>) -> bool` (line 78)
- `fn fold_logs(node: &Term) -> Term` (line 86)
- `fn build_log(base: &Base<'_>, numerator: Vec<Term>, denominator: Vec<Term>) -> Term` (line 143)
- `fn as_exp(term: &Term) -> Option<&Term>` (line 160)
- `fn fold_product(args: &[Term]) -> Term` (line 167)
- `fn fold_quotient(args: &[Term]) -> Term` (line 233)
- `fn sqrt_arg(term: &Term) -> Option<&Term>` (line 249)
- `fn as_trig(term: &Term) -> Option<(&str, &Term)>` (line 261)
- `fn trig_product(factors: &[Term]) -> Option<Term>` (line 270)
- `fn cos(argument: Term) -> Term` (line 320)
- `fn sin(argument: Term) -> Term` (line 324)
- `fn add(left: Term, right: Term) -> Term` (line 328)
- `fn sub(left: Term, right: Term) -> Term` (line 332)
- `fn div(numerator: Term, denominator: Term) -> Term` (line 336)
- `fn mul_num(term: Term, coefficient: Value) -> Term` (line 341)
- `fn scale(coefficient: Value, term: Term) -> Term` (line 350)
- `fn flatten_sum(term: &Term, positive: bool, out: &mut Vec<(bool, Term)>)` (line 359)
- `fn flatten_product(term: &Term, out: &mut Vec<Term>)` (line 381)
- `fn rebuild_sum(items: Vec<(bool, Term)>) -> Term` (line 393)
- `fn rebuild_product(factors: Vec<Term>) -> Term` (line 408)
- `fn term_eq(left: &Term, right: &Term) -> bool` (line 422)
- `fn terms_eq(left: &[Term], right: &[Term]) -> bool` (line 437)

### `symbolic/control_flow.rs`

- `IfBranch::new(condition: &str, then_expr: &str) -> Self` (line 18)
- `IfBranch::add_elif(&mut self, condition: &str, expr: &str)` (line 27)
- `IfBranch::set_else(&mut self, expr: &str)` (line 32)
- `IfBranch::evaluate(&self, context: &std::collections::HashMap<String, f64>) -> String` (line 37)
- `ForLoop::new(var: &str, start: f64, end: f64, body: &str) -> Self` (line 64)
- `ForLoop::execute(&self, context: &mut std::collections::HashMap<String, f64>) -> Vec<String>` (line 74)
- `WhileLoop::new(condition: &str, body: &str) -> Self` (line 95)
- `WhileLoop::execute(&self, context: &mut std::collections::HashMap<String, f64>) -> Vec<String>` (line 104)
- `Procedure::new(name: &str, params: Vec<String>, body: &str) -> Self` (line 125)
- `Procedure::call(&self, args: Vec<f64>) -> String` (line 134)
- `Return::new(value: &str) -> Self` (line 145)
- `pub fn type_check(expr: &str, typename: &str) -> bool` (line 160)
- `pub fn whattype(expr: &str) -> String` (line 172)
- `pub fn eval_expr(expr: &str, eq: &str) -> String` (line 186)
- `pub fn evalf_expr(expr: &str) -> f64` (line 192)
- `pub fn evalc_expr(expr: &str) -> String` (line 198)
- `pub fn print_expr(args: Vec<&str>) -> String` (line 204)
- `pub fn lprint_expr(args: Vec<&str>) -> String` (line 210)
- `pub fn error_raise(msg: &str) -> String` (line 216)
- `fn evaluate_condition_simple(cond: &str, context: &std::collections::HashMap<String, f64>) -> bool` (line 221)

### `symbolic/convert.rs`

- `pub fn convert(term: &Term, form: &str, variable: Option<&str>) -> Term` (line 39)
- `fn to_exp(term: &Term) -> Term` (line 62)
- `fn exponentials(argument: &Term) -> (Term, Term)` (line 123)
- `fn real_exponentials(argument: &Term) -> (Term, Term)` (line 129)
- `fn hyperbolic(argument: Term, even: bool) -> Term` (line 137)
- `fn quotient(pair: (Term, Term), flipped: bool) -> Term` (line 148)
- `fn exponential(argument: Term) -> Term` (line 157)
- `fn to_trig(term: &Term) -> Term` (line 167)
- `fn exponential_to_trig(argument: Term) -> Term` (line 180)
- `fn strip_imaginary(term: &Term) -> Option<Term>` (line 211)
- `fn is_imaginary_unit(term: &Term) -> bool` (line 234)
- `fn split_add(term: &Term) -> Option<(Term, Term)>` (line 244)
- `fn flatten_add(term: &Term, out: &mut Vec<Term>)` (line 265)
- `fn sum_list(terms: Vec<Term>) -> Term` (line 276)
- `const fn is_zero(term: &Term) -> bool` (line 284)
- `fn contains_imaginary(term: &Term) -> bool` (line 289)
- `fn to_tan(term: &Term) -> Term` (line 308)
- `fn cosine_power(base: &Term, exponent: &Term) -> Option<Term>` (line 336)
- `fn sine_power(base: &Term, exponent: &Term) -> Option<Term>` (line 361)
- `pub(crate) fn to_parfrac(term: &Term, variable: Option<&str>) -> Term` (line 395)
- `fn as_fraction(term: &Term) -> (Term, Term)` (line 440)
- `fn single_variable(terms: &[&Term]) -> Option<String>` (line 456)
- `fn denominator_factors(factored: &Term, variable: &str) -> Option<(Rat, Vec<FactorEntry>)>` (line 474)
- `fn factor_columns(divisor: &[Rat], factors: &[FactorEntry]) -> Option<Vec<Column>>` (line 514)
- `fn coefficient_system(columns: &[Column], remainder: &[Rat]) -> Option<(Vec<Vec<Rat>>, Vec<Rat>)>` (line 537)
- `fn assemble(quotient: Vec<Rat>, solution: &[Rat], columns: &[Column], variable: &str) -> Term` (line 563)
- `fn assemble_piece(numerator: &[Rat], factor: &Term, power: usize, variable: &str) -> (bool, Term)` (line 601)
- `fn to_horner(term: &Term, variable: Option<&str>) -> Term` (line 634)
- `pub(crate) fn coefficients_term(term: &Term, variable: &str) -> Option<Vec<Term>>` (line 675)
- `fn contains_variable(term: &Term, variable: &str) -> bool` (line 742)
- `const fn is_one(term: &Term) -> bool` (line 752)
- `fn coefficient_add(left: Term, right: Term) -> Term` (line 758)
- `fn coefficient_mul(left: Term, right: Term) -> Term` (line 774)
- `fn coefficient_div(numerator: Term, denominator: Term) -> Term` (line 790)
- `fn poly_neg_term(coefficients: &[Term]) -> Vec<Term>` (line 799)
- `fn poly_add_term(left: &[Term], right: &[Term]) -> Vec<Term>` (line 811)
- `fn poly_mul_term(left: &[Term], right: &[Term]) -> Vec<Term>` (line 822)
- `fn to_rational(term: &Term) -> Term` (line 840)
- `fn exact_rational(value: f64) -> Option<Rat>` (line 866)
- `fn pin(term: Term) -> Term` (line 904)
- `fn binary_polynomial(coefficients: &[Rat], variable: &str) -> Term` (line 913)
- `fn binarize(term: &Term) -> Term` (line 918)
- `fn flatten_product(term: &Term, out: &mut Vec<Term>)` (line 936)
- `fn product(factors: Vec<Term>) -> Term` (line 948)
- `fn solve(matrix: &[Vec<Rat>], right: &[Rat]) -> Option<Vec<Rat>>` (line 965)
- `const fn num(value: i128) -> Term` (line 999)
- `const fn imaginary() -> Term` (line 1003)
- `fn add(left: Term, right: Term) -> Term` (line 1007)
- `fn sub(left: Term, right: Term) -> Term` (line 1011)
- `fn mul(left: Term, right: Term) -> Term` (line 1015)
- `fn div(left: Term, right: Term) -> Term` (line 1019)
- `fn neg(term: Term) -> Term` (line 1023)
- `fn pow(base: Term, exponent: i128) -> Term` (line 1027)
- `fn call(name: &str, argument: Term) -> Term` (line 1031)
- `pub fn to_meijer_g(term: &Term) -> Term` (line 1040)
- `pub fn to_modified_meijer_g(term: &Term) -> Term` (line 1045)
- `pub fn to_degrees(term: &Term) -> Term` (line 1050)
- `pub fn to_polar(term: &Term) -> Term` (line 1055)
- `pub fn to_radians(term: &Term) -> Term` (line 1060)
- `pub fn to_exponential_integral(term: &Term) -> Term` (line 1065)

### `symbolic/diff.rs`

- `pub fn diff(children: &[Term]) -> Option<Term>` (line 23)
- `pub(crate) fn derivative(expr: &Term, variable: &str) -> Option<Term>` (line 43)
- `fn derivatives(args: &[Term], variable: &str) -> Option<Vec<Term>>` (line 84)
- `fn subtracted(terms: Vec<Term>) -> Term` (line 93)
- `fn product_rule(args: &[Term], variable: &str) -> Option<Term>` (line 103)
- `fn quotient(numerator: &Term, denominator: &Term, dnum: Term, dden: Term) -> Term` (line 120)
- `fn power_rule(expr: &Term, args: &[Term], variable: &str) -> Option<Term>` (line 131)
- `fn call_rule(name: &str, args: &[Term], variable: &str) -> Option<Term>` (line 167)
- `fn outer_derivative(name: &str, argument: &Term) -> Option<Term>` (line 197)
- `pub(crate) fn logarithm(base: &Term) -> Term` (line 263)
- `fn reduced(fraction: Term) -> Term` (line 274)
- `fn has_composite_call(term: &Term) -> bool` (line 284)
- `pub(crate) fn mentions(term: &Term, variable: &str) -> bool` (line 295)
- `pub(crate) fn flatten_product(term: Term, out: &mut Vec<Term>)` (line 304)
- `pub(crate) const fn is_zero(term: &Term) -> bool` (line 319)
- `pub(crate) fn is_one(term: &Term) -> bool` (line 323)
- `const fn zero() -> Term` (line 327)
- `pub(crate) const fn one() -> Term` (line 331)
- `pub(crate) const fn two() -> Term` (line 335)
- `pub(crate) const fn num(value: i128) -> Term` (line 339)
- `pub(crate) fn add(terms: Vec<Term>) -> Term` (line 345)
- `pub(crate) fn sub(left: Term, right: Term) -> Term` (line 369)
- `pub(crate) fn mul(factors: Vec<Term>) -> Term` (line 384)
- `fn absorb_product(factor: Term, coefficient: &mut Value, parts: &mut Vec<Term>)` (line 411)
- `pub(crate) fn div(numerator: Term, denominator: Term) -> Term` (line 425)
- `pub(crate) fn negate(term: Term) -> Term` (line 447)
- `pub(crate) fn pow(base: Term, exponent: Term) -> Term` (line 469)
- `pub(crate) fn call(name: &str, argument: Term) -> Term` (line 499)

### `symbolic/expand.rs`

- `pub fn expanded(term: &Term) -> Option<&Term>` (line 52)
- `pub fn expand(term: &Term) -> Term` (line 70)
- `fn summands(term: &Term, positive: bool) -> Option<Vec<Term>>` (line 89)
- `fn cross(left: &[Term], right: &[Term]) -> Option<Vec<Term>>` (line 186)
- `fn power(base: &[Term], exponent: i128) -> Option<Vec<Term>>` (line 202)
- `fn quotient(piece: Term, bottom: &Term) -> Term` (line 213)
- `fn shallow_summands(term: &Term, positive: bool, out: &mut Vec<(bool, Term)>)` (line 230)
- `fn negate(term: &Term) -> Term` (line 250)
- `fn signed(term: &Term, positive: bool) -> Term` (line 264)
- `fn negated(pieces: Vec<Term>) -> Vec<Term>` (line 270)

### `symbolic/factor.rs`

- `pub fn factor(term: &Term) -> Term` (line 27)
- `fn factor_sum(term: &Term) -> Term` (line 41)
- `fn strip_sign(term: &Term) -> (bool, Term)` (line 70)
- `fn flatten_factors(term: &Term, out: &mut Vec<Term>)` (line 82)
- `fn strip_factor_sign(factor: &Term, negative: &mut bool, kept: &mut Vec<Term>)` (line 93)
- `fn flatten_sum(term: &Term, positive: bool, out: &mut Vec<(bool, Term)>)` (line 116)
- `fn sum_of(items: Vec<(bool, Term)>) -> Term` (line 138)
- `Monomial::degree(&self) -> i128` (line 169)
- `Monomial::is_sign(&self) -> bool` (line 175)
- `Monomial::mul(self, other: Self) -> Option<Self>` (line 179)
- `Monomial::pow(self, mut exp: u32) -> Option<Self>` (line 193)
- `Monomial::to_term(&self) -> Term` (line 211)
- `fn monomial(term: &Term) -> Option<Monomial>` (line 236)
- `fn common_factor(items: &[(bool, Term)]) -> Option<(Term, Vec<(bool, Term)>)>` (line 303)
- `fn factor_univariate(term: &Term) -> Option<Term>` (line 396)
- `pub fn free_variables(term: &Term) -> Vec<String>` (line 472)
- `fn walk(term: &Term, out: &mut BTreeSet<String>)` (line 473)
- `pub fn coefficients(term: &Term, variable: &str) -> Option<Vec<Rat>>` (line 495)
- `fn accumulated_subtract(accumulator: &mut Vec<Rat>, other: &[Rat]) -> Option<()>` (line 550)
- `fn integers(coeffs: &[Rat]) -> Option<(Vec<i128>, Rat)>` (line 558)
- `fn rational_poly(integers: &[i128]) -> Vec<Rat>` (line 574)
- `fn rational_root(coeffs: &[Rat]) -> Option<Rat>` (line 579)
- `fn evaluate(coeffs: &[Rat], value: Rat) -> Option<Rat>` (line 605)
- `fn deflate(coeffs: &[Rat], root: Rat) -> Option<Vec<Rat>>` (line 614)
- `fn divisors(n: u128) -> Vec<u128>` (line 632)
- `fn linear_factor(p: i128, q: i128, variable: &str) -> Term` (line 651)
- `pub fn poly_to_term(coeffs: &[Rat], variable: &str) -> Term` (line 674)
- `fn factor_square_trinomial(items: &[(bool, Term)]) -> Option<Term>` (line 717)
- `fn square_root_monomial(term: &Term) -> Option<Monomial>` (line 754)
- `fn same_monomial(left: &Monomial, right: &Monomial) -> bool` (line 759)
- `fn factor_binomial(items: &[(bool, Term)]) -> Option<Term>` (line 764)
- `fn difference_of_cubes(a: &Term, b: &Term) -> Term` (line 796)
- `fn sum_of_cubes(a: &Term, b: &Term) -> Term` (line 814)
- `fn has_variable(term: &Term) -> bool` (line 828)
- `fn perfect_square(term: &Term) -> Option<Term>` (line 836)
- `fn perfect_cube(term: &Term) -> Option<Term>` (line 865)
- `fn power(base: &Term, exponent: i128) -> Term` (line 894)
- `fn integer_sqrt(value: i128) -> Option<i128>` (line 904)
- `fn integer_cbrt(value: i128) -> Option<i128>` (line 919)
- `fn cube(value: u128) -> Option<u128>` (line 934)
- `pub fn poly_add(left: &[Rat], right: &[Rat]) -> Option<Vec<Rat>>` (line 945)
- `pub fn poly_scale(poly: &[Rat], scale: Rat) -> Option<Vec<Rat>>` (line 958)
- `pub fn poly_mul(left: &[Rat], right: &[Rat]) -> Option<Vec<Rat>>` (line 966)
- `pub fn poly_pow(base: &[Rat], mut exponent: u32) -> Option<Vec<Rat>>` (line 982)
- `pub fn poly_divmod(dividend: &[Rat], divisor: &[Rat]) -> Option<(Vec<Rat>, Vec<Rat>)>` (line 999)
- `pub fn trim(mut poly: Vec<Rat>) -> Vec<Rat>` (line 1029)
- `const fn gcd(mut a: u128, mut b: u128) -> u128` (line 1043)
- `fn lcm(a: u128, b: u128) -> Option<u128>` (line 1052)
- `fn product(factors: Vec<Term>) -> Term` (line 1059)

### `symbolic/fsolve.rs`

- `pub fn solve(children: &[Term]) -> Option<Term>` — command dispatcher
- `fn request(children: &[Term]) -> Option<Request>` — equations, unknowns, intervals, starting values, `avoid`, `maxsols`, `complex`, and user procedures
- `fn solve_single(request: &Request) -> Option<Term>` — polynomial scan, transcendental search, complex roots, interval and starting-value selection
- `fn solve_system(request: &Request) -> Option<Term>` — Newton iteration with a numerical Jacobian and a pivot/least-squares fallback for dependent equations
- `fn newton_with_tolerance(...)` — damped Newton step with backtracking
- `fn collect_avoid(...)` — scalar alternatives versus multi-variable avoid points
- `fn complex_polynomial_roots(...)` — Durand–Kerner iteration with Newton polishing
- `fn complex_root(...)` — complex Newton search inside a rectangular interval

### `symbolic/identity.rs`

- `pub fn simplify(term: &Term) -> Term` (line 17)
- `fn descend(term: &Term) -> Term` (line 29)
- `fn rewrite(term: &Term) -> Term` (line 37)
- `fn rewrite_sum(node: &Term) -> Term` (line 52)
- `fn rewrite_product(args: &[Term]) -> Term` (line 286)
- `fn double_angle(factors: &[Term]) -> Option<Term>` (line 324)
- `fn circular_double_angle(factors: &[Term]) -> Option<Term>` (line 328)
- `fn hyperbolic_double_angle(factors: &[Term]) -> Option<Term>` (line 357)
- `fn rewrite_quotient(args: &[Term]) -> Term` (line 390)
- `fn rewrite_power(args: &[Term]) -> Term` (line 419)
- `fn rewrite_call(name: &str, args: &[Term]) -> Term` (line 436)
- `fn is_int(term: &Term, expected: i128) -> bool` (line 464)
- `const fn is_zero(term: &Term) -> bool` (line 468)
- `fn trig_arg<'a>(term: &'a Term, name: &str) -> Option<&'a Term>` (line 473)
- `fn trig_square(term: &Term) -> Option<(&str, &Term)>` (line 484)
- `fn hyper_square(term: &Term) -> Option<(&str, &Term)>` (line 489)
- `fn tan_square(term: &Term) -> Option<(&str, &Term)>` (line 494)
- `fn named_square<'a>(term: &'a Term, names: &[&str]) -> Option<(&'a str, &'a Term)>` (line 499)
- `fn as_log_term(term: &Term) -> Option<(Base<'_>, &Term, Value)>` (line 524)
- `fn is_log2(term: &Term) -> bool` (line 558)
- `fn same_base(left: &Base<'_>, right: &Base<'_>) -> bool` (line 562)
- `fn build_log(base: &Base<'_>, argument: Term) -> Term` (line 570)
- `fn powered_argument(argument: &Term, coefficient: Value) -> Term` (line 577)
- `fn exp_arg(term: &Term) -> Option<&Term>` (line 585)
- `fn natural_log_arg(term: &Term) -> Option<&Term>` (line 595)
- `fn call(name: &str, argument: Term) -> Term` (line 605)
- `fn square(term: Term) -> Term` (line 609)
- `fn power(base: Term, exponent: Term) -> Term` (line 613)
- `fn double(term: Term) -> Term` (line 617)
- `fn negate(term: Term) -> Term` (line 621)
- `fn scale(coefficient: Value, term: Term) -> Term` (line 625)
- `fn subtract(left: Term, right: Term) -> Term` (line 635)
- `fn flatten_sum(term: &Term, positive: bool, out: &mut Vec<(bool, Term)>)` (line 639)
- `fn flatten_product(term: &Term, out: &mut Vec<Term>)` (line 660)
- `fn rebuild_sum(items: Vec<(bool, Term)>) -> Term` (line 671)
- `fn rebuild_product(factors: Vec<Term>) -> Term` (line 684)

### `symbolic/int.rs`

- `pub fn int(children: &[Term]) -> Option<Term>` (line 22)
- `fn integral(expression: &Term, variable: &str) -> Option<Term>` (line 32)
- `fn structured(expression: &Term, variable: &str) -> Option<Term>` (line 44)
- `fn polynomial(expression: &Term, variable: &str) -> Option<Term>` (line 90)
- `fn product(factors: &[Term], variable: &str) -> Option<Term>` (line 119)
- `fn simplify_coeff_mul_div(term: Term) -> Term` (line 177)
- `fn substitution(factors: &[Term], variable: &str) -> Option<Term>` (line 207)
- `fn primitive_for(base: &Term, exponent: Rat, rest: &Product, variable: &str) -> Option<Term>` (line 233)
- `fn primitive(base: &Term, exponent: Rat, ratio: Value) -> Option<Term>` (line 251)
- `fn quotient(numerator: &Term, denominator: &Term, variable: &str) -> Option<Term>` (line 269)
- `fn flatten_sum(term: &Term, positive: bool, out: &mut Vec<(bool, Term)>)` (line 288)
- `fn fraction(numerator: &Term, denominator: &Term, variable: &str) -> Option<Term>` (line 316)
- `fn split_denominator(denominator: &Term, variable: &str) -> Option<(Term, Term, i128)>` (line 331)
- `const fn integer_power(exponent: &Term) -> Option<i128>` (line 374)
- `fn linear_fraction( numerator: &Term, coefficients: &[Term], constant: &Term, inner: &Term, power: i128, variable: &str, ) -> Option<Term>` (line 387)
- `fn quadratic_fraction( numerator: &Term, coefficients: &[Term], constant: &Term, inner: &Term, power: i128, variable: &str, ) -> Option<Term>` (line 448)
- `fn exact_rational(term: &Term) -> Option<Rat>` (line 508)
- `fn power(base: &Term, exponent: &Term, variable: &str) -> Option<Term>` (line 519)
- `fn constant_exponent(base: &Term, exponent: &Term, variable: &str) -> Option<Term>` (line 536)
- `fn linear_scale(term: &Term, variable: &str) -> Option<Term>` (line 554)
- `fn power_table(base: &Term, exponent: &Term, variable: &str) -> Option<Term>` (line 568)
- `fn table(name: &str, args: &[Term], variable: &str) -> Option<Term>` (line 593)
- `fn scale_by(value: Term, scale: Term) -> Term` (line 657)

### `symbolic/linear_algebra.rs`

- `fn extract_matrix(term: &Term) -> Option<Matrix>` (line 17)
- `fn extract_vector(term: &Term) -> Option<Vec<Value>>` (line 43)
- `fn build_matrix(rows: &Matrix) -> Term` (line 60)
- `fn build_vector(elems: &[Value]) -> Term` (line 72)
- `pub fn linear_algebra_command(name: &str, children: &[Term]) -> Option<Term>` (line 83)
- `fn matrix_command(children: &[Term]) -> Option<Term>` (line 112)
- `fn vector_command(children: &[Term]) -> Option<Term>` (line 136)
- `fn identity_matrix_command(children: &[Term]) -> Option<Term>` (line 148)
- `fn zero_matrix_command(children: &[Term]) -> Option<Term>` (line 166)
- `fn transpose_command(children: &[Term]) -> Option<Term>` (line 184)
- `fn trace_command(children: &[Term]) -> Option<Term>` (line 202)
- `fn dot_product_command(children: &[Term]) -> Option<Term>` (line 216)
- `fn norm_command(children: &[Term]) -> Option<Term>` (line 230)
- `fn matrix_mul_command(children: &[Term]) -> Option<Term>` (line 251)
- `fn determinant_command(children: &[Term]) -> Option<Term>` (line 280)
- `fn inverse_command(children: &[Term]) -> Option<Term>` (line 324)
- `fn rank_command(children: &[Term]) -> Option<Term>` (line 384)
- `fn charpoly_command(children: &[Term]) -> Option<Term>` (line 429)
- `fn determinant_symbolic(mat: &[Vec<Term>]) -> Term` (line 466)
- `fn eigenvalues_command(children: &[Term]) -> Option<Term>` (line 518)
- `fn eigenvectors_command(children: &[Term]) -> Option<Term>` (line 526)
- `fn eigenvalue_list(matrix: &Matrix) -> Option<Vec<Value>>` (line 559)
- `fn is_triangular(matrix: &Matrix) -> bool` (line 591)
- `fn shift_matrix(matrix: &Matrix, lambda: Value) -> Option<Matrix>` (line 613)
- `fn rref(matrix: &Matrix) -> Option<(Matrix, Vec<usize>)>` (line 631)
- `fn nullspace_basis(matrix: &Matrix) -> Option<Vec<Vec<Value>>>` (line 679)
- `fn build_matrix_columns(columns: &[Vec<Value>]) -> Term` (line 702)
- `fn linear_solve_command(children: &[Term]) -> Option<Term>` (line 725)
- `fn nullspace_command(children: &[Term]) -> Option<Term>` (line 782)
- `fn gram_schmidt_command(children: &[Term]) -> Option<Term>` (line 790)

### `symbolic/normal.rs`

- `pub fn normal(term: &Term) -> Term` (line 23)
- `fn normal_sum(term: &Term) -> Term` (line 50)
- `fn normal_fraction(numerator: &Term, denominator: &Term) -> Term` (line 76)
- `fn flatten_fraction(numerator: &Term, denominator: &Term) -> (Term, Term)` (line 95)
- `fn as_fraction(term: &Term) -> (Term, Term)` (line 102)
- `fn flatten_sum(term: &Term, positive: bool, out: &mut Vec<(bool, Term)>)` (line 117)
- `fn flatten_product(term: &Term, out: &mut Vec<Term>)` (line 139)
- `fn split_fraction(term: &Term) -> (Term, Term)` (line 152)
- `fn cancel(numerator: &Term, denominator: &Term) -> (Term, Term)` (line 187)
- `fn canon(term: &Term) -> String` (line 209)
- `fn flatten_compare(term: &Term, positive: bool, out: &mut Vec<String>)` (line 218)
- `fn product_factors(term: &Term) -> Vec<Term>` (line 249)
- `fn expand_content(term: &Term) -> Term` (line 279)
- `fn wrap_expanded(term: Term) -> Term` (line 287)
- `fn add_signed(accumulator: Term, piece: Term, positive: bool) -> Term` (line 294)
- `fn product_of_others(denominators: &[Term], skip: usize) -> Term` (line 301)
- `fn product(mut factors: Vec<Term>) -> Term` (line 311)
- `const fn is_one(term: &Term) -> bool` (line 320)
- `const fn is_zero(term: &Term) -> bool` (line 324)

### `symbolic/packages.rs`

- `Matrix::new(rows: usize, cols: usize, data: Vec<f64>) -> Self` (line 23)
- `Matrix::determinant(&self) -> f64` (line 28)
- `Matrix::eigenvalues(&self) -> Vec<f64>` (line 43)
- `Matrix::solve_linear(&self, b: &[f64]) -> Vec<f64>` (line 59)
- `Vector::new(data: Vec<f64>) -> Self` (line 72)
- `Vector::dot(&self, other: &Self) -> f64` (line 77)
- `Vector::cross(&self, other: &Self) -> Self` (line 86)
- `Vector::norm(&self) -> f64` (line 99)
- `Gradient::new(components: Vec<f64>) -> Self` (line 114)
- `pub fn divergence(_field: &[Vec<f64>]) -> f64` (line 120)
- `pub fn curl(_field: &[Vec<f64>]) -> Vec<f64>` (line 125)
- `pub fn line_integral(_field: &[Vec<f64>], _path: &[(f64, f64)]) -> f64` (line 130)
- `pub fn surface_integral(_field: &[Vec<f64>], _surface: &[(f64, f64, f64)]) -> f64` (line 135)
- `pub fn eval_step(expr: &str, var: &str, val: f64) -> String` (line 144)
- `pub fn limit_eval(_expr: &str, _var: &str, point: f64) -> f64` (line 149)
- `ODE::new(eq: &str, var: &str) -> Self` (line 164)
- `ODE::solve(&self) -> String` (line 172)
- `PDE::new(eq: &str, vars: Vec<String>) -> Self` (line 184)
- `PDE::solve(&self) -> String` (line 192)
- `PhysicsObject::new(name: &str) -> Self` (line 208)
- `PhysicsObject::set_property(&mut self, key: &str, value: f64)` (line 215)
- `PhysicsObject::get_property(&self, key: &str) -> Option<f64>` (line 219)
- `LinearOpt::new(obj: &str, constraints: Vec<String>) -> Self` (line 235)
- `LinearOpt::solve(&self) -> f64` (line 243)
- `NonlinearOpt::new(obj: &str, vars: Vec<String>) -> Self` (line 255)
- `NonlinearOpt::solve(&self) -> Vec<f64>` (line 263)
- `Group::new(name: &str, order: usize) -> Self` (line 279)
- `Group::elements(&self) -> Vec<String>` (line 287)
- `Combinatorics::new(n: usize, k: usize) -> Self` (line 305)
- `Combinatorics::choose(&self) -> f64` (line 310)
- `Combinatorics::permute(&self) -> f64` (line 322)
- `NumberTheory::new(n: i64) -> Self` (line 341)
- `NumberTheory::is_prime(&self) -> bool` (line 346)
- `NumberTheory::factor(&self) -> Vec<i64>` (line 359)
- `Graph::new(vertices: Vec<String>, edges: Vec<(String, String)>) -> Self` (line 386)
- `Graph::vertex_count(&self) -> usize` (line 391)
- `Graph::edge_count(&self) -> usize` (line 396)
- `Polynomial::new(coeffs: Vec<f64>, variable: &str) -> Self` (line 412)
- `Polynomial::evaluate(&self, x: f64) -> f64` (line 420)
- `Polynomial::derivative(&self) -> Self` (line 431)
- `StringTools::new(text: &str) -> Self` (line 453)
- `StringTools::len(&self) -> usize` (line 460)
- `StringTools::substring(&self, start: usize, len: usize) -> String` (line 465)
- `ListTools::new(data: Vec<f64>) -> Self` (line 476)
- `ListTools::sum(&self) -> f64` (line 481)
- `ListTools::mean(&self) -> f64` (line 486)
- `ListTools::max(&self) -> f64` (line 494)
- `ListTools::min(&self) -> f64` (line 499)
- `AdvancedPlot::new(title: &str, data: Vec<(f64, f64)>) -> Self` (line 515)
- `Financial::new(rate: f64, periods: usize, principal: f64) -> Self` (line 535)
- `Financial::compound(&self) -> f64` (line 544)
- `Financial::present_value(&self, future_value: f64) -> f64` (line 549)
- `Unit::new(name: &str, value_in_si: f64) -> Self` (line 565)
- `Unit::to_si(&self, amount: f64) -> f64` (line 573)
- `Unit::from_si(&self, amount: f64) -> f64` (line 578)
- `Image::new(width: usize, height: usize) -> Self` (line 595)
- `Image::set_pixel(&mut self, x: usize, y: usize, r: u8, g: u8, b: u8)` (line 604)
- `Array::new(data: Vec<f64>, shape: Vec<usize>) -> Self` (line 627)
- `Array::reshape(&self, new_shape: Vec<usize>) -> Self` (line 632)
- `Array::sum(&self) -> f64` (line 637)
- `CurveFit::new(model: &str, data: Vec<(f64, f64)>) -> Self` (line 653)
- `CurveFit::fit_linear(&self) -> (f64, f64)` (line 661)
- `Slode::new(eq: &str, order: usize) -> Self` (line 684)
- `Slode::series_solution(&self) -> String` (line 692)
- `PartialOrder::new(elements: Vec<String>, relations: Vec<(String, String)>) -> Self` (line 711)
- `PartialOrder::holds(&self, a: &str, b: &str) -> bool` (line 719)
- `PolyhedralSet::new(inequalities: Vec<String>, variables: Vec<String>) -> Self` (line 735)
- `PolyhedralSet::approximate_volume(&self) -> f64` (line 743)
- `Matrix::inverse(&self) -> Option<Self>` (line 805)
- `Matrix::transpose(&self) -> Self` (line 835)
- `Matrix::rank(&self) -> usize` (line 846)
- `Matrix::characteristic_polynomial(&self, x: &str) -> String` (line 858)
- `Matrix::null_space(&self) -> Vec<Vec<f64>>` (line 867)
- `Matrix::trace(&self) -> f64` (line 876)
- `Matrix::multiply(&self, other: &Self) -> Option<Self>` (line 884)
- `pub fn identity_matrix(n: usize) -> Matrix` (line 901)
- `pub fn zero_matrix(m: usize, n: usize) -> Matrix` (line 910)
- `pub fn gram_schmidt(vectors: Vec<Vector>) -> Vec<Vector>` (line 915)

### `symbolic/pipeline.rs`

- `pub fn evaluate<F>(src: &str, resolve: F) -> Result<Term, EvalError> where F: Fn(&str) -> Term,` (line 27)
- `pub fn precedence_table() -> PrecedenceTable` (line 62)
- `pub fn lower<F>(builder: &DagBuilder, root: DagNodeId, resolve: &F) -> Term where F: Fn(&str) -> Term,` (line 86)
- `pub fn term_of<F>(node: &DagNode, children: Vec<Term>, builder: &DagBuilder, resolve: &F) -> Term where F: Fn(&str) -> Term,` (line 120)
- `fn keep_expanded(term: Term, expanded: bool) -> Term` (line 173)
- `fn add_exact_or_symbolic(a: Value, b: Value, subtract: bool) -> Option<Value>` (line 208)
- `pub fn collapse(term: &Term) -> Result<Option<Value>, String>` (line 223)
- `pub fn collapse_all(terms: &[Term]) -> Result<Option<Vec<Value>>, String>` (line 330)
- `fn exact_trig(name: &str, children: &[Term]) -> Option<Value>` (line 349)
- `fn divide_or_undefined(a: Value, b: Value) -> Value` (line 376)
- `pub(crate) fn exact_sin_cos(multiple: Rat) -> Option<(Value, Value)>` (line 385)
- `fn reference_sincos(a: Rat) -> Option<(Value, Value)>` (line 410)
- `pub(crate) fn pi_multiple(term: &Term) -> Option<Rat>` (line 427)

### `symbolic/plot.rs`

- `Plot2D::new(expr: &str, x_range: (f64, f64)) -> Self` (line 24)
- `Plot2D::sample_points(&self) -> Vec<(f64, f64)>` (line 35)
- `Plot3D::new(expr: &str, x_range: (f64, f64), y_range: (f64, f64)) -> Self` (line 65)
- `Plot3D::sample_mesh(&self) -> Vec<(f64, f64, f64)>` (line 75)
- `ImplicitPlot::new(eq: &str, x_range: (f64, f64), y_range: (f64, f64)) -> Self` (line 109)
- `ImplicitPlot::sample_points(&self) -> Vec<(f64, f64)>` (line 120)
- `ListPlot::new(data: Vec<f64>) -> Self` (line 149)
- `ListPlot::points(&self) -> Vec<(f64, f64)>` (line 154)
- `PointPlot::new(data: Vec<(f64, f64)>) -> Self` (line 173)
- `SpaceCurve::new(points: Vec<(f64, f64, f64)>) -> Self` (line 188)
- `Animate::new(expr: &str, param_range: (f64, f64), param_name: &str) -> Self` (line 206)
- `pub fn plot(expr: &str, x_range: (f64, f64)) -> Plot2D` (line 225)
- `pub fn plot3d(expr: &str, x_range: (f64, f64), y_range: (f64, f64)) -> Plot3D` (line 232)
- `pub fn implicitplot(eq: &str, x_range: (f64, f64), y_range: (f64, f64)) -> ImplicitPlot` (line 239)
- `pub fn listplot(data: Vec<f64>) -> ListPlot` (line 246)
- `pub fn pointplot(data: Vec<(f64, f64)>) -> PointPlot` (line 253)
- `pub fn spacecurve(points: Vec<(f64, f64, f64)>) -> SpaceCurve` (line 260)
- `pub fn animate(expr: &str, param_range: (f64, f64), param_name: &str) -> Animate` (line 267)
- `fn evaluate_expr_simple(expr: &str, x: f64) -> f64` (line 272)
- `fn evaluate_expr_3d_simple(expr: &str, x: f64, y: f64) -> f64` (line 288)
- `fn evaluate_implicit_simple(_eq: &str, x: f64, y: f64) -> f64` (line 296)

### `symbolic/render.rs`

- `pub fn precedence_of(term: &Term) -> u8` (line 34)
- `pub fn render(term: &Term, digits: usize) -> String` (line 61)
- `pub fn render_at(term: &Term, min_prec: u8, digits: usize) -> String` (line 67)
- `pub fn factor_text(term: &Term, digits: usize) -> String` (line 79)
- `pub fn raw_render(term: &Term, digits: usize) -> String` (line 92)
- `pub fn raw_at(term: &Term, min_prec: u8, digits: usize) -> String` (line 212)
- `pub fn format_value(value: &Value, digits: usize) -> String` (line 229)
- `fn rat_text(r: Rat) -> String` (line 245)
- `fn algebraic_text(a: Algebraic) -> String` (line 255)
- `fn imaginary_unit_text(im: Algebraic) -> String` (line 296)
- `fn complex_text(re: Algebraic, im: Algebraic) -> String` (line 327)
- `fn signed_imaginary(im: Algebraic) -> String` (line 338)
- `fn float_complex_text(re: f64, im: f64, digits: usize) -> Option<String>` (line 348)
- `fn format_float(v: f64, digits: usize) -> String` (line 373)

### `symbolic/sequence.rs`

- `pub fn nops(data: &[f64]) -> usize` (line 9)
- `pub fn op(data: &[f64], index: Option<usize>) -> Vec<f64>` (line 15)
- `pub fn seq<F>(f: F, start: f64, end: f64) -> Vec<f64> where F: Fn(f64) -> f64,` (line 31)
- `pub fn map<F>(f: F, data: &[f64]) -> Vec<f64> where F: Fn(f64) -> f64,` (line 46)
- `pub fn select<F>(cond: F, data: &[f64]) -> Vec<f64> where F: Fn(f64) -> bool,` (line 55)
- `pub fn remove<F>(cond: F, data: &[f64]) -> Vec<f64> where F: Fn(f64) -> bool,` (line 64)
- `pub fn add<F>(f: F, start: f64, end: f64) -> f64 where F: Fn(f64) -> f64,` (line 73)
- `pub fn zip<F>(f: F, data1: &[f64], data2: &[f64]) -> Vec<f64> where F: Fn(f64, f64) -> f64,` (line 88)
- `pub fn sort(data: &[f64]) -> Vec<f64>` (line 98)
- `pub fn member(x: f64, data: &[f64]) -> bool` (line 106)
- `pub fn subs(expr: &str, var: &str, val: f64) -> String` (line 112)

### `symbolic/simplify.rs`

- `Product::one() -> Self` (line 45)
- `Product::coefficient(&self) -> Value` (line 53)
- `Product::of(term: &Term) -> Self` (line 58)
- `Product::atomic(term: &Term) -> Self` (line 116)
- `Product::absorb(&mut self, term: &Term)` (line 124)
- `Product::push_factor(&mut self, term: &Term)` (line 144)
- `Product::finish(&mut self)` (line 165)
- `Product::without(&self, position: usize) -> Self` (line 189)
- `Product::display(&self, digits: usize) -> String` (line 202)
- `fn has_decimal(term: &Term) -> bool` (line 234)
- `pub fn collect_sum(term: &Term, positive: bool, expand_sums: bool, out: &mut Vec<Product>)` (line 248)
- `pub fn signed_product(term: &Term, positive: bool) -> Product` (line 275)
- `pub fn distribute(product: &Product) -> Vec<Product>` (line 284)
- `pub fn common_factors(products: &[Product]) -> Vec<String>` (line 311)
- `pub fn split_common(products: &[Product], shared: &[String]) -> (Vec<Term>, Vec<Product>)` (line 327)
- `pub fn sum_term(products: &[Product]) -> Term` (line 353)
- `pub fn product_term(product: &Product) -> Term` (line 363)
- `pub fn is_negative(value: &Value) -> bool` (line 376)
- `fn add_coeff(a: Value, b: Value) -> Option<Value>` (line 392)
- `fn group_summands(summands: Vec<Term>) -> Vec<Product>` (line 405)
- `pub fn merge_summands(summands: Vec<Term>) -> Vec<Term>` (line 429)
- `pub fn collect_summands(summands: Vec<Term>) -> Term` (line 435)
- `pub fn simplify_sum(products: Vec<Product>, digits: usize) -> String` (line 444)
- `fn group_sum(products: Vec<Product>, digits: usize, maple: bool) -> String` (line 503)
- `fn maple_order(a: &Product, b: &Product) -> Ordering` (line 580)
- `fn factor_rank(term: &Term) -> (u8, String)` (line 593)
- `fn exponent_vector(product: &Product) -> (i128, Vec<(String, i128)>)` (line 603)
- `fn compare_exponents(a: &[(String, i128)], b: &[(String, i128)]) -> Ordering` (line 623)
- `pub fn simplify_expanded(term: &Term, digits: usize) -> String` (line 647)
- `pub fn product_key(product: &Product) -> String` (line 654)
- `pub fn simplify(term: &Term, digits: usize) -> String` (line 667)
- `pub fn base_key(term: &Term) -> String` (line 702)
- `fn reduce_power(term: &Term) -> Term` (line 710)
- `pub fn power_parts(term: &Term) -> (Term, i128)` (line 731)
- `pub fn term_key(term: &Term) -> String` (line 743)
- `pub const fn symbol_of(op: OpKind) -> char` (line 770)
- `pub const fn rank_of(term: &Term) -> u8` (line 783)

### `symbolic/source.rs`

- `pub fn normalize(src: &str) -> String` (line 16)
- `pub fn tokenize(src: &str) -> Vec<Token>` (line 75)
- `pub fn to_source(src: &str) -> String` (line 178)
- `pub fn is_inexact_literal(text: &str) -> bool` (line 265)
- `pub const fn is_word_operator(text: &str) -> bool` (line 271)
- `pub fn mark_factorials(tokens: &[Token]) -> (Vec<bool>, Vec<bool>, Vec<bool>)` (line 280)
- `pub const fn needs_star(previous: Option<Kind>, current: Kind) -> bool` (line 334)

### `symbolic/special_fn.rs`

- `pub fn ln_gamma(x: f64) -> f64` (line 23)
- `pub fn pochhammer(x: f64, n: u64) -> f64` (line 29)
- `pub fn erfi(x: f64) -> f64` (line 46)
- `pub fn legendre_p(n: u64, x: f64) -> f64` (line 90)
- `pub fn legendre_q(n: u64, x: f64) -> f64` (line 114)
- `pub fn hermite_h(n: u64, x: f64) -> f64` (line 131)
- `pub fn laguerre_l(n: u64, x: f64) -> f64` (line 150)
- `pub fn chebyshev_t(n: u64, x: f64) -> f64` (line 169)
- `pub fn chebyshev_u(n: u64, x: f64) -> f64` (line 188)
- `pub fn jacobi_p(n: u64, a: f64, b: f64, x: f64) -> f64` (line 207)
- `pub fn gegenbauer_c(n: u64, lambda: f64, x: f64) -> f64` (line 232)
- `fn adaptive_simpson<F>(f: &F, a: f64, b: f64) -> f64 where F: Fn(f64) -> f64,` (line 263)
- `fn simpson_step<F>( f: &F, a: f64, b: f64, fa: f64, fm: f64, fb: f64, whole: f64, eps: f64, depth: u32, ) -> f64 where F: Fn(f64) -> f64,` (line 276)
- `pub fn elliptic_k(k: f64) -> f64` (line 308)
- `pub fn elliptic_e(k: f64) -> f64` (line 333)
- `pub fn elliptic_f(phi: f64, k: f64) -> f64` (line 365)
- `pub fn elliptic_e_incomplete(phi: f64, k: f64) -> f64` (line 391)
- `pub fn elliptic_pi(n: f64, k: f64) -> f64` (line 409)
- `pub fn hypergeom(a: &[f64], b: &[f64], z: f64) -> f64` (line 437)
- `pub fn lerch_phi(z: f64, s: f64, a: f64) -> f64` (line 470)
- `pub fn appell_f1(a: f64, b1: f64, b2: f64, c: f64, x: f64, y: f64) -> f64` (line 500)
- `pub fn dirac(x: f64) -> f64` (line 555)
- `pub fn heaviside(x: f64) -> f64` (line 565)
- `pub fn jacobi_am(u: f64, k: f64) -> f64` (line 583)
- `fn amplitude_on_interval(r: f64, k: f64) -> f64` (line 611)
- `pub fn jacobi_sn(u: f64, k: f64) -> f64` (line 632)
- `pub fn jacobi_cn(u: f64, k: f64) -> f64` (line 638)
- `pub fn jacobi_theta1(z: f64, q: f64) -> f64` (line 644)
- `pub fn jacobi_theta2(z: f64, q: f64) -> f64` (line 665)
- `pub fn jacobi_theta3(z: f64, q: f64) -> f64` (line 684)
- `pub fn jacobi_theta4(z: f64, q: f64) -> f64` (line 702)
- `pub fn lambert_w(x: f64) -> f64` (line 724)
- `pub fn fresnel_c(x: f64) -> f64` (line 759)
- `pub fn fresnel_s(x: f64) -> f64` (line 787)

### `symbolic/statistics.rs`

- `pub fn mean(data: &[Value]) -> Result<Value, String>` (line 17)
- `pub fn median(data: &[Value]) -> Result<Value, String>` (line 37)
- `pub fn standard_deviation(data: &[Value]) -> Result<Value, String>` (line 61)
- `pub fn variance(data: &[Value]) -> Result<Value, String>` (line 84)
- `pub fn quantile(data: &[Value], q: f64) -> Result<Value, String>` (line 107)
- `pub fn mode(data: &[Value]) -> Result<Value, String>` (line 142)
- `Normal::new(mu: f64, sigma: f64) -> Result<Self, String>` (line 196)
- `Normal::pdf(&self, x: f64) -> f64` (line 205) — impl `DistributionTrait`
- `Normal::cdf(&self, x: f64) -> f64` (line 211) — impl `DistributionTrait`
- `Normal::sample(&self, n: usize, rng: &mut StdRng) -> Vec<f64>` (line 216) — impl `DistributionTrait`
- `Normal::mean(&self) -> f64` (line 221) — impl `DistributionTrait`
- `Normal::variance(&self) -> f64` (line 225) — impl `DistributionTrait`
- `Binomial::new(n: u64, p: f64) -> Result<Self, String>` (line 243)
- `Binomial::pdf(&self, x: f64) -> f64` (line 252) — impl `DistributionTrait`
- `Binomial::cdf(&self, x: f64) -> f64` (line 266) — impl `DistributionTrait`
- `Binomial::sample(&self, n: usize, rng: &mut StdRng) -> Vec<f64>` (line 278) — impl `DistributionTrait`
- `Binomial::mean(&self) -> f64` (line 283) — impl `DistributionTrait`
- `Binomial::variance(&self) -> f64` (line 287) — impl `DistributionTrait`
- `Poisson::new(lambda: f64) -> Result<Self, String>` (line 304)
- `Poisson::pdf(&self, x: f64) -> f64` (line 313) — impl `DistributionTrait`
- `Poisson::cdf(&self, x: f64) -> f64` (line 323) — impl `DistributionTrait`
- `Poisson::sample(&self, n: usize, rng: &mut StdRng) -> Vec<f64>` (line 332) — impl `DistributionTrait`
- `Poisson::mean(&self) -> f64` (line 337) — impl `DistributionTrait`
- `Poisson::variance(&self) -> f64` (line 341) — impl `DistributionTrait`
- `Exponential::new(lambda: f64) -> Result<Self, String>` (line 358)
- `Exponential::pdf(&self, x: f64) -> f64` (line 367) — impl `DistributionTrait`
- `Exponential::cdf(&self, x: f64) -> f64` (line 375) — impl `DistributionTrait`
- `Exponential::sample(&self, n: usize, rng: &mut StdRng) -> Vec<f64>` (line 383) — impl `DistributionTrait`
- `Exponential::mean(&self) -> f64` (line 388) — impl `DistributionTrait`
- `Exponential::variance(&self) -> f64` (line 392) — impl `DistributionTrait`
- `UniformDist::new(a: f64, b: f64) -> Result<Self, String>` (line 410)
- `UniformDist::pdf(&self, x: f64) -> f64` (line 419) — impl `DistributionTrait`
- `UniformDist::cdf(&self, x: f64) -> f64` (line 427) — impl `DistributionTrait`
- `UniformDist::sample(&self, n: usize, rng: &mut StdRng) -> Vec<f64>` (line 437) — impl `DistributionTrait`
- `UniformDist::mean(&self) -> f64` (line 442) — impl `DistributionTrait`
- `UniformDist::variance(&self) -> f64` (line 446) — impl `DistributionTrait`
- `RandomVariable::new(dist: Box<dyn DistributionTrait>) -> Self` (line 462)
- `RandomVariable::normal(mu: f64, sigma: f64) -> Result<Self, String>` (line 467)
- `RandomVariable::binomial(n: u64, p: f64) -> Result<Self, String>` (line 472)
- `RandomVariable::poisson(lambda: f64) -> Result<Self, String>` (line 477)
- `RandomVariable::exponential(lambda: f64) -> Result<Self, String>` (line 482)
- `RandomVariable::uniform(a: f64, b: f64) -> Result<Self, String>` (line 487)
- `RandomVariable::pdf(&self, x: f64) -> f64` (line 492)
- `RandomVariable::cdf(&self, x: f64) -> f64` (line 497)
- `RandomVariable::sample(&self, n: usize, seed: Option<u64>) -> Vec<Value>` (line 502)
- `RandomVariable::mean(&self) -> f64` (line 514)
- `RandomVariable::variance(&self) -> f64` (line 519)
- `RandomVariable::standard_deviation(&self) -> f64` (line 524)
- `pub fn cdf(rv: &RandomVariable, x: f64) -> f64` (line 532)
- `pub fn pdf(rv: &RandomVariable, x: f64) -> f64` (line 539)
- `pub fn sample(rv: &RandomVariable, n: usize, seed: Option<u64>) -> Vec<Value>` (line 546)
- `pub fn histogram(data: &[Value], bins: usize) -> Result<(Vec<f64>, Vec<usize>), String>` (line 554)
- `pub fn random_variable(dist_name: &str, params: &[f64]) -> Result<RandomVariable, String>` (line 606)

### `symbolic/value.rs`

- `Value::literal(v: f64) -> Self` (line 69)
- `Value::from_f64(v: f64) -> Self` (line 78)
- `Value::from_int(v: i128) -> Self` (line 83)
- `Value::algebraic(value: Algebraic) -> Self` (line 90)
- `Value::complex(re: Algebraic, im: Algebraic) -> Self` (line 99)
- `Value::is_complex(self) -> bool` (line 108)
- `Value::is_zero(self) -> bool` (line 118)
- `Value::exact_parts(self) -> Option<(Algebraic, Algebraic)>` (line 130)
- `Value::float_parts(self) -> (f64, f64)` (line 141)
- `Value::re(self) -> Self` (line 156)
- `Value::im(self) -> Self` (line 169)
- `Value::arg(self) -> Self` (line 184)
- `Value::conjugate(self) -> Self` (line 201)
- `Value::abs(self) -> Self` (line 211)
- `Value::to_f64(self) -> f64` (line 235)
- `Value::is_exact(self) -> bool` (line 250)
- `Value::has_surd(self) -> bool` (line 258)
- `Value::add_exact(self, other: Self) -> Option<Self>` (line 267)
- `Value::sub_exact(self, other: Self) -> Option<Self>` (line 273)
- `Value::add(self, other: Self) -> Self` (line 279)
- `Value::sub(self, other: Self) -> Self` (line 291)
- `Value::mul(self, other: Self) -> Self` (line 303)
- `Value::div(self, other: Self) -> Self` (line 316)
- `Value::neg(self) -> Self` (line 328)
- `Value::floor_mod(self, other: Self) -> Self` (line 344)
- `Value::sqrt(self) -> Self` (line 358)
- `Value::factorial(self) -> Self` (line 399)
- `Value::combine(a: Self, b: Self, op: ComplexOp, approximate: fn(f64, f64) -> f64) -> Self` (line 431)
- `ComplexOp::combine(self, a: (Algebraic, Algebraic), b: (Algebraic, Algebraic)) -> Option<Value>` (line 471)
- `fn sqrt_parts(x: f64, y: f64) -> (f64, f64)` (line 494)
- `Algebraic::rational(value: Rat) -> Self` (line 523)
- `Algebraic::surd(coeff: Rat, radicand: u64) -> Self` (line 533)
- `Algebraic::zero() -> Self` (line 546)
- `Algebraic::one() -> Self` (line 552)
- `Algebraic::rational_part(self) -> Rat` (line 558)
- `Algebraic::surd_coefficient(self) -> Rat` (line 564)
- `Algebraic::radicand(self) -> u64` (line 570)
- `Algebraic::is_rational(self) -> bool` (line 576)
- `Algebraic::is_zero(self) -> bool` (line 582)
- `Algebraic::is_one(self) -> bool` (line 588)
- `Algebraic::to_rational(self) -> Option<Rat>` (line 594)
- `Algebraic::to_f64(self) -> f64` (line 600)
- `Algebraic::neg(self) -> Self` (line 609)
- `Algebraic::add(self, other: Self) -> Option<Self>` (line 618)
- `Algebraic::sub(self, other: Self) -> Option<Self>` (line 627)
- `Algebraic::mul(self, other: Self) -> Option<Self>` (line 641)
- `Algebraic::div(self, other: Self) -> Option<Self>` (line 664)
- `Algebraic::sqrt(self) -> Option<Self>` (line 681)
- `Algebraic::sqrt_rational(value: Rat) -> Option<Self>` (line 688)
- `Algebraic::shared_radicand(a: u64, b: u64) -> Option<u64>` (line 704)
- `Algebraic::parts_of(self, radicand: u64) -> (Rat, Rat)` (line 712)
- `Algebraic::compose(rational: Rat, coeff: Rat, radicand: u64) -> Self` (line 721)
- `const fn floor_div(a: i128, b: i128) -> i128` (line 739)
- `fn split_square(mut n: u128) -> (u128, u64)` (line 751)
- `pub fn power_checked(base: Value, exponent: Value) -> Result<Value, String>` (line 785)
- `pub fn power(base: Value, exponent: Value) -> Value` (line 794)
- `fn complex_power(base: Value, exponent: Value) -> Value` (line 868)
- `pub fn powf(x: f64, y: f64) -> f64` (line 915)
- `pub fn floor_mod(x: Value, y: Value) -> Value` (line 931)
- `fn float_floor_mod(x: f64, y: f64) -> f64` (line 937)
- `Rat::from_int(v: i128) -> Self` (line 952)
- `Rat::gcd(mut a: u128, mut b: u128) -> u128` (line 957)
- `Rat::new(num: i128, den: i128) -> Option<Self>` (line 968)
- `Rat::to_f64(self) -> f64` (line 986)
- `Rat::neg(self) -> Option<Self>` (line 991)
- `Rat::add(self, other: Self) -> Option<Self>` (line 999)
- `Rat::sub(self, other: Self) -> Option<Self>` (line 1011)
- `Rat::mul(self, other: Self) -> Option<Self>` (line 1016)
- `Rat::div(self, other: Self) -> Option<Self>` (line 1024)
- `Rat::floor_mod(self, other: Self) -> Option<Self>` (line 1035)
- `Rat::pow_int(self, n: i64) -> Option<Self>` (line 1046)
- `Rat::nth_root(self, n: u32) -> Option<Self>` (line 1076)
- `pub fn integer_nth_root(v: u128, n: u32) -> Option<u128>` (line 1110)
- `pub fn factorial_float(n: f64) -> f64` (line 1136)

## `tensor` (70)

### `tensor/shape.rs`

- `Shape::from_dims(dims: &[usize]) -> Self` (line 38)
- `Shape::rank(&self) -> usize` (line 46)
- `Shape::numel(&self) -> usize` (line 54)
- `Shape::dims(&self) -> &[usize]` (line 60)
- `Shape::row_major_strides(&self) -> Strides` (line 73)
- `Shape::broadcast_compatible(&self, other: &Self) -> bool` (line 108)
- `Shape::broadcast_output(&self, other: &Self) -> Option<Self>` (line 136)
- `Shape::scalar() -> Self` (line 165)
- `Shape::vector(n: usize) -> Self` (line 173)
- `Shape::matrix(rows: usize, cols: usize) -> Self` (line 179)
- `Shape::fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result` (line 185) — impl `core::fmt::Display`
- `Strides::as_slice(&self) -> &[usize]` (line 210)
- `Strides::get(&self, dim: usize) -> Option<usize>` (line 216)
- `Strides::checked_flat_index(&self, idx: &[usize]) -> Option<usize>` (line 224)
- `Strides::flat_index(&self, idx: &[usize]) -> usize` (line 243)
- `Strides::max_flat_index(&self, shape: &Shape) -> usize` (line 256)

### `tensor/view.rs`

- `TensorView<'a>::new(data: &'a [f64], shape: Shape, storage_offset: usize) -> Self` (line 40)
- `TensorView<'a>::new_default(data: &'a [f64], shape: Shape) -> Self` (line 65)
- `TensorView<'a>::with_strides( data: &'a [f64], shape: Shape, strides: Strides, storage_offset: usize, ) -> Self` (line 75)
- `TensorView<'a>::with_strides_default(data: &'a [f64], shape: Shape, strides: Strides) -> Self` (line 111)
- `TensorView<'a>::shape(&self) -> &Shape` (line 117)
- `TensorView<'a>::strides(&self) -> &Strides` (line 123)
- `TensorView<'a>::get(&self, idx: &[usize]) -> Option<f64>` (line 131)
- `TensorView<'a>::get_unchecked(&self, idx: &[usize]) -> f64` (line 150)
- `TensorView<'a>::rank(&self) -> usize` (line 158)
- `TensorView<'a>::numel(&self) -> usize` (line 164)
- `TensorView<'a>::is_contiguous(&self) -> bool` (line 170)
- `TensorView<'a>::as_raw_slice(&self) -> &[f64]` (line 180)
- `TensorView<'a>::as_slice(&self) -> &[f64]` (line 189)
- `TensorView<'a>::iter_elements(&self) -> ElementIter<'_>` (line 202)
- `TensorView<'a>::index(&self, index: [usize; N]) -> &Self::Output` (line 226) — impl `core::ops::Index<[usize; N]>`
- `TensorView<'a>::index(&self, index: &[usize]) -> &Self::Output` (line 240) — impl `core::ops::Index<&[usize]>`
- `TensorView<'a>::index(&self, index: (usize,)) -> &Self::Output` (line 253) — impl `core::ops::Index<(usize,)>`
- `TensorView<'a>::index(&self, index: (usize, usize)) -> &Self::Output` (line 261) — impl `core::ops::Index<(usize, usize)>`
- `TensorView<'a>::index(&self, index: (usize, usize, usize)) -> &Self::Output` (line 269) — impl `core::ops::Index<(usize, usize, usize)>`
- `TensorViewMut<'a>::new(data: &'a mut [f64], shape: Shape, storage_offset: usize) -> Self` (line 291)
- `TensorViewMut<'a>::new_default(data: &'a mut [f64], shape: Shape) -> Self` (line 316)
- `TensorViewMut<'a>::shape(&self) -> &Shape` (line 322)
- `TensorViewMut<'a>::strides(&self) -> &Strides` (line 328)
- `TensorViewMut<'a>::is_contiguous(&self) -> bool` (line 334)
- `TensorViewMut<'a>::get_mut(&mut self, idx: &[usize]) -> Option<&mut f64>` (line 344)
- `TensorViewMut<'a>::get_unchecked_mut(&mut self, idx: &[usize]) -> &mut f64` (line 364)
- `TensorViewMut<'a>::set(&mut self, idx: &[usize], val: f64) -> bool` (line 372)
- `TensorViewMut<'a>::as_raw_slice(&self) -> &[f64]` (line 382)
- `TensorViewMut<'a>::as_raw_slice_mut(&mut self) -> &mut [f64]` (line 388)
- `TensorViewMut<'a>::as_slice(&self) -> &[f64]` (line 397)
- `TensorViewMut<'a>::as_slice_mut(&mut self) -> &mut [f64]` (line 409)
- `TensorViewMut<'a>::as_view(&self) -> TensorView<'_>` (line 420)
- `TensorViewMut<'a>::index(&self, index: [usize; N]) -> &Self::Output` (line 434) — impl `core::ops::Index<[usize; N]>`
- `TensorViewMut<'a>::index_mut(&mut self, index: [usize; N]) -> &mut Self::Output` (line 446) — impl `core::ops::IndexMut<[usize; N]>`
- `TensorViewMut<'a>::index_mut(&mut self, index: &[usize]) -> &mut Self::Output` (line 458) — impl `core::ops::IndexMut<&[usize]>`
- `TensorViewMut<'a>::index(&self, index: &[usize]) -> &Self::Output` (line 472) — impl `core::ops::Index<&[usize]>`
- `TensorViewMut<'a>::index(&self, index: (usize,)) -> &Self::Output` (line 485) — impl `core::ops::Index<(usize,)>`
- `TensorViewMut<'a>::index(&self, index: (usize, usize)) -> &Self::Output` (line 493) — impl `core::ops::Index<(usize, usize)>`
- `TensorViewMut<'a>::index(&self, index: (usize, usize, usize)) -> &Self::Output` (line 501) — impl `core::ops::Index<(usize, usize, usize)>`
- `TensorViewMut<'a>::index_mut(&mut self, index: (usize,)) -> &mut Self::Output` (line 508) — impl `core::ops::IndexMut<(usize,)>`
- `TensorViewMut<'a>::index_mut(&mut self, index: (usize, usize)) -> &mut Self::Output` (line 515) — impl `core::ops::IndexMut<(usize, usize)>`
- `TensorViewMut<'a>::index_mut(&mut self, index: (usize, usize, usize)) -> &mut Self::Output` (line 522) — impl `core::ops::IndexMut<(usize, usize, usize)>`
- `pub fn broadcast_elementwise<F>( a: &TensorView<'_>, b: &TensorView<'_>, out: &mut TensorViewMut<'_>, op: F, ) -> Result<(), String> where F: Fn(f64, f64) -> f64 + Copy,` (line 541)
- `unsafe fn process_row_contiguous<F>( a_ptr: *const f64, b_ptr: *const f64, out_ptr: *mut f64, mut current_a: usize, mut current_b: usize, mut current_out: usize, row_len: usize, op: F, ) where F: Fn(f64, f64) -> f64,` (line 669)
- `unsafe fn process_row_broadcast_a<OpF>( a_ptr: *const f64, b_ptr: *const f64, out_ptr: *mut f64, current_a_fixed: usize, mut current_b: usize, mut current_out: usize, b_step: usize, out_step: usize, row_len: usize, op: OpF, ) where OpF: Fn(f64, f64) -> f64,` (line 693)
- `unsafe fn process_row_broadcast_b<OpF>( a_ptr: *const f64, b_ptr: *const f64, out_ptr: *mut f64, mut current_a: usize, current_b_fixed: usize, mut current_out: usize, a_step: usize, out_step: usize, row_len: usize, op: OpF, ) where OpF: Fn(f64, f64) -> f64,` (line 718)
- `unsafe fn process_row_broadcast_ab<OpF>( a_ptr: *const f64, b_ptr: *const f64, out_ptr: *mut f64, current_a_fixed: usize, current_b_fixed: usize, mut current_out: usize, out_step: usize, row_len: usize, op: OpF, ) where OpF: Fn(f64, f64) -> f64,` (line 743)
- `unsafe fn process_row_general<F>( a_ptr: *const f64, b_ptr: *const f64, out_ptr: *mut f64, mut current_a: usize, mut current_b: usize, mut current_out: usize, a_step: usize, b_step: usize, out_step: usize, row_len: usize, op: F, ) where F: Fn(f64, f64) -> f64,` (line 766)
- `unsafe fn broadcast_elementwise_kernel<F>( output_iter: OutputFlatIndexIterator, a_ptr: *const f64, b_ptr: *const f64, out_ptr: *mut f64, a_step: usize, b_step: usize, out_step: usize, op: F, ) where F: Fn(f64, f64) -> f64 + Copy,` (line 792)
- `ElementIter<'a>::next(&mut self) -> Option<Self::Item>` (line 853) — impl `Iterator`
- `ElementIter<'a>::size_hint(&self) -> (usize, Option<usize>)` (line 861) — impl `Iterator`
- `StridedElementIter<'a>::next(&mut self) -> Option<Self::Item>` (line 891) — impl `Iterator`
- `StridedElementIter<'a>::size_hint(&self) -> (usize, Option<usize>)` (line 927) — impl `Iterator`
- `OutputFlatIndexIterator::next(&mut self) -> Option<Self::Item>` (line 995) — impl `Iterator`

## `util` (2)

### `util/worklist.rs`

- `pub fn post_order<Id, FC, FV, FVis>( root: Id, mut children_of: FC, mut is_visited: FV, mut visit: FVis, ) where Id: Copy, FC: FnMut(Id, &mut dyn FnMut(Id)), FV: FnMut(Id) -> bool, FVis: FnMut(Id),` (line 42)
- `pub fn pre_order<Id, FC, FV, FVis>( root: Id, mut children_of: FC, mut is_visited: FV, mut visit: FVis, ) where Id: Copy, FC: FnMut(Id, &mut dyn FnMut(Id)), FV: FnMut(Id) -> bool, FVis: FnMut(Id) -> bool,` (line 97)

## `zerocopy` (42)

### `zerocopy/mmap.rs`

- `MmapBuffer::open<P: AsRef<Path>>(path: P) -> Result<Self, StorageError>` (line 42)
- `MmapBuffer::len(&self) -> usize` (line 64)
- `MmapBuffer::is_empty(&self) -> bool` (line 70)
- `MmapBuffer::with_view<R>(&self, f: impl FnOnce(&[u8]) -> R) -> R` (line 76)
- `MmapBuffer::as_bytes(&self) -> &[u8]` (line 80)
- `MmapBuffer::read_to_aligned(path: &Path) -> Result<Self, StorageError>` (line 102)
- `MmapBuffer::from_bytes(src: &[u8]) -> Result<Self, StorageError>` (line 115)
- `MmapRegion::drop(&mut self)` (line 164) — impl `Drop`
- `pub fn map_private(path: &std::path::Path) -> Result<super::MmapBuffer, StorageError>` (line 175)
- `WinMapping::drop(&mut self)` (line 228) — impl `Drop`
- `pub fn map_view(path: &std::path::Path) -> Result<super::MmapBuffer, StorageError>` (line 240)

### `zerocopy/mod.rs`

- `pub const fn zerocopy_config() -> ZeroCopyConfig` (line 69)
- `pub const fn verify_pod_layout<T: Pod>()` (line 133)
- `AlignedBytes::from_slice(bytes: &[u8]) -> Self` (line 148)
- `AlignedBytes::as_bytes(&self) -> &[u8]` (line 168)
- `AlignedBytes::from_vec_if_aligned(v: Vec<u8>) -> Option<Self>` (line 187)
- `AlignedBytes::from_vec(v: &[u8]) -> Self` (line 208)
- `AlignedBytes::len(&self) -> usize` (line 214)
- `AlignedBytes::is_empty(&self) -> bool` (line 220)
- `AlignedBytesWriter::with_capacity(cap: usize) -> Self` (line 244)
- `AlignedBytesWriter::finish(self) -> AlignedBytes` (line 254)
- `AlignedBytesWriter::write(&mut self, bytes: &[u8]) -> Result<(), EncodeError>` (line 263) — impl `Writer`
- `pub fn encode_zerocopy_direct<E: Encode>(value: E) -> Result<AlignedBytes, EncodeError>` (line 295)
- `pub fn encode_zerocopy<E: Encode>(value: E) -> Result<AlignedBytes, EncodeError>` (line 307)
- `pub fn decode_zerocopy<'a, T>(bytes: &'a AlignedBytes) -> Result<T, DecodeError> where T: BorrowDecode<'a, ()>,` (line 317)
- `pub fn decode_zerocopy_raw<'a, T>(bytes: &'a [u8]) -> Result<T, DecodeError> where T: BorrowDecode<'a, ()>,` (line 338)
- `BorrowedSlice<'a, T>::new(slice: &'a [T]) -> Self` (line 365)
- `BorrowedSlice<'a, T>::as_slice(&self) -> &'a [T]` (line 371)
- `BorrowedSlice<'a, T>::len(&self) -> usize` (line 377)
- `BorrowedSlice<'a, T>::is_empty(&self) -> bool` (line 383)
- `BorrowedSlice<'a, T>::from(s: &'a [T]) -> Self` (line 389) — impl `From<&'a [T]>`
- `BorrowedSlice<'_, T>::encode<E: Encoder>(&self, encoder: &mut E) -> Result<(), EncodeError>` (line 395) — impl `Encode`
- `const fn decode_error_misaligned() -> DecodeError` (line 421)
- `BorrowedSlice<'de, T>::borrow_decode<D: BorrowDecoder<'de, Context = Context>>( decoder: &mut D, ) -> Result<Self, DecodeError>` (line 426) — impl `BorrowDecode<'de, Context>`
- `BorrowedArena<'a, T>::new(nodes: BorrowedSlice<'a, T>) -> Self` (line 471)
- `BorrowedArena<'a, T>::from_slice(slice: &'a [T]) -> Self` (line 480)
- `BorrowedArena<'a, T>::get(&self, i: usize) -> Option<&'a T>` (line 486)
- `BorrowedArena<'a, T>::as_slice(&self) -> &'a [T]` (line 492)
- `BorrowedArena<'a, T>::len(&self) -> usize` (line 498)
- `BorrowedArena<'a, T>::is_empty(&self) -> bool` (line 504)
- `BorrowedArena<'_, T>::encode<E: Encoder>(&self, encoder: &mut E) -> Result<(), EncodeError>` (line 510) — impl `Encode`
- `BorrowedArena<'de, T>::borrow_decode<D: BorrowDecoder<'de, Context = Context>>( decoder: &mut D, ) -> Result<Self, DecodeError>` (line 516) — impl `BorrowDecode<'de, Context>`

