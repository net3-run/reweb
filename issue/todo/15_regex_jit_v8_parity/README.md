# 工期 15：正则原生 JIT、老生代按页压缩、zoo.js.org 夺冠打磨与 Fuzzilli 封版

补全 `rejs` 在 [zoo.js.org](https://zoo.js.org/) 两榜同时冲击第一名的最后四块拼图：`Irregexp-lite` 正则原生 JIT（居于 `rejs_jit/src/regex_jit/`，受 `jit` 特性严格门控零环依赖，攻克 `RegExp > 12,000`）、Orinoco 级老生代按页增量压缩 + `LargeObjSpace` + `ReadOnlySpace` + `gc-stress` 毒化自检（攻克 `SplayLatency > 130,000` 并支撑 `rejs_snapshot`）、直对接 `ivankra/javascript-zoo` 的 Octane 17 项/JetStream/Web-Tooling 火焰图循环打磨直至击败 **V8 14.7.0（65,722 arm64 / 60,309 amd64）** 与 **`hermes-v1`（5,144 arm64 / 4,279 amd64）**，并以 Brimstone 式 4 类快照测试 + Fuzzilli 差分模糊测试 + `mdt` 多语言文档完美收口。

- 波次：第 2/3 波并行（`078` 解锁 `068`）、第 6–8 波收口（`077`、`079`、`080`）
- 涉及包：`rejs_jit`、`rejs_regex`、`rejs_gc`、`rejs_opt`、`rejs_bench`、`rejs`
- 前置工期：`007`/`008`（`078`）、`029`/`047`/`048`（`077`）、`063`/`076`（`079`）、`064`/`079`（`080`）
- 下游解锁：无（全项目终验收口）

## 任务清单

- [077_regex_jit_irregexp.md](077_regex_jit_irregexp.md) 在 `rejs_jit` 中实现可选 Irregexp-lite 原生正则 JIT（`RegExp > 12,000`）（包：`rejs_jit`, `rejs_regex`；前置 `029`, `047`, `048`）
- [078_gc_compact_los_stress.md](078_gc_compact_los_stress.md) 实现老生代按页压缩、`LargeObjSpace`、`ReadOnlySpace` 与 `gc-stress`（包：`rejs_gc`；前置 `007`, `008`）
- [079_bench_zoo_v8_parity.md](079_bench_zoo_v8_parity.md) 实现 `zoo.js.org` 17 项/JetStream/Web-Tooling 循环调优直至双榜第一（包：`rejs_bench`；前置 `060`, `063`, `076`, `077`）
- [080_fuzzilli_snapshot_suite.md](080_fuzzilli_snapshot_suite.md) 实现 4 类快照测试、Fuzzilli 差分模糊测试与多语言文档终验发布（包：`rejs`, `rejs_opt`, `rejs_bench`；前置 `064`, `076`, `079`）

## 出口验收

1. **有 JIT 赛道（`default`/`full`）**：`zoo.js.org` Octane 17 项几何平均 **超越 `v8 14.7.0`（>= 66,000 arm64 / >= 61,000 amd64）**；**无 JIT 赛道（iOS `--no-default-features --features snapshot`）**：**稳超 `hermes-v1`（> 5,500 arm64 / > 4,600 amd64）** 登顶第一！
2. 4 类 Snapshot 测试、Fuzzilli 24h（三层差分 + `gc-stress`）零崩溃零误优化、分域 Test262 `>= 96.5%`、`./sh/clippy.sh` 与 `./test.sh` 全绿通过。

## 导航

- [上一工期：14](../14_opt_jit_maglev/README.md) | [返回工期总览](../README.md)
