# 057 基于 ICU4X 实现 Intl.Locale、Collator、NumberFormat 与 PluralRules

目标包: `rejs_intl`
目标文件: `crate/rejs_intl/{Cargo.toml,clippy.toml}`, `crate/rejs_intl/src/{lib.rs,error.rs,locale.rs,collator.rs,number_fmt.rs,plural.rs}`
前置依赖: `028`, `039`

## 一、背景与动机

传统引擎依赖庞大 C++ ICU4C（体积动辄 20+ MB）。Unicode 官方纯 Rust 国际化库 **`icu`（ICU4X 2.x）** 采用按组件裁剪与零拷贝序列化数据模型，体积可压缩至传统方案的一小部分且无任何 C++ 依赖。本单为 `rejs_intl` 设计双数据子特性（`intl-compiled-data` 零配置内置数据 vs `intl-external-data` 运行时加载外部数据 Blob），并实现 `Intl` 基础语言标签与格式化核心。

## 二、核心设计与规范要求

1. **模块化 ICU4X 依赖与数据裁剪（`Cargo.toml`）**：
   - 通过 `cargo add -p rejs_intl icu` 添加必要组件，声明子特性 `intl-compiled-data`（默认随 `intl` 开启）与 `intl-external-data`（允许浏览器宿主从资源包统一加载单一 `.postcard` 数据 Blob，多标签页零重复占用内存）。
2. **`Intl.Locale` 与全局辅助函数（`locale.rs`）**：
   - 实现 `Intl.getCanonicalLocales(locales)` 与 `Intl.supportedValuesOf(key)`（`"calendar"`, `"collation"`, `"currency"`, `"numberingSystem"`, `"timeZone"`, `"unit"`）。
   - 实现 `Intl.Locale(tag, options?)`：`maximize()`/`minimize()`、基础属性与三大浏览器已通过 Baseline 的 `Intl.Locale` Info 扩展访问器/方法（`getCalendars`/`getCollations`/`getHourCycles`/`getNumberingSystems`/`getTimeZones`/`getTextInfo`/`getWeekInfo`）。
3. **`Intl.Collator`（`collator.rs`）**：
   - 接入 `icu::collator`，支持 `usage` (`sort`/`search`)、`sensitivity` (`base`/`accent`/`case`/`variant`)、`numeric`、`caseFirst`、`ignorePunctuation`、`compare(a, b)` 与 `resolvedOptions()`。
   - 联动 `String.prototype.localeCompare`：开启 `intl` 时挂载升级为遵守 `locales`/`options` 的实现。
4. **`Intl.NumberFormat` 与 `Intl.PluralRules`（`number_fmt.rs`, `plural.rs`）**：
   - `NumberFormat`：支持 `decimal`/`currency`/`percent`/`unit`、`notation` (`standard`/`scientific`/`engineering`/`compact`)、`signDisplay`、`roundingMode`、`format`/`formatToParts`/`formatRange`/`formatRangeToParts`（支持 `BigInt`）。
   - `PluralRules`：支持 `cardinal`/`ordinal`、`select`/`selectRange`/`resolvedOptions`。

## 三、相对参考路径

- `./crate/rejs_intl/src/`
- `./skill/rust.md`
- `../git/quickjs/intl/`

## 四、验收标准与执行命令

1. 单元测试验证：`Intl.Locale("zh-Hans-CN").maximize()`、中文拼音/笔画排序 `Collator`、多币种与紧凑数字 `NumberFormat.formatToParts`、`PluralRules` 英文序数词与范围选择。
2. `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
