# 001 初始化 16 包工作区、lint 门禁与单线程约束

目标包: `工作区根`
目标文件: `Cargo.toml`, `clippy.toml`, `crate/*/Cargo.toml`, `crate/*/src/{lib.rs,error.rs}`, `bench/rejs_bench/Cargo.toml`
前置依赖: 无

## 一、背景与动机

当前仓库仅包含空壳 `rejs/`。按 [../../index.md](../../index.md) 的分层设计，必须先在工作区落地低耦合高内聚的 16 个 crate 物理边界，并在编译期通过 `[workspace.lints]` 与 `clippy.toml` 强制执行 Rust 2024、零 `std` 哈希、单线程引擎零原子零锁以及严谨的 `unsafe` 不变式规范。

## 二、核心设计与规范要求

1. 在根 `Cargo.toml` 的 `[workspace] members` 登记全部 16 个成员，统一 `edition = "2024"`、`resolver = "3"` 与 `[workspace.package]`：
   - `crate/rejs_core`、`crate/rejs_unicode`
   - `crate/rejs_gc`、`crate/rejs_object`
   - `crate/rejs_parse`、`crate/rejs_bc`、`crate/rejs_regex`
   - `crate/rejs_vm`、`crate/rejs_builtin`
   - `crate/rejs_jit`、`crate/rejs_wasm`、`crate/rejs_temporal`、`crate/rejs_intl`、`crate/rejs_capi`
   - `rejs`、`bench/rejs_bench`
2. 所有子包通过 `cargo new --lib` 或 `cargo init` 创建后使用 `cargo add` 添加所需依赖（严禁手写版本依赖到 `Cargo.toml`），保留工作区根 `Cargo.toml` 的 `[profile.release]` 与 `[profile.bench]` 极致优化配置，并声明所有成员 `[lints] workspace = true`：
   ```toml
   [workspace.lints.rust]
   unsafe_op_in_unsafe_fn = "deny"
   unused_unsafe = "deny"

   [workspace.lints.clippy]
   disallowed_types = "deny"
   undocumented_unsafe_blocks = "deny"
   absolute_paths = "deny"
   ptr_as_ptr = "deny"
   ptr_cast_constness = "deny"
   ref_as_ptr = "deny"
   borrow_as_ptr = "deny"
   as_ptr_cast_mut = "deny"
   cast_ptr_alignment = "deny"
   transmute_ptr_to_ptr = "deny"
   useless_transmute = "deny"
   transmutes_expressible_as_ptr_casts = "deny"
   ```
3. 根 `clippy.toml` 在保留已有 6 条 `std::collections::{HashMap,HashSet}` / `RandomState` / `DefaultHasher` 禁用项的基础上，追加封禁跨线程同步与原子类型：`std::sync::Arc`、`alloc::sync::Arc`、`std::sync::Weak`、`std::sync::Mutex`、`std::sync::RwLock`、`std::sync::atomic::Atomic*` 与 `core::sync::atomic::Atomic*`（禁止任何单线程 JS 引擎热路径包使用原子或锁）。仅允许 `crate/rejs_capi`、`crate/rejs_wasm`、`crate/rejs_temporal`、`crate/rejs_intl`（封装第三方安全底层）与 `bench/rejs_bench` 同级放置豁免同步与原子项的专属 `clippy.toml`（且仍保留全部 6 条 `std` 哈希禁用项）。
4. 每个库包初始包含简洁的 `src/lib.rs` 与 `src/error.rs`（`thiserror`），严禁英文复数命名（包名、文件名、文件夹名使用单数或 `_li` 后缀）。
5. 为 `crate/rejs_capi` 配置 `[lib] crate-type = ["cdylib", "staticlib", "rlib"]`，为 `rejs` 与 `rejs_capi` 配置可选特性矩阵 `default = ["jit", "wasm", "temporal"]`、`intl`、`full = ["jit", "wasm", "temporal", "intl"]`、`browser = ["full", "qjs-compat"]`（`--no-default-features` 仅含轻量纯 ES2026 核心），及 `rejs` CLI 二进制骨架占位。

## 三、相对参考路径

- `./Cargo.toml`
- `./clippy.toml`
- `./.cargo/config.toml`
- `./rustfmt.toml`
- `./skill/rust.md`
- `./issue/index.md`

## 四、验收标准与执行命令

