# 058 实现 Intl.DateTimeFormat/Segmenter/DurationFormat 与 Temporal 4 组合互操作

目标包: `rejs_intl`
目标文件: `crate/rejs_intl/src/{datetime_fmt.rs,list_rel_disp.rs,segmenter.rs,duration_fmt.rs,install.rs}`, `crate/rejs_intl/tests/intl_api.rs`
前置依赖: `057`

## 一、背景与动机

补齐三大浏览器均已支持的 `Intl` 其余构造器（含 ES2024/2025 `Segmenter`、`DurationFormat` 与 `DateTimeFormat` UTC 偏移量字符串时区如 `"+05:30"`），并以零-`dyn` `IntlHookTable` 实现全部 4 种特性组合（`!T!I`、`T!I`、`!TI`、`TI`）下 `String.prototype.toLocaleLowerCase/UpperCase`/`BigInt.prototype.toLocaleString`/`Temporal.*.prototype.toLocaleString` 与 `DateTimeFormat.format(temporal)` 的完整互操作（本单不修改 `rejs_capi`/`rejs`，彻底清除 `browser` 幽灵特性描述）。

## 二、核心设计与规范要求

1. **`Intl.DateTimeFormat`（`datetime_fmt.rs`）**：
   - `dateStyle`/`timeStyle`/细粒度选项/`hourCycle`/`hour12`、**`timeZone` 支持固定 UTC 偏移量字符串（如 `"+05:30"`/`"-08:00"`）**、`supportedLocalesOf`/`resolvedOptions`/`format`/`formatToParts`/`formatRange`/`formatRangeToParts`。
   - **Temporal 对象格式化与规范校验**：经 `TemporalHookTable` 识别并提取 `TemporalRepr` —— 允许格式化 `Instant`/`PlainDate`/`PlainTime`/`PlainDateTime`/`PlainYearMonth`/`PlainMonthDay`，而按规范向 `DateTimeFormat.prototype.format` 传入 **`Temporal.ZonedDateTime` 必须严格抛出 `TypeError`**！
2. **`RelativeTimeFormat` / `ListFormat` / `DisplayNames`（`list_rel_disp.rs`）**：
   - 全量补充静态 **`supportedLocalesOf`** 与实例 `resolvedOptions()`。
3. **`Segmenter` 与 `DurationFormat`（`segmenter.rs`, `duration_fmt.rs`）**：
   - `Segmenter`（`grapheme`/`word`/`sentence`、`Segments`、`containing`、`supportedLocalesOf`）；`DurationFormat`（`years..nanoseconds` + 兼容 `Temporal.Duration` 对象输入、`supportedLocalesOf`）。
4. **无环注册与 4 组合双向联动（`install.rs`, `tests/intl_api.rs`）**：
   - 导出 `pub fn install_intl(vm: &mut Vm, realm: RealmId)`：挂载全部 `Intl` 构造器，向 `vm.intl_hook` 注册钩子自动升级 **`Date.prototype.toLocale*String`、`Number.prototype.toLocaleString`、`BigInt.prototype.toLocaleString`、`String.prototype.{localeCompare,toLocaleLowerCase,toLocaleUpperCase}` 以及全部 8 类 `Temporal.*.prototype.toLocaleString`**（无论先 `install_intl` 还是先 `install_temporal` 均自动互通）。
   - `tests/intl_api.rs` 验证 UTC 偏移时区、CJK 分词与复杂 Emoji 分字素、`DurationFormat(Temporal.Duration)`、`DateTimeFormat.format(ZonedDateTime)` 抛 `TypeError` 与全方法 `supportedLocalesOf`。

## 三、相对参考路径

- `./crate/rejs_intl/src/`
- `./crate/rejs_intl/tests/`
- `./skill/rust.md`
- `./issue/compat_matrix.nt`
- `../git/v8/src/objects/js-date-time-format.cc`（`JSDateTimeFormat`：时区选项与 Temporal 对象格式化入口）
- `../git/v8/src/objects/js-date-time-format.h`（`JSDateTimeFormat` 内部槽）
- `../git/v8/src/objects/js-segmenter.cc`（`JSSegmenter`：粒度选项与 `resolvedOptions`/`segment`）
- `../git/v8/src/objects/js-segments.cc`（分段结果与 `containing`）
- `../git/v8/src/objects/js-segment-iterator.cc`（分段迭代器）
- `../git/v8/src/objects/js-duration-format.cc`（`JSDurationFormat`）
- `../git/v8/src/objects/js-list-format.cc`（`JSListFormat`）
- `../git/v8/src/objects/js-relative-time-format.cc`（`JSRelativeTimeFormat`）
- `../git/v8/src/objects/js-display-names.cc`（`JSDisplayNames`）
- `../git/v8/src/builtins/builtins-intl.cc`（`toLocale*` 系列方法的 Intl 实现）
- `../git/v8/src/builtins/builtins-temporal.cc`（Temporal 对象的 `toLocaleString`）
- `../git/v8/src/init/bootstrapper.cc`（Intl 构造器与 `toLocale*` 方法的安装）
- `../git/v8/src/init/icu_util.cc`（ICU 数据来源与版本校验）
- `../git/v8/test/intl/`（Intl 行为测试用例库）
- `../git/quickjs/intl/`

## 四、验收标准与执行命令

1. 验证本单未触碰 `rejs_capi` 或 `rejs`，且 4 组特征矩阵编译构建均无报错无警告。
2. 运行 `cargo test -p rejs_intl --all-features`、`./sh/clippy.sh` 与 `./test.sh` 全绿通过。
