# 057 基于 ICU4X 2.x 实现 Intl.Locale、Collator、NumberFormat v3 与 PluralRules

目标包: `rejs_intl`
目标文件: `crate/rejs_intl/Cargo.toml`, `crate/rejs_intl/src/{lib.rs,error.rs,locale.rs,collator.rs,number_fmt.rs,plural.rs}`
前置依赖: `028`, `039`

## 一、背景与动机

针对原规划中 ICU4X 2.x 依赖与特性设计的两项隐患：① `RelativeTimeFormat`/`DisplayNames`/`DurationFormat`/`NumberFormat` v3 在 ICU4X 2.x 中需要 **`icu_experimental`**，而外部 `.postcard` Blob 数据加载需要 **`icu_provider_blob`**（+ `icu/serde`）；② `intl-compiled-data` 与 `intl-external-data` 必须可叠加（additive）而非互斥，否则 `--all-features` 编译必定崩溃。同时单线程 `rejs_intl` 严禁携带 `clippy.toml` 同步原语豁免，并全面补齐 `compat_matrix.nt` 所列 `Locale`/`NumberFormat v3`/`PluralRules` 新特性。

## 二、核心设计与规范要求

1. **ICU4X 2.x 真实组件边界与叠加数据架构（`Cargo.toml`, `lib.rs`）**：
   - 使用 **`cargo add -p rejs_intl`** 按需接入 `icu`（2.x）、**`icu_experimental`** 与 **`icu_provider_blob`**；**删除多余 `crate/rejs_intl/clippy.toml`**。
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
- `../git/brimstone/icu/`
- `../git/quickjs/intl/`

## 四、验收标准与执行命令

1. 验证 `crate/rejs_intl/clippy.toml` 不存在，且同时开启 `--features intl-compiled-data,intl-external-data` 与单独开启分别编译通过。
2. 单元测试覆盖：`Intl.Locale("zh-Hans-CN").{firstDayOfWeek,variants}`、`Collator` 拼音排序、`NumberFormat` v3（`"12345678901234567890.123"` 字符串精确格式、`roundingIncrement`、`useGrouping: "min2"`、`signDisplay: "negative"`）、`PluralRules` `compact` 与 `supportedLocalesOf`。
3. `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
