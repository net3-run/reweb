# 039 实现 rejs Rust 极简安全门面、rejs CLI 与 rejsc 预编译器

目标包: `rejs`
目标文件: `rejs/src/{lib.rs,engine.rs,ctx.rs,val.rs,module.rs,error.rs}`, `rejs/src/bin/{rejs.rs,rejsc.rs}`
前置依赖: `028`, `030`, `031`, `032`, `033`, `034`, `038`, `066`, `068`

## 一、背景与动机

`rejs` crate 是面向 Rust 应用、独立 CLI 以及 [zoo.js.org](https://zoo.js.org/) 自动化评测的主门面。本单汇合全部 `030`..`034` 扩展内建、`066` 懒解析与 `068` `< 50 µs` Realm 启动快照，手工编写零冗余参数的 `std::env::args()` CLI，提供精确的双轨开关（`--no-jit` / `--no-opt-jit` 运行时开关 + `--no-default-features` 编译期 iOS 零 JIT 裁剪），并在二进制入口独占配置 `rusty_alloc`（带 `#[cfg(not(miri))]`）。

## 二、核心设计与规范要求

1. **极简无冗余 Rust 门面 API（禁用通配重导出）**：
   - `Engine`：`EngineOpt { mem_limit, stack_limit, gc_threshold, enable_jit, enable_opt_jit, use_snapshot }`、`new_context()`、`run_gc()`、`drain_job_queue()`（禁复数 `run_pending_jobs`）。
   - `Context`：统一按顺序安装核心 `rejs_builtin`（`028` + `030`..`034`）并按开启特性装载 **`snapshot`**（`068` `< 50 µs` 克隆启动）；预留清晰 `#[cfg(feature = "...")]` 模块扩展钩子槽位供后续工期 `050`/`059`/`076` 无冲突挂载 `jit`/`opt-jit`/`wasm`/`temporal`/`intl`。
   - **二进制专用全局分配器**：仅在 `rejs/src/bin/{rejs.rs,rejsc.rs}`（带 `#[cfg(not(miri))]`）声明 `rusty_alloc` `#[global_allocator]`，确保库包 `rejs` / `rejs_capi` 不劫持宿主分配器。
   - `OwnedVal`：基于 `HandleScope` / `PersistentTable` 自动管理移动 GC 生存期。
2. **手写轻量 CLI（禁用 `clap`）**：
   - **`rejs`**（手写 `std::env::args()` 解析）：默认同时预注册 **`console.log`** 与全局 **`print()`**（直接兼容 `zoo.js.org` / Octane / V8 benchmark harness）；支持执行 `.js`/`.mjs`/`.rjsb`、`-e`/`-m`、`--no-jit`、`--no-opt-jit`、`--no-snapshot`、`--dump-bytecode`、`--gc-stats` 与交互式 REPL。
   - **`rejsc`**：离线将 `.js`/`.mjs` 编译为对齐零拷贝 `.rjsb`。
3. **特性矩阵合规（零 `tail-call` 与 `qjs-compat` 幽灵特性）**：
   - 验证 `--no-default-features`（纯解释器 iOS 核心）、`--no-default-features --features snapshot`（iOS 最佳无 JIT 推荐配置）与 `--all-features` 全量零告警编译（绝不用 `#[allow(dead_code)]` 压制未实现钩子警告）。

## 三、相对参考路径

- `./rejs/src/`
- `./skill/rust.md`
- `../git/v8/src/d8/d8.cc`（CLI：参数解析、`-e`/模块模式、`print`/`read`/`load` 与交互 shell）
- `../git/v8/src/d8/d8.h`（Shell 类结构：选项与全局状态）
- `../git/v8/include/libplatform/libplatform.h`（`NewDefaultPlatform`/`InitializePlatform`：宿主门面层职责划分）
- `../git/v8/src/libplatform/default-platform.cc`（平台实现：任务投递）
- `../git/v8/include/v8-initialization.h`（`V8::InitializePlatform`/`V8::Initialize`/`Dispose` 生命周期）
- `../git/v8/src/flags/flags.cc`（`FlagList::SetFlagsFromString`/`EnforceFlagImplications`：命令行开关与蕴含关系）
- `../git/v8/src/flags/flag-definitions.h`（`--jitless`/`--no-opt` 等运行时分层开关）
- `../git/v8/src/snapshot/mksnapshot.cc`（`mksnapshot`：离线生成启动/上下文快照的工具 = 对照 `rejsc`）
- `../git/v8/src/snapshot/snapshot.cc`（内嵌默认快照的装载与版本校验）
- `../git/v8/include/v8-snapshot.h`（`SnapshotCreator` 与外部启动数据接口）
- `../git/v8/src/init/v8.cc`（`v8::V8::Initialize` 的实现与全局一次性初始化）
- `../git/brimstone/src/main.rs`
- `../git/quickjs/qjs.c`

## 四、验收标准与执行命令

1. 验证 `cargo check -p rejs --no-default-features`、`cargo check -p rejs --no-default-features --features snapshot`、`cargo check -p rejs --all-features` 均零警告通过。
2. 集成测试（置于 `rejs/tests/`）：`rejsc` 编译含闭包的 RegExp/ESM 脚本为 `.rjsb` 并由 `rejs` 执行对比输出一致；验证 `snapshot` 与常规 `init` 启动后核心全局完全等价、内存超限/中断超时正确报错。
3. 运行 `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
