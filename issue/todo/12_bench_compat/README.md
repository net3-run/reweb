# 工期 12：多引擎性能评测、三浏览器基线兼容验收与调优封版

严格遵循 [../../../skill/bench.md](../../../skill/bench.md) 与 [../../../skill/doc.md](../../../skill/doc.md)，建立独立评测包 `bench/rejs_bench`（8 大真实基准场景横向对比 QuickJS/QuickJS-NG/Hermes/Boa/V8）、结合 [../../../compat.nt](../../../compat.nt) 与 [../../issue/compat_matrix.nt](../../compat_matrix.nt) 实现 Everyday-V8 + 三浏览器 Baseline test262/差分验证体系，执行 Profile 调优直至全部量化性能指标与兼容度红线达标，并完成 SVG 图表与多语言文档发布。

- 波次：第 7 波（早鸟 `059`..`061` 在工期 05 完成后即可并行搭架；终验 `062`..`064` 汇合全部工期收口）
- 涉及包：`rejs_bench`、`rejs`、全工作区优化
- 前置工期：`05`（早鸟脚手架）、[08_capi_miniblink](../08_capi_miniblink/README.md)、[09_jit_baseline](../09_jit_baseline/README.md)、[10_wasm_runtime](../10_wasm_runtime/README.md)、[11_temporal_intl](../11_temporal_intl/README.md)
- 下游解锁：无（工程收口发布）

## 任务清单

- [059_bench_harness_engine.md](059_bench_harness_engine.md) 构建 `rejs_bench` 统一评测 Trait、`parity` 指纹与多引擎特征适配器（包：`rejs_bench`；前置 `028`）
- [060_bench_workload_suite.md](060_bench_workload_suite.md) 实现 8 大性能基准负载套件（覆盖启动/微基准/Octane/JSON/RegExp/GC/C-API/Wasm）（包：`rejs_bench`；前置 `059`）
- [061_compat_test262_runner.md](061_compat_test262_runner.md) 实现 `compat.nt` 驱动的 3 层兼容评测与差分预言机（包：`rejs_bench`；前置 `059`）
- [062_bench_report_action.md](062_bench_report_action.md) 实现 `action.js`、`bench/bench.js`、SVG 生成与 `mdt` 分层文档（包：`rejs_bench`, `rejs`；前置 `060`）
- [063_perf_profile_tune.md](063_perf_profile_tune.md) 采集 Profile 与汇编剖析，完成关键路径调优直至全面超越 QuickJS 与 Hermes（包：全核心引擎包；前置 `045`, `050`, `054`, `058`, `060`）
- [064_compat_fuzz_release.md](064_compat_fuzz_release.md) 达标三浏览器基线 >=95% 通过率、全链路 Fuzz 与最终文档发布（包：`rejs_bench`, `rejs`, `rejs_capi`, `rejs_wasm`；前置 `061`, `062`, `063`）

## 出口验收

1. 解释器（`rejs-interp`）几何平均 >= 2.5x QuickJS 且 >= 1.2x Hermes；基线 JIT（`rejs-jit`）>= 6x QuickJS 且 >= 3x Hermes；`rejs_capi` >= 1.5x QuickJS。
2. Everyday-V8 + 三浏览器 Baseline 测试通过率 >= 95.0%，Fuzz 零崩溃/UB，`./sh/clippy.sh` 与 `./test.sh` 全绿通过。

## 导航

- [上一工期：11](../11_temporal_intl/README.md) | [返回工期总览](../README.md)
