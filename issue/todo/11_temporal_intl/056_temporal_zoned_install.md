# 056 实现 Temporal.ZonedDateTime、toTemporalInstant 与特性挂载

目标包: `rejs_temporal`, `rejs`, `rejs_capi`
目标文件: `crate/rejs_temporal/src/{zoned.rs,install.rs}`, `crate/rejs_temporal/tests/temporal_api.rs`
前置依赖: `055`

## 一、背景与动机

`Temporal.ZonedDateTime`（结合精确纳秒时刻、IANA 时区规则与日历系统）以及 `Date.prototype.toTemporalInstant()` 构成了完整的现代时间栈。本单完成 `ZonedDateTime` 绑定与可选特性 `temporal` 的一站式上下文注入。

## 二、核心设计与规范要求

1. **`Temporal.ZonedDateTime`（`zoned.rs`）**：
   - 支持 `from`（ISO + `[TimeZone][u-ca=...]` 扩展解析）、`compare`、`epochMilliseconds`/`epochNanoseconds`、`timeZoneId`/`calendarId`、`offset`/`offsetNanoseconds`、`hoursInDay`/`startOfDay`。
   - 完整实现 DST（夏令时）消歧策略（`disambiguation: "compatible" | "earlier" | "later" | "reject"`）与偏移冲突策略（`offset: "use" | "ignore" | "prefer" | "reject"`）。
   - 方法：`with`、`withTimeZone`、`withCalendar`、`add`/`subtract`、`until`/`since`、`round`、`equals`、`toInstant`/`toPlainDate`/`toPlainTime`/`toPlainDateTime`/`toString`。
2. **`Date.prototype.toTemporalInstant()` 与特性注册（`install.rs`）**：
   - 提供 `pub fn install_temporal(vm: &mut Vm, realm: RealmId)`：挂载全局 `Temporal` 命名空间对象（`[Symbol.toStringTag] = "Temporal"`）与所有构造器，并向 `Date.prototype` 补挂 `toTemporalInstant()`（`NaN` Date 抛 `RangeError`）。
   - 在 `rejs` 与 `rejs_capi` 中受 `#[cfg(feature = "temporal")]` 自动启用（默认开启）；关闭该特性时不编译 `temporal_rs` 与 IANA 时区数据。
3. **集成测试（`tests/temporal_api.rs`）**：
   - 验证夏令时春跳缺失小时与秋回重复小时的四种 `disambiguation` 行为、跨时区会议日历加减与 `Date.prototype.toTemporalInstant()` 互转。

## 三、相对参考路径

- `./crate/rejs_temporal/src/`
- `./rejs/src/`
- `./crate/rejs_capi/src/`
- `./skill/rust.md`
- `../git/quickjs/temporal/`

## 四、验收标准与执行命令

1. 运行 `cargo test -p rejs_temporal` 与 `cargo check -p rejs --no-default-features`（确认关闭 `temporal` 零残留）均通过。
2. `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
