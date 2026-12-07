# 工期 11：TC39 Temporal 与模块化 ECMA-402 Intl（可选特性包）

分别以独立可裁剪 crate `rejs_temporal`（特性 `temporal` 默认开启，采用 V8/Boa 同源纯 Rust `temporal_rs`）与 `rejs_intl`（特性 `intl` 可选，采用 Unicode 官方纯 Rust 模块化 `icu` ICU4X 2.x）落地三大浏览器已全面支持的高阶时间与国际化标准，既保证兼容完备又让轻量嵌入式配置可零负担关闭。

- 波次：第 6 波（与 [08_capi_miniblink](../08_capi_miniblink/README.md)、[09_jit_baseline](../09_jit_baseline/README.md)、[10_wasm_runtime](../10_wasm_runtime/README.md) 并行）
- 涉及包：`rejs_temporal`、`rejs_intl`、`rejs`、`rejs_capi`
- 前置工期：[07_async_module](../07_async_module/README.md)
- 下游解锁：[12_bench_compat](../12_bench_compat/README.md)

## 任务清单

- [055_temporal_core_plain.md](055_temporal_core_plain.md) 基于 `temporal_rs` 实现 `Temporal.Now`/`Instant`/`Duration` 与全套 Plain 类型（包：`rejs_temporal`；前置 `033`, `039`）
- [056_temporal_zoned_install.md](056_temporal_zoned_install.md) 实现 `Temporal.ZonedDateTime`、`toTemporalInstant` 与特性挂载（包：`rejs_temporal`, `rejs`, `rejs_capi`；前置 `055`）
- [057_intl_locale_collator_num.md](057_intl_locale_collator_num.md) 基于 ICU4X 实现 `Intl.Locale`/`Collator`/`NumberFormat`/`PluralRules`（包：`rejs_intl`；前置 `028`, `039`）
- [058_intl_datetime_seg_install.md](058_intl_datetime_seg_install.md) 实现 `Intl.DateTimeFormat`/`Segmenter`/`DurationFormat` 与特性挂载（包：`rejs_intl`, `rejs`, `rejs_capi`；前置 `057`）

## 出口验收

1. 开启 `temporal` 与 `intl` 时，主流三大浏览器对应的 Temporal 与 Intl Baseline 用例通过；关闭对应特性时零编译依赖与零二进制数据膨胀。
2. `./sh/clippy.sh` 与 `./test.sh` 全绿通过。

## 导航

- [上一工期：10](../10_wasm_runtime/README.md) | [返回工期总览](../README.md) | [下一工期：12](../12_bench_compat/README.md)
