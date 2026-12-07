# 033 实现 BigInt（绑定核心算术）与无重复 TZDB 的 Date 解析

目标包: `rejs_builtin`
目标文件: `crate/rejs_builtin/src/{bigint.rs,date.rs}`
前置依赖: `004`, `020`

## 一、背景与动机

`BigInt` 底层 `JsBigInt` 细胞与多精度四则/位运算核已下沉在 `010`（`rejs_object::bigint`），使 `rejs_vm` 指令与本单 JS API 薄绑定天然共享同一无环实现；同时针对 `jiff` 默认开启内置 TZDB 会与 `rejs_temporal`（`temporal_rs`）重复打包 ~800 KB IANA 时区数据库的冗余，本单强制关闭 `jiff` 默认内置数据仅用系统时区接口。

## 二、核心设计与规范要求

1. **`BigInt` 构造与原型方法（`bigint.rs`）**：
   - 直接调用 `rejs_object::bigint` 的 64-bit limb 算术核、`004` 多进制转换以及 `SmallBigInt`（`[-2^47, 2^47 - 1]`）归一编码：实现 `BigInt(value)` 转换（拒绝 `new BigInt()` 抛 `TypeError`）、`BigInt.asIntN`、`BigInt.asUintN`、`BigInt.prototype.{toString(radix), valueOf, toLocaleString}`（`toLocaleString` 预留 `IntlHookTable` 扩展）。
2. **`Date` 内建对象（`date.rs`）**：
   - 毫秒时间戳 `f64` 与 ECMA-262 `TimeClip`（`[-8.64e15, 8.64e15]`）、`Date.now`/`parse`/`UTC` 及全套 `Date.prototype.{get,set}{,UTC}*`/`toISOString`/`toJSON`/`toUTCString`/`toDateString`/`toTimeString`/`[Symbol.toPrimitive]`（`toLocale*` 留 `IntlHookTable` 扩展）。
   - **`Date.now()` 时钟源**：按 `rust.md` 用 `coarsetime::Clock::now_since_epoch().as_f64() * 1000.0` 取即时墙钟毫秒（不用缓存值 `recent_since_epoch()`，也不启动 `Updater` 线程，保证 JS 可观测时间单调推进）；`performance.now()` 类单调计时才用 `std::time::Instant`。
   - 手写 `Date.parse` DFA（完整 ISO-8601 + `±YYYYYY` + RFC-2822）。
   - 本地时区偏移：使用 `jiff`（**强制 `cargo add -p rejs_builtin jiff --no-default-features --features std,tz-system`**，绝不内嵌冗余 TZDB！）。

## 三、相对参考路径

- `./crate/rejs_builtin/src/`
- `./skill/rust.md`
- `../git/v8/src/builtins/builtins-bigint.tq`（`BigInt` 构造器、`asIntN`/`asUintN` 与 `toString`/`valueOf`/`toLocaleString`）
- `../git/v8/src/builtins/builtins-bigint.cc`（BigInt 相关 C++ 内建）
- `../git/v8/src/objects/bigint.cc`（`BigInt::AsIntN`/`AsUintN`/`ToString(radix)`）
- `../git/v8/src/bigint/tostring.cc`（任意进制字符串化算法）
- `../git/v8/src/bigint/fromstring.cc`（字符串解析为 limb 数组）
- `../git/v8/src/bigint/div-helpers-inl.h`（除法辅助）
- `../git/v8/src/date/date.cc`（`JSDate`：`TimeClip`、本地时区偏移缓存与各 `get/set` 实现）
- `../git/v8/src/date/dateparser.cc`（日期字符串解析状态机：ISO 8601 与回退格式）
- `../git/v8/src/date/dateparser-inl.h`（解析器的内联扫描辅助）
- `../git/v8/src/builtins/builtins-date.cc`（`Date` C++ 内建：`parse`/`UTC`/`toISOString`/`toJSON`）
- `../git/v8/src/objects/js-date-time-format.cc`（`toLocale*String` 的格式化入口）
- `../git/v8/src/objects/number-string-cache.cc`（数值到字符串缓存）
- `../git/quickjs/quickjs.c`
- `../git/hermes/lib/VM/JSLib/`

## 四、验收标准与执行命令

1. 通过 `cargo add -p rejs_builtin coarsetime` 添加依赖，并验证 `crate/rejs_builtin/Cargo.toml` 中 `jiff` 未启用 `tzdb-bundle-*` 特性。
2. 单元测试覆盖：`SmallBigInt` 越界无缝进出 `HeapBigInt`、2048-bit 除模/负数移位、`asIntN`/`asUintN`、`Date.parse` ISO/RFC-2822 与闰年边界、`TimeClip` 超限输出 `Invalid Date`。
3. 运行 `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
