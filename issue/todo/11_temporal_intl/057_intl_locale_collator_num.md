# 057 基于 ICU4X 2.x 实现 Intl.Locale、Collator、NumberFormat v3 与 PluralRules

目标包: `rejs_intl`
目标文件: `crate/rejs_intl/Cargo.toml`, `crate/rejs_intl/src/{lib.rs,error.rs,locale.rs,collator.rs,number_fmt.rs,plural.rs}`
前置依赖: `028`, `039`

## 一、背景与动机

针对原规划中 ICU4X 2.x 依赖与特性设计的两项隐患：① `RelativeTimeFormat`/`DisplayNames`/`DurationFormat`/`NumberFormat` v3 在 ICU4X 2.x 中需要 **`icu_experimental`**，而外部 `.postcard` Blob 数据加载需要 **`icu_provider_blob`**（+ `icu/serde`）；② `intl-compiled-data` 与 `intl-external-data` 必须可叠加（additive）而非互斥，否则 `--all-features` 编译必定崩溃。同时单线程 `rejs_intl` 严禁携带 `clippy.toml` 同步原语豁免，并全面补齐 `compat_matrix.nt` 所列 `Locale`/`NumberFormat v3`/`PluralRules` 新特性。

## 二、核心设计与规范要求

1. **ICU4X 2.x 真实组件边界与叠加数据架构（`Cargo.toml`, `lib.rs`）**：
   - 使用 **`cargo add -p rejs_intl`** 按需接入 `icu`、`icu_experimental` 与 `icu_provider_blob`（不带版本号，取最新稳定版；下列版本号是 2026-12-07 的核实快照）；**删除多余 `crate/rejs_intl/clippy.toml`**。快照：`icu` `2.4.0`（特性含 `compiled_data`、`serde`）、`icu_experimental` `0.7.0`（模块 `dimension`/`displaynames`/`duration`/`measure`/`personnames`/`relativetime`/`transliterate`/`units`）、`icu_provider_blob` `2.4.0`；`icu_experimental` 与 `icu` 主版本号不同步（它要求 `icu_* ~2.4.0`），升级时任一方跳动都要重新核实 `BlobDataProvider` 的数据格式兼容性。
   - **接入方式**：`icu` 系组件的默认特性都自带 `compiled_data`（已核实 `icu_datetime` 默认 `["compiled_data", "ixdtf"]`、`icu_segmenter` 默认 `["compiled_data", "auto"]`、`icu_collator` 默认 `["compiled_data"]`、`icu_normalizer` 默认 `["compiled_data", "utf8_iter", "utf16_iter"]`、`icu_experimental` 默认 `["compiled_data"]`）。因此必须 `--no-default-features` 接入，再逐个补回功能性特性（`ixdtf`/`auto`/`utf8_iter`/`utf16_iter` 等按需），数据特性只经 `intl-compiled-data` 转发各组件的 `compiled_data`；否则单独开启 `intl-external-data` 时数据仍会被编进二进制。
   - `intl-compiled-data` 与 `intl-external-data` 严格**可同时开启**（优先查找运行时注入的外部 `.postcard` `BlobDataProvider`，缺省回退编译期内置数据）。
2. **`Intl.Locale` 与全局辅函数（`locale.rs`）**：
   - `Intl.getCanonicalLocales`、`Intl.supportedValuesOf`。
   - `Intl.Locale`：`maximize()`/`minimize()`、信息访问器（`getCalendars`/`getCollations`/`getHourCycles`/`getNumberingSystems`/`getTimeZones`/`getTextInfo`/`getWeekInfo`）及最新 **`firstDayOfWeek`**、**`variants`** getter（含对应构造器选项验证）。
3. **`Intl.Collator`（`collator.rs`）**：完整 `usage`/`sensitivity`/`numeric`/`caseFirst`/`ignorePunctuation`/`compare`/`resolvedOptions` + **`supportedLocalesOf`**。
4. **`Intl.NumberFormat` v3 与 `Intl.PluralRules`（`number_fmt.rs`, `plural.rs`）**：
   - **`NumberFormat` v3 完整特性**：`roundingIncrement`、`roundingPriority`（`"auto"`/`"morePrecision"`/`"lessPrecision"`）、`trailingZeroDisplay`（`"auto"`/`"stripIfInteger"`）、`useGrouping` 字符串值（`"always"`/`"auto"`/`"min2"`）、`signDisplay: "negative"`、**`format(stringDecimal)` 任意精度字符串十进制格式化**、`formatToParts`/`formatRange`/`formatRangeToParts`/`resolvedOptions`/**`supportedLocalesOf`**。
   - **`PluralRules` 补全**：支持 `notation`、`compactDisplay`、`roundingMode`、`roundingPriority`、`trailingZeroDisplay`、`select`/`selectRange`/`resolvedOptions`/**`supportedLocalesOf`**。

## 三、相对参考路径

- `./crate/rejs_intl/src/`
- `./skill/rust.md`
- `./issue/compat_matrix.nt`
- `../git/v8/src/builtins/builtins-intl.cc`（`Collator` 等构造器、`Intl.getCanonicalLocales`/`Intl.supportedValuesOf` 的 C++ 内建）
- `../git/v8/src/builtins/builtins-intl-gen.cc`（Intl 相关的 CSA 辅助）
- `../git/v8/src/objects/intl-objects.cc`（`Intl` 命名空间辅助：规范化区域设置/支持区域设置/默认区域设置）
- `../git/v8/src/objects/js-locale.cc`（`JSLocale`：`maximize`/`minimize` 与信息访问器）
- `../git/v8/src/objects/js-locale.h`（`JSLocale` 内部槽）
- `../git/v8/src/objects/js-collator.cc`（`JSCollator`：选项解析与 `compare`/`resolvedOptions`）
- `../git/v8/src/objects/js-number-format.cc`（`JSNumberFormat`：v3 选项与 `format`/`formatRange`）
- `../git/v8/src/objects/js-plural-rules.cc`（`JSPluralRules`：选项解析与 `select`/`selectRange`）
- `../git/v8/src/objects/js-plural-rules-internal.cc`（PluralRules 的内部类型运算）
- `../git/v8/src/objects/option-utils.cc`（Intl 选项解析通用工具）
- `../git/v8/src/init/icu_util.cc`（ICU 数据初始化：外部数据文件的加载 = 对照 `intl-external-data`）
- `../git/v8/src/init/bootstrapper.cc`（`Intl` 全局与各构造器的安装）
- `../git/brimstone/icu/`
- `../git/quickjs/intl/`

## 四、验收标准与执行命令

1. 验证 `crate/rejs_intl/clippy.toml` 不存在，且同时开启 `--features intl-compiled-data,intl-external-data` 与单独开启分别编译通过。
2. 单元测试覆盖：`Intl.Locale("zh-Hans-CN").{firstDayOfWeek,variants}`、`Collator` 拼音排序、`NumberFormat` v3（`"12345678901234567890.123"` 字符串精确格式、`roundingIncrement`、`useGrouping: "min2"`、`signDisplay: "negative"`）、`PluralRules` `compact` 与 `supportedLocalesOf`。
3. `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
