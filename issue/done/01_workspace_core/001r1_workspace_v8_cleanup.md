# 001r1 修订工作区为 19 包 V8 架构并清除 `qjs-compat`

目标包: `工作区根`, `rejs`, `rejs_capi`, `rejs_macro`, `rejs_opt`, `rejs_snapshot`, `rejs_temporal`, `rejs_intl`
目标文件: `Cargo.toml`, `clippy.toml`, `rejs/Cargo.toml`, `rejs/Cargo.lock`, `crate/rejs_capi/Cargo.toml`, `crate/rejs_macro/{Cargo.toml,src/lib.rs}`, `crate/rejs_opt/{Cargo.toml,src/{lib.rs,error.rs}}`, `crate/rejs_snapshot/{Cargo.toml,src/{lib.rs,error.rs}}`
前置依赖: 无（`001` 审查拆卡，已归档于 [../../reviewed/01_workspace_core/001_workspace_scaffold.md](../../reviewed/01_workspace_core/001_workspace_scaffold.md)）

## 一、背景与动机

对已归档的 `001` 代码审查及顶层架构重构发现四项必须先于后续工期落地的根工作区修正：
1. 全面废弃 `qjs-compat` 与 `browser` 幽灵特性：`rejs_capi` 改为单一纯原生 `rejs.h` 现代 C ABI。
2. 对标 V8 与 [zoo.js.org](https://zoo.js.org/) 第一名架构并吸收 `../git/brimstone` 的优势，新增 `crate/rejs_macro`（零 `dyn` GC/对象/内建过程宏）、`crate/rejs_opt`（Tier-3 Maglev/Warp 级 SSA 优化 JIT，`feature = "opt-jit"`）与 `crate/rejs_snapshot`（编译期预序列化 Realm 启动堆快照，`feature = "snapshot"`），同时严格保证全部 JIT 层由可选 Cargo 特性开关控制，`--no-default-features` 可为 iOS 零 JIT 独立编译。
3. 根 `clippy.toml` 不支持 `Atomic*` 通配符（原 `std::sync::atomic::Atomic*` 被 Clippy 静默忽略），且遗漏 `alloc::sync::Weak`；同时 `rejs_temporal`/`rejs_intl` 与 `rejs_capi` 的 `clippy.toml` 豁免范围过大。
4. `rusty_alloc` 不得出现在库包 `rejs_gc`（避免与宿主/C ABI/Miri 冲突），仅限二进制入口使用。

## 二、核心设计与规范要求

1. **升级根 `Cargo.toml` 为 19 包工作区**（均 `edition = "2024"`、`resolver = "3"`、共享 `[workspace.lints]`）：
   - 在现有 16 包基础上新增：`crate/rejs_macro`、`crate/rejs_opt`、`crate/rejs_snapshot`。
   - `crate/rejs_macro` 配置 `[lib] proc-macro = true`；`crate/rejs_opt` 与 `crate/rejs_snapshot` 初始提供干净 `src/lib.rs` 与 `src/error.rs`（`thiserror`）。
   - `[workspace.lints.rust]` 追加 `unexpected_cfgs = { level = "warn", check-cfg = ['cfg(rejs_tail_call)'] }` 以便后续压测通过条件编译接入实验性尾调用。
2. **修复根 `clippy.toml` 与子包 `clippy.toml`**：
   - 在根 `clippy.toml` 的 `disallowed-types` 中逐一穷举全部 28 个原子类型（`std::sync::atomic::Atomic{Bool,I8,I16,I32,I64,I128,Isize,Ptr,U8,U16,U32,U64,U128,Usize}` 与 `core::sync::atomic::Atomic{Bool,I8,I16,I32,I64,I128,Isize,Ptr,U8,U16,U32,U64,U128,Usize}`）以及 `alloc::sync::Weak`、`std::sync::Arc`、`alloc::sync::Arc`、`std::sync::Weak`、`std::sync::Mutex`、`std::sync::RwLock` 与全部 6 条 `std` 哈希禁用项。
   - 删除多余的 `crate/rejs_temporal/clippy.toml` 与 `crate/rejs_intl/clippy.toml`（单线程绑定代码禁止同步原语/原子）。
   - 子包 `clippy.toml` 的语义是**整体取代而非合并**（已实测：Clippy 从各包清单目录向上查找，命中第一个 `clippy.toml` 就全部采用，不再读根文件）。因此 `crate/rejs_capi/clippy.toml` 必须显式重写全部 6 条 `std` 哈希禁用项，以及除 `AtomicBool`（跨线程中断所需）之外的全部同步与原子禁用项——`Arc`/`Weak`/`Mutex`/`RwLock` 与其余 27 个 `Atomic*` 一个都不能漏；`crate/rejs_wasm/clippy.toml` 与 `bench/rejs_bench/clippy.toml` 同理，只豁免各自确需的项并重写其余全部禁用项。
3. **重构 `rejs/Cargo.toml` 与 `crate/rejs_capi/Cargo.toml` 可选特性矩阵**（彻底删除 `qjs-compat`、`browser` 及 `QuickJS` 文案）：
   - `--no-default-features`：纯 ES2026 字节码解释器 + 4-Way PIC（**零 JIT 代码，专供 iOS 无 JIT 环境**）
   - `snapshot = ["dep:rejs_snapshot"]`（编译期启动快照，无 JIT，iOS 可直接启用）
   - `jit = ["dep:rejs_jit"]`（Tier-2 Sparkplug 基线 JIT + 可选正则原生 JIT）
   - `opt-jit = ["jit", "dep:rejs_opt"]`（Tier-3 Maglev/Warp 中层 SSA 优化 JIT）
   - `wasm = ["dep:rejs_wasm"]`、`wasm-winch = ["wasm", "rejs_wasm/wasm-winch"]`、`wasm-jspi = ["wasm", "rejs_wasm/wasm-jspi"]`（转发特性名与 `051` 子包特性严格同名，禁用 `rejs_wasm/winch` 这类异名转发）
   - `temporal = ["dep:rejs_temporal"]`、`temporal-fs-tzdb = ["temporal", "rejs_temporal/temporal-fs-tzdb"]`
   - `intl = ["dep:rejs_intl"]`、`intl-compiled-data = ["intl", "rejs_intl/intl-compiled-data"]`、`intl-external-data = ["intl", "rejs_intl/intl-external-data"]`（转发特性名与 `057` 子包特性严格同名）
   - `default = ["snapshot", "jit", "opt-jit", "wasm", "temporal"]`
   - `full = ["snapshot", "jit", "opt-jit", "wasm", "temporal", "intl"]`
   - `rejs` 与 `rejs_capi` 的特性名保持一致：`044` 按 `#[cfg(feature = "wasm")]`/`"temporal"`/`"intl"`/`"jit"`/`"opt-jit"`/`"snapshot"` 条件导出 C ABI，`059` 按同名特性装配 `install_wasm`/`install_temporal`/`install_intl`。
4. **移除 `rejs_capi` 文案与 `rusty_alloc` 边界**：更新 `crate/rejs_capi/Cargo.toml` 的 `description`/`keywords` 为纯原生现代 C ABI（`c-abi`, `ffi`, `blink`, `javascript`）；确保库包不声明 `#[global_allocator]`。
5. **清理工作区成员内残留的独立工程脚手架**：删除 `rejs/Cargo.lock`（成员目录内嵌套的陈旧 lockfile，已由根 `Cargo.lock` 取代）；`rejs/test.sh` 与 `rejs/AGENTS.md` 为用户模板文件，保留不动。

## 三、相对参考路径

- `./Cargo.toml`
- `./clippy.toml`
- `./rejs/Cargo.toml`
- `./crate/rejs_capi/Cargo.toml`
- `./skill/rust.md`
- `./issue/index.md`
- `../git/v8/gni/v8.gni`（`v8_enable_*` 编译期开关总表：对照 Cargo 可选特性矩阵的裁剪粒度）
- `../git/v8/BUILD.gn`（按开关条件编入源文件：对照 `--no-default-features` 零 JIT 裁剪）
- `../git/v8/src/flags/feature-flags.h`（运行时特性开关表：对照 `REJS_FEATURE_*` 命名与特性位）
- `../git/v8/include/v8-version.h`（`V8_MAJOR_VERSION`/`V8_MINOR_VERSION` 宏：对照 `REJS_ABI_VERSION`）
- `../git/v8/src/torque/torque-compiler.cc`（编译期代码生成器主流程：`rejs_macro` 的工程定位参照）

## 四、验收标准与执行命令

1. 运行 `cargo metadata --no-deps --format-version 1 | python3 -c "import sys,json; m=json.load(sys.stdin)['workspace_members']; print(len(m)); assert len(m)==19"` 输出 `19`。
2. `grep -rn "qjs-compat\|qjs_compat" Cargo.toml rejs/ crate/ bench/` 输出为空（0 匹配）。
3. 验证根 `clippy.toml` 已精确穷举 28 个 `Atomic*` 类型与 `alloc::sync::Weak`，仅 `rejs_capi`/`rejs_wasm`/`rejs_bench` 存在子包 `clippy.toml`，且这三个子包文件各自包含全部 6 条哈希禁用项。
4. `./sh/clippy.sh`、`./test.sh`、`cargo check -p rejs --no-default-features`、`cargo check -p rejs --all-features`、`cargo check -p rejs_capi --no-default-features`、`cargo check -p rejs_capi --all-features` 全部零警告通过。
5. `grep -n "^jit\|^opt-jit\|^wasm\|^temporal\|^intl\|^snapshot" rejs/Cargo.toml crate/rejs_capi/Cargo.toml` 中全部转发特性指向的 `rejs_*/<feature>` 与对应子包 `[features]` 同名；`git ls-files rejs/` 不再包含 `Cargo.lock`。

## Dev Execution Report
- Runner: claude CLI (default, effort=high)
- Branch: issue/001r1_workspace_v8_cleanup
- Elapsed: 275.0s
- Log: /tmp/reweb/log/dev-001r1_workspace_v8_cleanup-20261207-055045.log
- Gates (L1-diff): Gate 1 (fmt + oxlint), Gate 2 (clippy + no-allow + <=800 lines), Gate 3 (feature matrix), Gate 4 (nextest)
- Diff: Cargo.lock                       |  22 ++;  Cargo.toml                       |   4 +;  bench/rejs_bench/clippy.toml     |  39 ++-;  clippy.toml                      |   1 +;  crate/rejs_capi/Cargo.toml       |  19 +-;  crate/rejs_capi/clippy.toml      |  38 ++-;  crate/rejs_capi/src/lib.rs       |   4 +;  crate/rejs_intl/Cargo.toml       |   5 +;  crate/rejs_intl/clippy.toml      |  10 -;  crate/rejs_macro/Cargo.toml      |  14 ++;  crate/rejs_macro/src/lib.rs      |   4 +;  crate/rejs_opt/Cargo.toml        |  14 ++;  crate/rejs_opt/src/error.rs      |  10 +;  crate/rejs_opt/src/lib.rs        |   5 +;  crate/rejs_snapshot/Cargo.toml   |  14 ++;  crate/rejs_snapshot/src/error.rs |  10 +;  crate/rejs_snapshot/src/lib.rs   |   5 +;  crate/rejs_temporal/Cargo.toml   |   4 +;  crate/rejs_temporal/clippy.toml  |  10 -;  crate/rejs_wasm/Cargo.toml       |   5 +;  crate/rejs_wasm/clippy.toml      |  40 +++-;  rejs/Cargo.lock                  | 504 ---------------------------------------;  rejs/Cargo.toml                  |  15 +-;  rejs/src/lib.rs                  |   4 +;  24 files changed, 260 insertions(+), 540 deletions(-)
