# 055 基于 temporal_rs 实现 Temporal.Now、Instant、Duration 与 Plain 类型

目标包: `rejs_temporal`
目标文件: `crate/rejs_temporal/Cargo.toml`, `crate/rejs_temporal/src/{lib.rs,error.rs,now.rs,instant.rs,duration.rs,plain.rs}`
前置依赖: `033`, `039`

## 一、背景与动机

V8（Chrome）与 Boa 均已选用纯 Rust 的 `temporal_rs` 实现 TC39 Temporal，但注意两个关键工程细节：① 根 `clippy.toml` 仅约束本 crate 源码而不扫第三方包内部，**单线程绑定 `rejs_temporal` 严禁新建豁免锁/原子的 `clippy.toml`**；② Nursery GC 不执行 `Drop`，所有堆分配的 Temporal 对象内部不得持有泄漏的堆外 `String`/`Vec`（`!needs_drop::<T>()` 静态保证），并且必须补齐 `epochMilliseconds`/`sign`/`blank`/`withPlainTime`/`withCalendar`/`era*`/`weekOfYear`/`valueOf()` 抛 `TypeError`/`toLocaleString()`（无 `intl` 时回退 `toString()`）。

## 二、核心设计与规范要求

1. **纯净无锁依赖与宿主时钟/TZDB 提供者（`Cargo.toml`, `now.rs`）**：
   - 使用 **`cargo add -p rejs_temporal temporal_rs --no-default-features --features compiled_data,sys`** 与 `timezone_provider`；预留可选特性 **`temporal-fs-tzdb`**（借助 `timezone_provider::FsTzdbProvider` 加载外部 TZDB）。
   - 严禁创建 `crate/rejs_temporal/clippy.toml`（与 `001r1` 对齐）；`TemporalHostProvider` 通过可注入纯函数指针钩子提供毫秒/纳秒时钟与时区覆盖。
   - **GC `needs_drop == false` 铁律**：所有 Temporal 堆细胞内时区/日历标识统一存 **`AtomId`** 或纯值枚举（`!needs_drop::<JsTemporalCell>()`），防止 Nursery Bump 复位泄漏堆外字符串！
2. **`Temporal.Now` 与 `Instant`（`now.rs`, `instant.rs`）**：
   - `Now.{instant,timeZoneId,zonedDateTimeISO,plainDateISO,plainTimeISO,plainDateTimeISO}`。
   - `Instant`：属性 **`epochMilliseconds`**、**`epochNanoseconds`**；方法 `from`/`fromEpochMilliseconds`/`fromEpochNanoseconds`/`compare`、`add`/`subtract`/`until`/`since`/`round`/`equals`/`toZonedDateTimeISO`/`toJSON`/`toString`/**`toLocaleString`**/**`valueOf()`（严格抛 `TypeError`！）**。
3. **`Temporal.Duration`（`duration.rs`）**：
   - 10 单位字段、**`sign`**、**`blank`**、`from`/`compare`、`with`/`negated`/`abs`/`add`/`subtract`/`round`/`total`/`toJSON`/`toString`/**`toLocaleString`**/**`valueOf()`（抛 `TypeError`）**。
4. **全套 `Plain*` 不可变类型（`plain.rs`）**：
   - `PlainDate`、`PlainTime`、`PlainDateTime`、`PlainYearMonth`、`PlainMonthDay`：补齐全部 getter（含 **`era`**、**`eraYear`**、**`weekOfYear`**、**`yearOfWeek`**、`daysInWeek`/`daysInMonth`/`daysInYear`/`monthsInYear`/`inLeapYear`）、**`withPlainTime`**（`PlainDate`/`PlainDateTime`）、**`withCalendar`**、`toJSON`、`valueOf()` 抛 `TypeError`，以及 **`toLocaleString()`**（经 `IntlHookTable` 委托格式化，当 `!intl` 特性未启用时按规范回退 `toString()`）。

## 三、相对参考路径

- `./crate/rejs_temporal/src/`
- `./skill/rust.md`
- `./issue/compat_matrix.nt`
- `../git/quickjs/temporal/`

## 四、验收标准与执行命令

1. 验证 `crate/rejs_temporal/clippy.toml` 不存在且编译期断言 `!needs_drop::<JsTemporalCell>()` 通过。
2. 单元测试覆盖：`Instant.epochMilliseconds`/`epochNanoseconds`、`Duration.{sign,blank}`、全部 8 类 `.valueOf()` 抛 `TypeError`、无 `intl` 时 `.toLocaleString() === .toString()`、`era`/`weekOfYear`/`withPlainTime`/`withCalendar` 与非公历增减。
3. `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
