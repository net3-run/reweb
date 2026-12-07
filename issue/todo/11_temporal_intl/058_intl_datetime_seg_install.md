# 058 实现 Intl.DateTimeFormat、Segmenter、DurationFormat 与特性挂载

目标包: `rejs_intl`, `rejs`, `rejs_capi`
目标文件: `crate/rejs_intl/src/{datetime_fmt.rs,list_rel_disp.rs,segmenter.rs,duration_fmt.rs,install.rs}`, `crate/rejs_intl/tests/intl_api.rs`
前置依赖: `057`

## 一、背景与动机

补全三大主流浏览器 Baseline 均已覆盖的全部其余 `Intl` 构造器（包含 2024–2025 年最新达标 Baseline 的 `Intl.Segmenter` 与 `Intl.DurationFormat`），并通过统一 `install_intl(&mut Vm, realm)` 在启用 `intl`（或 `full`/`browser`）特性时注入完整 ECMA-402 能力。

## 二、核心设计与规范要求

1. **`Intl.DateTimeFormat`（`datetime_fmt.rs`）**：
   - 支持 `dateStyle`/`timeStyle`、分字段选项（`year`..`fractionalSecondDigits`）、`timeZone`、`hourCycle`/`hour12`、`format`/`formatToParts`/`formatRange`/`formatRangeToParts`（同时支持 `Date` 时间戳与 `Temporal` Plain/Instant 对象格式化钩子）。
2. **`Intl.RelativeTimeFormat` / `ListFormat` / `DisplayNames`（`list_rel_disp.rs`）**：
   - `RelativeTimeFormat`：`format`/`formatToParts`（`auto`/`always` 数值格式）。
   - `ListFormat`：`conjunction`/`disjunction`/`unit`（`long`/`short`/`narrow`）及 `formatToParts`。
   - `DisplayNames`：`language`/`region`/`script`/`currency`/`calendar`/`dateTimeField` 本地化名称。
3. **ES2024/2025 Baseline 新增：`Intl.Segmenter` 与 `Intl.DurationFormat`（`segmenter.rs`, `duration_fmt.rs`）**：
   - `Segmenter`：接入 `icu::segmenter`（支持 `grapheme`/`word`/`sentence` 三种粒度，`segment(str)` 返回可迭代 `Segments` 与 `containing(index)`，正确处理复杂 Emoji 序列与中日文分词）。
   - `DurationFormat`：支持 `years..nanoseconds` 各单位 `long`/`short`/`narrow`/`numeric`/`2-digit`、`format`/`formatToParts`。
4. **特性注册与集成测试（`install.rs`, `tests/intl_api.rs`）**：
   - 提供 `pub fn install_intl(vm: &mut Vm, realm: RealmId)`，同时自动升级 `Date.prototype.toLocale*String`、`Number.prototype.toLocaleString` 与 `String.prototype.localeCompare` 委托至 `Intl` 实现；在 `rejs` 与 `rejs_capi` 中受 `#[cfg(feature = "intl")]` 门控。

## 三、相对参考路径

- `./crate/rejs_intl/src/`
- `./rejs/src/`
- `./crate/rejs_capi/src/`
- `./skill/rust.md`
- `../git/quickjs/intl/`

## 四、验收标准与执行命令

1. 运行 `cargo test -p rejs_intl`、`cargo check -p rejs --features full` 与 `cargo check -p rejs --no-default-features`（确认关闭 `intl` 无 ICU4X 依赖）。
2. `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
