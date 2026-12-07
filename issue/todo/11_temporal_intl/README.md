# 工期 11：TC39 Temporal 与模块化 ECMA-402 Intl（4 组合正交互操作）

分别以独立可裁剪 crate `rejs_temporal`（`temporal_rs 0.2.6` + 可选外部文件系统 TZDB）与 `rejs_intl`（`icu` 2.4.0 + `icu_experimental` 0.7.0 + `icu_provider_blob` 2.4.0 叠加数据模型）实现完整三浏览器 Temporal 与 ECMA-402 Intl 标准，依托 `rejs_vm` 轻量纯数据 `TemporalRepr` 与零-`dyn` `TemporalHookTable`/`IntlHookTable` 实现**全部 4 种特性组合（`!T!I`、`T!I`、`!TI`、`TI`）无环协同互操作**（Wave 6 仅交付本包，不修改 `rejs_capi`/`rejs`）。

- 波次：第 6 波（与 [08_capi_miniblink](../08_capi_miniblink/README.md) `040`..`043`、[09_jit_baseline](../09_jit_baseline/README.md)、[10_wasm_runtime](../10_wasm_runtime/README.md) 并行）
- 涉及包：`rejs_temporal`、`rejs_intl`
- 前置工期：[07_async_module](../07_async_module/README.md)
- 下游解锁：[044_capi_eval_job_mod_ext](../08_capi_miniblink/044_capi_eval_job_mod_ext.md)、[12_bench_compat](../12_bench_compat/README.md)

## 任务清单

- [055_temporal_core_plain.md](055_temporal_core_plain.md) 基于 `temporal_rs` 实现 `Now`/`Instant`/`Duration`/全套 `Plain*` 与无 `intl` 回退（包：`rejs_temporal`；前置 `033`, `039`）
- [056_temporal_zoned_install.md](056_temporal_zoned_install.md) 实现 `ZonedDateTime`（含 `getTimeZoneTransition`/`withPlainTime`）与 `TemporalHookTable`（包：`rejs_temporal`；前置 `055`）
- [057_intl_locale_collator_num.md](057_intl_locale_collator_num.md) 基于 ICU4X 2.x 实现 `Locale`/`Collator`/`NumberFormat` v3/`PluralRules`（包：`rejs_intl`；前置 `028`, `039`）
- [058_intl_datetime_seg_install.md](058_intl_datetime_seg_install.md) 实现 `DateTimeFormat`/`Segmenter`/`DurationFormat` 与 `Temporal`<->`Intl` 四组合互操作（包：`rejs_intl`；前置 `057`）

## 出口验收

1. 覆盖全部 4 组特征矩阵编译与双向 `toLocaleString` / `DateTimeFormat.format(temporal)` 测试；`rejs_temporal` 与 `rejs_intl` 均严格零同步原语/零原子/零互依赖。
2. `./sh/clippy.sh` 与 `./test.sh` 全绿通过。

## 导航

- [上一工期：10](../10_wasm_runtime/README.md) | [返回工期总览](../README.md) | [下一工期：12](../12_bench_compat/README.md)
