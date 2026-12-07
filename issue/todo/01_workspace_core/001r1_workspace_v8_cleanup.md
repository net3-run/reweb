# 001r1 修订工作区为 19 包 V8 架构并清除 `qjs-compat`

目标包: `工作区根`, `rejs`, `rejs_capi`, `rejs_macro`, `rejs_opt`, `rejs_snapshot`, `rejs_temporal`, `rejs_intl`
目标文件: `Cargo.toml`, `clippy.toml`, `rejs/Cargo.toml`, `crate/rejs_capi/Cargo.toml`, `crate/rejs_macro/{Cargo.toml,src/lib.rs}`, `crate/rejs_opt/{Cargo.toml,src/{lib.rs,error.rs}}`, `crate/rejs_snapshot/{Cargo.toml,src/{lib.rs,error.rs}}`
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
   - `crate/rejs_capi/clippy.toml` 仅保留跨线程中断所需的 `AtomicBool` 豁免（禁止全量 `Mutex`/`Arc`）；保留 `crate/rejs_wasm/clippy.toml` 与 `bench/rejs_bench/clippy.toml` 的针对性豁免（均须保留全部 6 条 `std` 哈希禁用项）。
3. **重构 `rejs/Cargo.toml` 与 `crate/rejs_capi/Cargo.toml` 可选特性矩阵**（彻底删除 `qjs-compat`、`browser` 及 `QuickJS` 文案）：
   - `--no-default-features`：纯 ES2026 字节码解释器 + 4-Way PIC（**零 JIT 代码，专供 iOS 无 JIT 环境**）
   - `snapshot = ["dep:rejs_snapshot"]`（编译期启动快照，无 JIT，iOS 可直接启用）
   - `jit = ["dep:rejs_jit"]`（Tier-2 Sparkplug 基线 JIT + 可选正则原生 JIT）
   - `opt-jit = ["jit", "dep:rejs_opt"]`（Tier-3 Maglev/Warp 中层 SSA 优化 JIT）
   - `wasm = ["dep:rejs_wasm"]`、`wasm-winch = ["wasm", "rejs_wasm/winch"]`
   - `temporal = ["dep:rejs_temporal"]`
   - `intl = ["dep:rejs_intl"]`、`intl-compiled-data = ["intl", "rejs_intl/compiled-data"]`、`intl-external-data = ["intl", "rejs_intl/external-data"]`
   - `default = ["snapshot", "jit", "opt-jit", "wasm", "temporal"]`
   - `full = ["snapshot", "jit", "opt-jit", "wasm", "temporal", "intl"]`
4. **移除 `rejs_capi` 文案与 `rusty_alloc` 边界**：更新 `crate/rejs_capi/Cargo.toml` 的 `description`/`keywords` 为纯原生现代 C ABI（`c-abi`, `ffi`, `blink`, `javascript`）；确保库包不声明 `#[global_allocator]`。

## 三、相对参考路径

- `./Cargo.toml`
- `./clippy.toml`
- `./rejs/Cargo.toml`
- `./crate/rejs_capi/Cargo.toml`
- `./skill/rust.md`
- `./issue/index.md`

## 四、验收标准与执行命令

1. 运行 `cargo metadata --no-deps --format-version 1 | python3 -c "import sys,json; m=json.load(sys.stdin)['workspace_members']; print(len(m)); assert len(m)==19"` 输出 `19`。
2. `grep -rn "qjs-compat\|qjs_compat" Cargo.toml rejs/ crate/ bench/` 输出为空（0 匹配）。
3. 验证根 `clippy.toml` 已精确穷举 28 个 `Atomic*` 类型与 `alloc::sync::Weak`，且仅 `rejs_capi`/`rejs_wasm`/`rejs_bench` 存在子包 `clippy.toml`。
4. `./sh/clippy.sh`、`./test.sh`、`cargo check -p rejs --no-default-features`、`cargo check -p rejs --all-features`、`cargo check -p rejs_capi --no-default-features`、`cargo check -p rejs_capi --all-features` 全部零警告通过。
