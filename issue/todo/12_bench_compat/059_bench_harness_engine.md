# 059 装配 rejs L5 扩展并构建进程内/CLI 双组 rejs_bench 评测框架

目标包: `rejs`, `rejs_bench`
目标文件: `rejs/src/engine.rs`, `bench/rejs_bench/Cargo.toml`, `bench/rejs_bench/build.rs`, `bench/rejs_bench/src/{lib.rs,base.rs,parity.rs,engine/mod.rs,engine/rejs.rs,engine/quickjs.rs,engine/hermes.rs,engine/boa.rs,engine/v8.rs}`
前置依赖: `039`, `043`, `050`, `054`, `056`, `058`

## 一、背景与动机

在收口 Wave 6 的同时完成两件事：① 在 `rejs/src/engine.rs` 无冲突汇合挂载 `#[cfg(feature = "wasm" | "temporal" | "intl")]` 扩展（`install_wasm` / `install_temporal` / `install_intl`）；② 按 `./skill/bench.md` 打造公平可复现的多引擎 `rejs_bench` 框架，严格杜绝“以进程内 FFI Rust 库调用对比含 `fork+exec` 开销的子进程 CLI”的错误对比基准！

## 二、核心设计与规范要求

1. **`rejs` 门面无冲突汇合装配（`rejs/src/engine.rs`）**：
   - 在 `Context::new` 内按可选特性依次挂载 `install_wasm`、`install_temporal`、`install_intl`（验证 `!T!I`、`T!I`、`!TI`、`TI`、`--no-default-features --features snapshot`、`--all-features` 均零警告编译与运行时互通）。
2. **公平双组评测协议与 `EngineBench` Trait（`base.rs`, `parity.rs`）**：
   - **Group A（进程内 FFI 对照组）**：`rejs-interp`（无 JIT）、`rejs-jit`（Tier-2）、`rejs-opt`（预留 Tier-3 槽位）对比 `quickjs` / `quickjs-ng` / `boa_engine`（`-O3 -DNDEBUG` 同编译器经 `build.rs` 静态编入，及宿主存在时的 `libhermesvm` JSI 静态库），所有对比在 JSON 元数据内固化上游仓库 Git SHA 与编译参数。
   - **Group B（独立隔离 CLI 进程对照组）**：严格对比同级独立进程 **`rejs` CLI（含 `--no-jit`）** vs `v8`（从 `../git/v8` 构建的 `d8`，或 `node --jitless`）/ `hermes-v1` / `bun`，或使用脚本内部 `Date.now()` / 高精度计时器自测排除 `fork+exec` 干扰；元数据记录所对比 V8 的构建版本号（`zoo.js.org` 榜单基线为 V8 14.7.0，`../git/v8` 当前主干为 16.1.0，两者不可混报）。
   - 统一 `parity` 确定性校验（标准输出 + 返回值 `ihash::hash64`），结果不一致立即报错中止。
3. 结构体结果通过 `sonic-rs` 输出 JSON（禁止污染主库 `rejs` 依赖）。

## 三、相对参考路径

- `./rejs/src/`
- `./bench/rejs_bench/`
- `./skill/bench.md`
- `./skill/rust.md`
- `../git/v8/test/benchmarks/`（C++ 基准夹具：计时与统计的组织方式）
- `../git/v8/test/js-perf-test/`（JS 性能测试集：基准脚本结构）
- `../git/v8/tools/testrunner/`（测试/基准运行器框架：结果输出与变体管理）
- `../git/v8/src/base/platform/time.cc`（高精度计时抽象）
- `../git/v8/src/flags/flags.cc`（引擎变体开关的设置方式）
- `../git/quickjs/`
- `../git/quickjs-ng/`
- `../git/hermes/`
- `../git/boa/`

## 四、验收标准与执行命令

1. `cargo check -p rejs --no-default-features --features snapshot`、`--all-features` 以及 `cargo check -p rejs_bench --features bench-quickjs` 均零警告通过。
2. 单元测试校验 4 组合 Temporal/Intl 互操作以及 `rejs-interp`、`rejs-jit`、`quickjs` 下 `parity` 100% 一致。
3. `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
