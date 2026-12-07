# 063 Profile 剖析并优化 Track A（iOS 无 JIT 超越 Hermes-v1）与 Tier-2

目标包: `rejs_vm`, `rejs_gc`, `rejs_object`, `rejs_jit`, `rejs_wasm`, `rejs_bench`
目标文件: 视剖析热点定位修改对应核心模块
前置依赖: `045`, `060`

## 一、背景与动机

进入 Tier-3 `rejs_opt`（工期 `14`）冲击 V8 总榜第一之前，必须先把 **Track A（无 JIT 模式：`--no-default-features --features snapshot`，专供 iOS）** 与 **Tier-2 基线 JIT（`--features jit`）** 打磨至极致：以 [zoo.js.org](https://zoo.js.org/) 当前 JIT-less 第一名 **`hermes-v1`（arm64 5,144 / amd64 4,279）** 与 **`V8 --no-opt`（Sparkplug）** 为硬性验收靶心，并通过惰性 `OnceCell` 与快照把冷启动压进 50 µs（彻底摆脱对不稳定 `become` 特性的强绑定，以 Quickening 超级指令 + 紧凑分派 + COW 快照实打实跑赢）。

## 二、核心设计与规范要求

1. **Profile 采样与热点清零**：
   - 运行 `./bench/rejs_bench/bench/bench.js --local` 与 `./sh/profile.sh` / 火焰图逐一检查：
     - Tier-1 解释器内 COW Quickening 超级指令融合与 PIC/ConstructCache 命中率；
     - `Value` 位解码/算术、`JsStr` `memchr`/SIMD、`JSON.parse` 单遍 Shape 转移命中；
     - `rejs_snapshot` 启动 `< 50 µs`（及 `OnceCell` 惰性 `wasmtime`/`icu` 零空转加载）；
     - `rejs_capi` 栈式 `HandleScope` 无分配往返与 `TypedFunc` 跳板。
2. **硬性量化验收红线（必须全部实测达标）**：
   - **Track A（iOS 无 JIT 赛道 `--no-default-features --features snapshot`）**：
     - 几何平均全面超越 `QuickJS`（`>= 3.0x`）与 **`hermes-v1`（目标 Octane `> 5,500` arm64 / `> 4,600` amd64，直接击败当前 JIT-less 榜首！）**；
     - 冷启动 **`< 50 µs`**（`<= 0.5x QuickJS`），子进程峰值 RSS **`<= 0.8x Hermes-v1`**，Stripped 二进制 **`<= 1.8 MiB`**。
   - **Track B Tier-2 基线 JIT（`--features snapshot,jit`）**：
     - 对标同机 `V8 --no-opt`（Sparkplug）达到 **`>= 0.9x–1.1x`**，为随后开启 Tier-3 `rejs_opt`（`14_opt_jit_maglev`）超越完整 V8 14.7.0 奠定无瓶颈底座。
   - **`rejs_capi` (`W6`)**：`>= 2.0x QuickJS C API`；`rejs_wasm` (`W8`)：近似 Cranelift 原生吞吐。

## 三、相对参考路径

- `./bench/rejs_bench/`
- `./skill/bench.md`
- `./skill/rust.md`
- `./issue/index.md`
- `../git/v8/src/flags/flag-definitions.h`（分层/预算/GC 等全部调优开关及其默认值与蕴含关系）
- `../git/v8/src/execution/tiering-manager.cc`（分层升级预算的口径）
- `../git/v8/src/heap/heap-controller.cc`（GC 触发阈值的动态增长模型）
- `../git/v8/src/heap/memory-reducer.cc`（空闲期 GC 压降策略）
- `../git/v8/src/profiler/cpu-profiler.cc`（CPU 采样剖析器的实现）
- `../git/v8/src/profiler/tick-sample.cc`（采样点与寄存器快照）
- `../git/v8/src/diagnostics/basic-block-profiler.cc`（基本块级计数剖析）
- `../git/v8/tools/profview/`（`--prof` 日志的处理与可视化）
- `../git/v8/src/objects/number-string-cache.cc`（热路径缓存化的范例）

## 四、验收标准与执行命令

1. `./bench/rejs_bench/bench/bench.js --local` 实测 JSON 校验 `parity` 全绿且 Track A（无 JIT 超越 `hermes-v1`）与 Tier-2 Sparkplug 指标 100% 达标。
2. `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
