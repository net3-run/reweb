# 055 基于 temporal_rs 实现 Temporal.Now、Instant、Duration 与 Plain 类型

目标包: `rejs_temporal`
目标文件: `crate/rejs_temporal/{Cargo.toml,clippy.toml}`, `crate/rejs_temporal/src/{lib.rs,error.rs,now.rs,instant.rs,duration.rs,plain.rs}`
前置依赖: `033`, `039`

## 一、背景与动机

TC39 Temporal 已进入 Stage 4 并在三大浏览器推进落地，是解决 `Date` 可变性、夏令时与历法缺陷的现代标准。V8（Chromium）与 Boa 均已采用纯 Rust 的 `temporal_rs`（基于 ICU4X 日历与零拷贝 IANA TZDB）。`rejs` 作为原生 Rust 引擎，直接接入 `temporal_rs` 甚至可跳过 V8 的 Diplomat C++/Rust FFI 胶水开销，并以 `../git/quickjs/temporal/` 对照 JS API 绑定与错误细节。

## 二、核心设计与规范要求

1. **包依赖与单线程隔离（`Cargo.toml`, `clippy.toml`）**：
   - 使用 `cargo add -p rejs_temporal temporal_rs` 添加依赖；`clippy.toml` 豁免底层库内部同步项，严格保留 6 条 `std` HashMap/Set 禁用项。
   - 定义轻量化宿主体 `TemporalHostProvider` 适配 `Vm` 系统时钟与局部时区。
2. **`Temporal.Now` 与 `Instant`（`now.rs`, `instant.rs`）**：
   - `Temporal.Now.{instant,timeZoneId,zonedDateTimeISO,plainDateISO,plainTimeISO,plainDateTimeISO}`。
   - `Temporal.Instant`（纳秒级精确 `i128` 封装，`from`/`fromEpochMilliseconds`/`fromEpochNanoseconds`/`compare`、`add`/`subtract`/`until`/`since`/`round`/`equals`/`toZonedDateTimeISO`/`toJSON`/`toString`）。
3. **`Temporal.Duration`（`duration.rs`）**：
   - 完整支持 10 个时间单位（`years..nanoseconds`）、`from`/`compare`、`with`/`negated`/`abs`/`add`/`subtract`/`round`/`total`/`toJSON`/`toString`，精确处理平衡（balancing）与相对基准 `relativeTo` 校验。
4. **全套 `Plain*` 不可变时间类型（`plain.rs`）**：
   - `Temporal.PlainDate`、`Temporal.PlainTime`、`Temporal.PlainDateTime`、`Temporal.PlainYearMonth`、`Temporal.PlainMonthDay`：统一通过紧凑的 GC 托管枚举或 `HostOpaque` payload 封装内部不可变 Rust 值，共享属性访问器（`calendarId`, `year`, `month`, `day`, `hour`...）与方法（`from`, `compare`, `with`, `add`, `subtract`, `until`, `since`, `round`, `equals`, `toPlain*`, `toZonedDateTime`, `toString`）。

## 三、相对参考路径

- `./crate/rejs_temporal/src/`
- `./skill/rust.md`
- `../git/quickjs/temporal/`

## 四、验收标准与执行命令

1. 单元测试校验：`Instant` 纳秒运算与溢界 `RangeError`、`Duration.round({ largestUnit: 'days', relativeTo })`、`PlainDate` ISO 与非公历（如 `chinese` / `islamic-civil`）增减、`PlainDateTime` RFC 9557 字符串解析与格式化。
2. `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
