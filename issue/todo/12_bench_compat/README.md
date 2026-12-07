# 工期 12：多引擎双组评测、三浏览器兼容与 iOS/Baseline 调优

严格遵循 [../../../skill/bench.md](../../../skill/bench.md) 与 [../../../skill/doc.md](../../../skill/doc.md)，建立独立评测包 `bench/rejs_bench`（区分“进程内 FFI”与“隔离 CLI 进程”双公平对照组），结合 [../../../compat.nt](../../../compat.nt)、固定 Commit SHA 的 `tc39/test262` 与 `ivankra/javascript-zoo` `conformance/` 实现分域兼容门禁，率先攻克 **Track A（iOS 无 JIT：`--no-default-features --features snapshot`）超越 `hermes-v1`（5,144 arm64 / 4,279 amd64）**，并为 [14_opt_jit_maglev](../14_opt_jit_maglev/README.md) 与 [079_bench_zoo_v8_parity](../15_regex_jit_v8_parity/079_bench_zoo_v8_parity.md) 正面超越 V8 14.7.0 登顶 [zoo.js.org](https://zoo.js.org/) 铺平道路。

- 波次：第 7 波（收口全工作区扩展装配并搭建双轨评测与 Fuzz 体系）
- 涉及包：`rejs_bench`、`rejs`
- 前置工期：[07_async_module](../07_async_module/README.md)、[08_capi_miniblink](../08_capi_miniblink/README.md)、[09_jit_baseline](../09_jit_baseline/README.md)、[10_wasm_runtime](../10_wasm_runtime/README.md)、[11_temporal_intl](../11_temporal_intl/README.md)
- 下游解锁：[079_bench_zoo_v8_parity](../15_regex_jit_v8_parity/079_bench_zoo_v8_parity.md)、[080_fuzzilli_snapshot_suite](../15_regex_jit_v8_parity/080_fuzzilli_snapshot_suite.md)

## 任务清单

- [059_bench_harness_engine.md](059_bench_harness_engine.md) 装配 `rejs` 扩展特性并构建进程内/CLI 双组 `rejs_bench` 与 `parity` 框架（包：`rejs`, `rejs_bench`；前置 `039`, `043`, `050`, `054`, `056`, `058`）
- [060_bench_workload_suite.md](060_bench_workload_suite.md) 实现 8 大基准负载（纯原生 `rejs.h` `W6`、子进程 RSS 与剥离体积预算）（包：`rejs_bench`；前置 `043`, `059`）
- [061_compat_test262_runner.md](061_compat_test262_runner.md) 实现固定 SHA `test262`、`javascript-zoo/conformance/` 与差分预言机（包：`rejs_bench`；前置 `059`）
- [062_bench_report_action.md](062_bench_report_action.md) 安装 `@i18n.site/rs.action` / `s3up` 并实现 SVG/mdt 报告流水线（包：`rejs_bench`, `rejs`；前置 `060`）
- [063_perf_profile_tune.md](063_perf_profile_tune.md) Profile 剖析与 Track A（iOS 无 JIT 超越 Hermes-v1）及 Tier-2 Sparkplug 达标（包：全核心引擎包；前置 `045`, `060`）
- [064_compat_fuzz_release.md](064_compat_fuzz_release.md) 达标分域 Test262、`proptest`+`cargo-fuzz` 与 3 层差分 Fuzz 封版（包：`rejs_bench`, `rejs`, `rejs_capi`, `rejs_wasm`；前置 `061`, `062`, `063`）

## 出口验收

1. **Track A（iOS 无 JIT）**：`rejs --no-default-features --features snapshot` 几何平均超越 `hermes-v1`（arm64 5,144 / amd64 4,279），体积 `<= 1.8 MiB`；Tier-2 `rejs-jit` 逼近 V8 Sparkplug（`>= 0.9x V8 --no-opt`）。
2. Test262 `core >= 96.5%`、全特性 `jit` 0 退化、`proptest` + `cargo-fuzz` 零崩溃，为 `079`（Tier-3 `rejs_opt` 夺冠 V8 65,722）完成基础设施就位。

## 导航

- [上一工期：11](../11_temporal_intl/README.md) | [返回工期总览](../README.md) | [下一工期：13](../13_macro_snapshot/README.md)
