# 056 实现 Temporal.ZonedDateTime、toTemporalInstant 与 TemporalHookTable

目标包: `rejs_temporal`
目标文件: `crate/rejs_temporal/src/{zoned.rs,install.rs}`, `crate/rejs_temporal/tests/temporal_api.rs`
前置依赖: `055`

## 一、背景与动机

`Temporal.ZonedDateTime`（结合精确纳秒时刻、IANA 时区规则与日历系统）以及 `Date.prototype.toTemporalInstant()` 是现代时间栈核心。对照 [../../compat_matrix.nt](../../compat_matrix.nt)，还需补齐 `ZonedDateTime.prototype.getTimeZoneTransition` 与 `withPlainTime`，并通过 `rejs_vm` 中的 POD `TemporalRepr` + `TemporalHookTable` 与 `rejs_intl` 零互相依赖协同互操作（本单不修改 `rejs_capi`/`rejs`，避免 Wave 6 冲突）。

## 二、核心设计与规范要求

1. **`Temporal.ZonedDateTime`（`zoned.rs`）**：
   - `from`/`compare`/`epochMilliseconds`/`epochNanoseconds`/`timeZoneId`/`calendarId`/`offset`/`offsetNanoseconds`/`hoursInDay`/`startOfDay`。
   - **补全漏列三浏览器方法**：**`getTimeZoneTransition(directionParam)`**（查询下一/上一 DST 跳变点）、**`withPlainTime(plainTime?)`**、`toJSON`、**`toLocaleString`**（有 `intl` 走 `IntlHookTable` 否则回退 `toString`）、**`valueOf()`（抛 `TypeError`）**。
   - 完整 DST `disambiguation` 四态与 `offset` 四态、`with`/`withTimeZone`/`withCalendar`/`add`/`subtract`/`until`/`since`/`round`/`equals`/`toInstant`/`toPlain*`。
2. **`Date.prototype.toTemporalInstant()` 与无环 `install_temporal`（`install.rs`）**：
   - 导出 `pub fn install_temporal(vm: &mut Vm, realm: RealmId)`：挂载全局 `Temporal` 命名空间与 `Date.prototype.toTemporalInstant`，并向 `vm` 注册 **`TemporalHookTable`**（支持通过 POD `TemporalRepr` 供 `Intl.DateTimeFormat` / `Intl.DurationFormat` 无需依赖 `rejs_temporal` 即可格式化任意 Temporal 对象，且无论 `install_temporal` 与 `install_intl` 安装先后顺序如何均成立！）。
3. **集成测试（`tests/temporal_api.rs`）**：
   - 验证 DST 四态、`getTimeZoneTransition("next" | "previous")`、`withPlainTime`、非启用 `intl` 组合 (`T!I`) 下 `toLocaleString` 正常降级、`Date.prototype.toTemporalInstant` 与 `NaN` Date 抛 `RangeError`。

## 三、相对参考路径

- `./crate/rejs_temporal/src/`
- `./crate/rejs_temporal/tests/`
- `./skill/rust.md`
- `./issue/compat_matrix.nt`
- `../git/v8/src/objects/js-temporal-objects.cc`（`JSTemporalZonedDateTime`：时区/日历槽与转移查询）
- `../git/v8/src/objects/js-temporal-zoneinfo64.cc`（`getTimeZoneTransition` 所需的转移点查询）
- `../git/v8/src/objects/js-temporal-helpers.cc`（候选纪元纳秒消歧等纯函数算法）
- `../git/v8/src/builtins/builtins-temporal.cc`（`ZonedDateTime` 构造器与方法、`toLocaleString` 入口）
- `../git/v8/src/builtins/builtins-date.cc`（`Date` C++ 内建）
- `../git/v8/src/init/bootstrapper.cc`（`Temporal.ZonedDateTime` 与 `Date.prototype.toTemporalInstant` 的挂载）
- `../git/quickjs/temporal/`

## 四、验收标准与执行命令

1. 运行 `cargo test -p rejs_temporal` 与 `cargo test -p rejs_temporal --features temporal-fs-tzdb` 全绿通过。
2. `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
