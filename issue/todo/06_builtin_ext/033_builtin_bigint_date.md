# 033 实现 SmallBigInt / 多精度 BigInt 与 Date 解析

目标包: `rejs_builtin`
目标文件: `crate/rejs_builtin/src/{bigint.rs,date.rs}`
前置依赖: `004`, `020`

## 一、背景与动机

`BigInt` 是 64 位整数时间戳、加密、ID 计算和 `BigInt64Array` 的必备基础；日常 JS 中的绝大多数 `BigInt` 值都在 48 位有符号整数以内。因此 `rejs` 在 `Value::SmallBigInt` 中直接内联 48-bit 有符号整数（零堆分配），仅超大整数才进入 `HeapBigInt` 多精度 limb 切片。`Date` 则依托手写 ISO-8601/RFC-2822 DFA 解析器与 `jiff`/OS 本地时区偏移提供完整兼容。

## 二、核心设计与规范要求

1. **手写高精度 `BigInt`（`bigint.rs`）**：
   - **双层存储**：`[-2^47, 2^47 - 1]` 驻留于 `Value` 立即数（四则运算无分配快路径，溢出时无缝升级为 `GcPtr<JsBigInt>`）；`JsBigInt` 存储 `sign: bool` 与 `limb_li: [u64]`（64-bit limbs 小端序）。
   - 手写算术核：加减、Karatsuba/学校乘法、Knuth D 除法与取余、`pow`（快速幂）、按位运算（模拟二进制补码语义，处理负数补码符号扩展）、比较、`asIntN` / `asUintN`、以及 2..=36 进制格式化与字符串解析（不依赖外部 `num-bigint`）。
   - 接入 `rejs_vm` 算术指令：`+`/`-`/`*`/`/`/`%`/`**`/位运算/`==`/`<`（含 `BigInt` 与 `Number` 混合比较与 `===` 不混用及禁止与 `Number` 混算抛 `TypeError`）。
2. **`Date` 内建对象（`date.rs`）**：
   - 基于毫秒时间戳 `f64`（ECMA-262 TimeClip `[-8.64e15, 8.64e15]`）。
   - 全套 `Date.now` / `Date.parse` / `Date.UTC` 及 `Date.prototype.{get,set}{,UTC}*`、`toISOString`、`toJSON`、`toUTCString`、`toDateString`、`toTimeString`、`[Symbol.toPrimitive]`。
   - **手写 `Date.parse` DFA**：支持标准扩展 ISO-8601（`YYYY-MM-DDTHH:mm:ss.sssZ`、`±HH:mm` 与扩展年 `±YYYYYY`）及传统 RFC-2822 网页日期格式。
   - 本地时区偏移通过 `jiff` 或系统局部时区查询（与独立可选的 `rejs_temporal` / `rejs_intl` 解耦）。

## 三、相对参考路径

- `./crate/rejs_builtin/src/`
- `./skill/rust.md`
- `../git/quickjs/libbf.c`
- `../git/quickjs/quickjs.c`

## 四、验收标准与执行命令

1. 单元测试覆盖：`SmallBigInt` 跨越 `±2^47` 边界无缝升降级、超大 2048-bit `BigInt` 乘除幂模与负数位运算（`-1n << 65n`、`-5n & 3n`）、`Date.parse` 各种 ISO-8601 与闰年边界、`TimeClip` 溢出产生 `Invalid Date`（`NaN`）。
2. 运行 `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
