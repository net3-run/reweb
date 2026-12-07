# 065r1 清理 rejs_macro 废话断言并补齐编译期拒绝用例

目标包: `rejs_macro`
目标文件: `crate/rejs_macro/tests/{gc_trace.rs,js_object.rs,js_builtin.rs,match_u32.rs,ui.rs}`, `crate/rejs_macro/tests/ui/`, `crate/rejs_macro/src/{gc_trace.rs,js_object.rs,js_builtin.rs}`
前置依赖: `065`

## 一、背景与动机

对已归档的 `065` 做代码审查：四个宏经 `cargo expand` 实测零 `dyn`、零 `#[allow]`、零 `unsafe`，实现与卡片相符。但 `crate/rejs_macro/tests/gc_trace.rs` 有 8 处“刚用结构体字面量赋值的字段再断言其值”的废话断言，违反 `skill/rust.md` §10；并且原卡验收点名的两项缺少直接证据——`#[derive(GcTrace)]` 拒绝 `Vec` 字段只有 `String` 用例，`#[js_builtin]` 生成表的 `const` 可用性只在运行时被索引。另有几条已实现的拒绝路径没有任何用例，回归时不会被发现。

## 二、核心设计与规范要求

1. **清除废话断言（`tests/gc_trace.rs`）**：
   - 删除针对刚赋值字段的断言，以及只为喂这些断言而存在的解构语句（形如 `let Pair { count, ignored, .. } = &pair;`、`if let Node::Branch { .. }`）。
   - 保留下来的每个测试必须对宏行为有真实断言：用记录型 `Tracer` 校验 `trace` 访问到的 `GcPtr` 序列与次数（每个 GC 字段恰被访问一次、顺序与声明一致、非 GC 字段不被访问）。删除后不再含任何断言的测试整条删除。
2. **补齐编译期拒绝用例（`tests/ui/`，trybuild）**：逐项新增 `.rs` 与 `.stderr`。
   - `#[derive(GcTrace)]`：含 `Vec<T>` 字段、含 `Rc<T>` 字段、含 `Arc<T>` 字段、用在 `union` 上。
   - `#[js_object]`：`#[repr(packed)]`、`#[js(slot)]` 不在末尾字段、同一结构体出现两个 `#[js(slot)]`。
   - `#[js_builtin]`：空模块、函数项以外的条目、签名不一致。
   - `.stderr` 用 `TRYBUILD=overwrite` 生成后逐条人工核对，错误信息必须指明违规项。
3. **补三条缺口校验（`src/`）**：
   - `#[js_object]` 对槽元素生成 `const _: () = assert!(::core::mem::size_of::<Elem>() > 0);`：零大小类型会让内联槽大小恒为 0，偏移判定静默失效。
   - `#[js_builtin]` 在编译期拒绝同一张表内重复的 JS `name`（当前只查描述符标识符重名），并配拒绝用例。
   - `match_u32!` 保持守卫与分支体原样：新增用例，守卫里出现 `'x'` 字符字面量时不得被改写。
4. **坐实 `const` 可用性（`tests/js_builtin.rs`）**：在 `const` 上下文读取生成的表（如 `const LEN: usize = BUILTIN_LI.len();` 与 `const FIRST_NAME: &str = BUILTIN_LI[0].name;`，名称以实际表为准），而不只是运行时索引。

## 三、相对参考路径

- `./crate/rejs_macro/tests/`
- `./crate/rejs_macro/src/`
- `./skill/rust.md`
- `../git/v8/src/torque/torque-compiler.cc`（编译期诊断的报错位置与信息组织）
- `../git/v8/src/torque/implementation-visitor.h`（声明校验失败时的错误报告方式）
- `../git/v8/src/objects/instance-type-checker.h`（类型判别器的静态生成）
- `../git/brimstone/src/brimstone_macros/src/`

## 四、验收标准与执行命令

1. `rg -n "assert_eq!" crate/rejs_macro/tests/gc_trace.rs` 的每一条命中都是对 `Tracer` 记录的断言，不再出现对刚赋值字段的断言。
2. `cargo nextest run -p rejs_macro` 全绿，`tests/ui/` 覆盖第 2 条列出的全部 10 个场景，新增 `.stderr` 已逐条核对。
3. `cargo +nightly clippy -p rejs_macro --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths` 零告警，`cargo tree -p rejs_macro` 运行期依赖仍只有 `proc-macro2`/`quote`/`syn`。
4. `./sh/clippy.sh` 与 `./test.sh` 全绿通过。

