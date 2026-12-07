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