1. 运行 `cargo metadata --no-deps --format-version 1 | python3 -c "import sys,json; m=json.load(sys.stdin)['workspace_members']; print(len(m)); assert len(m)==16"` 输出 `16`。
2. 运行 `./sh/clippy.sh` 零错误零警告通过。
3. 运行 `./test.sh` 全绿通过。
4. 校验仅 `crate/rejs_capi/clippy.toml`、`crate/rejs_wasm/clippy.toml`、`crate/rejs_temporal/clippy.toml`、`crate/rejs_intl/clippy.toml` 与 `bench/rejs_bench/clippy.toml` 存在子包级 `clippy.toml` 豁免。

## Dev Execution Report
- Runner: claude CLI (default, effort=high)
- Branch: issue/001_workspace_scaffold
- Elapsed: 528.1s
- Log: /tmp/reweb/log/dev-001_workspace_scaffold-20261207-033516.log
- Gates (L1-diff): Gate 1 (fmt + oxlint), Gate 2 (clippy + no-allow + <=800 lines), Gate 3 (feature matrix), Gate 4 (nextest)
- Diff: Cargo.lock                       | 569 +++++++++++++++++++++++++++++++++++++++;  Cargo.toml                       |  38 ++-;  bench/rejs_bench/Cargo.toml      |  14 +;  bench/rejs_bench/clippy.toml     |  10 +;  bench/rejs_bench/src/error.rs    |  10 +;  bench/rejs_bench/src/lib.rs      |   3 +;  clippy.toml                      |  35 ++-;  crate/rejs_bc/Cargo.toml         |  14 +;  crate/rejs_bc/src/error.rs       |  10 +;  crate/rejs_bc/src/lib.rs         |   3 +;  crate/rejs_builtin/Cargo.toml    |  14 +;  crate/rejs_builtin/src/error.rs  |  10 +;  crate/rejs_builtin/src/lib.rs    |   3 +;  crate/rejs_capi/Cargo.toml       |  31 +++;  crate/rejs_capi/clippy.toml      |  10 +;  crate/rejs_capi/src/error.rs     |  10 +;  crate/rejs_capi/src/lib.rs       |  13 +;  crate/rejs_core/Cargo.toml       |  14 +;  crate/rejs_core/src/error.rs     |  10 +;  crate/rejs_core/src/lib.rs       |   3 +;  crate/rejs_gc/Cargo.toml         |  14 +;  crate/rejs_gc/src/error.rs       |  10 +;  crate/rejs_gc/src/lib.rs         |   3 +;  crate/rejs_intl/Cargo.toml       |  14 +;  crate/rejs_intl/clippy.toml      |  10 +;  crate/rejs_intl/src/error.rs     |  10 +;  crate/rejs_intl/src/lib.rs       |   3 +;  crate/rejs_jit/Cargo.toml        |  14 +;  crate/rejs_jit/src/error.rs      |  10 +;  crate/rejs_jit/src/lib.rs        |   3 +;  crate/rejs_object/Cargo.toml     |  14 +;  crate/rejs_object/src/error.rs   |  10 +;  crate/rejs_object/src/lib.rs     |   3 +;  crate/rejs_parse/Cargo.toml      |  14 +;  crate/rejs_parse/src/error.rs    |  10 +;  crate/rejs_parse/src/lib.rs      |   3 +;  crate/rejs_regex/Cargo.toml      |  14 +;  crate/rejs_regex/src/error.rs    |  10 +;  crate/rejs_regex/src/lib.rs      |   3 +;  crate/rejs_temporal/Cargo.toml   |  14 +;  crate/rejs_temporal/clippy.toml  |  10 +;  crate/rejs_temporal/src/error.rs |  10 +;  crate/rejs_temporal/src/lib.rs   |   3 +;  crate/rejs_unicode/Cargo.toml    |  11 +;  crate/rejs_unicode/src/error.rs  |  20 ++;  crate/rejs_unicode/src/lib.rs    |   3 +;  crate/rejs_vm/Cargo.toml         |  14 +;  crate/rejs_vm/src/error.rs       |  10 +;  crate/rejs_vm/src/lib.rs         |   3 +;  crate/rejs_wasm/Cargo.toml       |  14 +;  crate/rejs_wasm/clippy.toml      |  10 +;  crate/rejs_wasm/src/error.rs     |  10 +;  crate/rejs_wasm/src/lib.rs       |   3 +;  rejs/Cargo.toml                  |  24 +-;  rejs/src/bin/rejs.rs             |   6 +;  rejs/src/lib.rs                  |  13 +-;  rejs/tests/main.rs               |   2 +-;  57 files changed, 1166 insertions(+), 10 deletions(-)
