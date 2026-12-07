# 079 实现 zoo.js.org 17 项/JetStream/Web-Tooling 循环调优直至双榜第一

目标包: `rejs_bench`
目标文件: `bench/rejs_bench/src/suite/{mod.rs,octane.rs,jetstream.rs,web_tooling.rs,flamegraph.rs}`, `bench/rejs_bench/zoo/{engines_rejs.json,gen_octane.sh,run_zoo.js}`
前置依赖: `060`, `063`, `076`, `077`

## 一、背景与动机

用户明确要求：**直接对接 [zoo.js.org](https://zoo.js.org/)（[ivankra/javascript-zoo](https://github.com/ivankra/javascript-zoo)）与当前第一名实机评测对比并反复优化直至分数夺冠，同时保证无 JIT（iOS 构型）稳居 JIT-less 第一！** 本单复用并超越 `../git/brimstone/tests/perf/` 与 `ivankra/javascript-zoo/bench/`，建成端到端可自动对比 V8 14.7.0 与 Hermes-v1、定位每个拖后腿子项火焰图的“跑分-剖析-优化”闭环引擎。

## 二、核心设计与规范要求

1. **原汁原味 `zoo.js.org` Octane 15 文件 / 17 项指标评测器（`suite/octane.rs`, `zoo/`）**：
   - 严格对齐 `ivankra/javascript-zoo/bench/gen-octane.sh` 与 `harness/bench.py` 的全部 17 项指标及几何平均公式：
     - `Richards`, `DeltaBlue`, `Crypto`, `RayTrace`, `EarleyBoyer`, `RegExp`, `Splay`, `SplayLatency`, `NavierStokes`, `PdfJS`, `Mandreel`, `MandreelLatency`, `Gameboy`, `CodeLoad`, `Box2D`, `zlib`, `Typescript`。
   - **内置双赛道与榜单雷达对比表**：自动加载同机跑测的 **`v8 14.7.0`** 与 **`hermes-v1`** 数据（参考线上基线 arm64 V8 **65,722** / amd64 V8 **60,309**；arm64 Hermes-v1 **5,144** / amd64 **4,279**），逐项输出 `rejs / 冠军` 比值雷达，高亮差距 > 10% 的子项（`RegExp`、`CodeLoad`、`SplayLatency`、`Gameboy`、`Box2D`、`Typescript` 等）。
2. **Brimstone 级扩展套件与自动化火焰图（`jetstream.rs`, `web_tooling.rs`, `flamegraph.rs`）**：
   - 移植 JetStream 纯 JS 核心集与 Web Tooling Benchmark（验证经过 `078` 按页压缩与 `LargeObjSpace` 后绝不发生 Brimstone 的 18 项合并 `typescript` OOM！）。
   - 支持 `--flamegraph` 一键按 `[profile.bench]` 带符号编译采集当前落后最严重子项的 SVG 火焰图与反汇编热块统计，驱动 `rejs_opt`（内联/拆箱/BCE/逃逸分析）与 `rejs_jit`/`rejs_gc` 持续迭代优化。
3. **双榜第一达标与 `javascript-zoo` 集成配置（`zoo/engines_rejs.json`）**：
   - 反复 Profile 调优直至达成硬性冠军验收指标：
     - **Track A（iOS 无 JIT `--no-default-features --features snapshot`）**：Octane 17 项几何平均 **稳超 `hermes-v1`（目标 `> 6,000` arm64 / `> 5,000` amd64，JIT-less 榜第一！）**，剥离体积 `<= 1.8 MiB`。
     - **Track B（全特性 `default` / `--features snapshot,jit,opt-jit`）**：17 项全部跑满 `parity` 通过且几何平均 **反超 `v8 14.7.0`（目标 `>= 66,000` arm64 / `>= 61,000` amd64，总榜第一！）**，冷启动 `< 50 µs`，峰值 RSS `<= 0.4x V8`。
   - 编写规范的 `zoo/engines_rejs.json`（含 `rejs` 与 `rejs jitless` 两套变体描述），可直接提交上游 `ivankra/javascript-zoo`。

## 三、相对参考路径

- `./bench/rejs_bench/`
- `./skill/bench.md`
- `../git/v8/test/js-perf-test/`（V8 内置 JS 性能用例：负载与计时驱动脚本的组织方式）
- `../git/v8/test/benchmarks/cpp/benchmark-main.cc`（基准驱动：预热/迭代/统计输出）
- `../git/v8/tools/testrunner/`（多引擎/多变体批量运行与结果汇总框架）
- `../git/v8/tools/profview/`（`--prof` 采样日志的火焰图式可视化）
- `../git/v8/src/base/platform/time.cc`（高精度计时：负载内自测计时器的实现参照）
- `../git/v8/src/flags/flag-definitions.h`（跑分所需的全部运行时开关清单）
- `../git/brimstone/tests/perf/`

## 四、验收标准与执行命令

1. 运行 `cargo run --release -p rejs_bench -- --suite octane --vs v8,hermes-v1 --json` 校验 17/17 项 `parity` 100% 一致，Track A 超越 `hermes-v1` 且 Track B 几何平均超越同机 V8 14.7.0 登顶第一！
2. 运行 JetStream 核心集与 Web Tooling 18 项无 OOM 零报错完成，`./sh/clippy.sh` 与 `./test.sh` 全绿通过。