## Dev Execution Report
- Runner: claude CLI (default, effort=high)
- Branch: issue/065r1_macro_test_cleanup
- Elapsed: 1939.0s
- Log: /tmp/reweb/log/dev-065r1_macro_test_cleanup-20261207-064436.log
- Gates (L1-diff): Gate 1 (fmt + oxlint), Gate 2 (clippy + no-allow + <=800 lines), Gate 3 (feature matrix), Gate 4 (nextest)
- Diff: Cargo.lock                                         | 127 +++-;  crate/rejs_core/Cargo.toml                         |   2 +;  crate/rejs_core/README.mdt                         |   3 +;  crate/rejs_core/examples/atom.rs                   |  37 ++;  crate/rejs_core/i18n/zh/README.md                  |  67 +++;  crate/rejs_core/src/atom.rs                        | 665 +++++++++++++++++++++;  crate/rejs_core/src/lib.rs                         |  10 +-;  crate/rejs_core/src/predefined.rs                  | 474 +++++++++++++++;  crate/rejs_core/tests/atom.rs                      | 460 ++++++++++++++;  crate/rejs_gc/Cargo.toml                           |  12 +;  crate/rejs_gc/README.mdt                           |   3 +;  crate/rejs_gc/examples/basic.rs                    |  41 ++;  crate/rejs_gc/i18n/zh/README.md                    | 101 ++++;  crate/rejs_gc/src/cell.rs                          | 398 ++++++++++++;  crate/rejs_gc/src/error.rs                         |  24 +-;  crate/rejs_gc/src/header.rs                        | 337 +++++++++++;  crate/rejs_gc/src/lib.rs                           | 312 ++++++++++;  crate/rejs_gc/src/nursery.rs                       | 402 +++++++++++++;  crate/rejs_gc/src/root.rs                          | 384 ++++++++++++;  crate/rejs_gc/tests/header.rs                      | 106 ++++;  crate/rejs_gc/tests/heap.rs                        | 182 ++++++;  crate/rejs_gc/tests/root.rs                        | 194 ++++++;  crate/rejs_gc/tests/trace.rs                       | 209 +++++++;  crate/rejs_macro/i18n/zh/README.md                 |   6 +-;  crate/rejs_macro/src/js_builtin.rs                 |  42 +-;  crate/rejs_macro/src/js_object.rs                  |  32 +-;  crate/rejs_macro/src/lib.rs                        |   8 +-;  crate/rejs_macro/tests/gc_trace.rs                 |  76 +--;  crate/rejs_macro/tests/js_builtin.rs               |  13 +;  crate/rejs_macro/tests/js_object.rs                |  29 +;  crate/rejs_macro/tests/match_u32.rs                |  16 +;  crate/rejs_macro/tests/ui/gc_trace_rejects_arc.rs  |  21 +;  .../tests/ui/gc_trace_rejects_arc.stderr           |   5 +;  crate/rejs_macro/tests/ui/gc_trace_rejects_rc.rs   |  21 +;  .../rejs_macro/tests/ui/gc_trace_rejects_rc.stderr |   5 +;  .../rejs_macro/tests/ui/gc_trace_rejects_union.rs  |  20 +;  .../tests/ui/gc_trace_rejects_union.stderr         |   5 +;  crate/rejs_macro/tests/ui/gc_trace_rejects_vec.rs  |  21 +;  .../tests/ui/gc_trace_rejects_vec.stderr           |   5 +;  .../tests/ui/js_builtin_rejects_duplicate_name.rs  |  16 +;  .../ui/js_builtin_rejects_duplicate_name.stderr    |   5 +;  .../tests/ui/js_builtin_rejects_empty_module.rs    |   6 +;  .../ui/js_builtin_rejects_empty_module.stderr      |   5 +;  .../ui/js_builtin_rejects_non_function_item.rs     |   9 +;  .../ui/js_builtin_rejects_non_function_item.stderr |   6 +;  .../ui/js_builtin_rejects_signature_mismatch.rs    |  16 +;  .../js_builtin_rejects_signature_mismatch.stderr   |   8 +;  .../tests/ui/js_object_rejects_duplicate_slot.rs   |  14 +;  .../ui/js_object_rejects_duplicate_slot.stderr     |   6 +;  .../ui/js_object_rejects_generic_zero_size_slot.rs |  14 +;  ...js_object_rejects_generic_zero_size_slot.stderr |  11 +;  .../tests/ui/js_object_rejects_non_tail_slot.rs    |  13 +;  .../ui/js_object_rejects_non_tail_slot.stderr      |   6 +;  .../tests/ui/js_object_rejects_packed.rs           |  12 +;  .../tests/ui/js_object_rejects_packed.stderr       |   5 +;  .../tests/ui/js_object_rejects_zero_size_slot.rs   |  12 +;  .../ui/js_object_rejects_zero_size_slot.stderr     |   5 +;  crate/rejs_unicode/gen/README.md                   |  31 +-;  crate/rejs_unicode/gen/unicode_gen.py              | 222 ++++++-;  crate/rejs_unicode/src/lib.rs                      |  12 +;  crate/rejs_unicode/src/prop.rs                     |  78 ++-;  crate/rejs_unicode/src/prop_name.rs                |  57 ++;  62 files changed, 5336 insertions(+), 108 deletions(-)
