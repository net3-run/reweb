# 004 实现 ECMA 数字解析格式化及 SIMD 字符串原语

目标包: `rejs_core`
目标文件: `crate/rejs_core/src/{num.rs,simd.rs}`
前置依赖: `002`

## 一、背景与动机

ECMA-262 的数字转字符串（`Number::toString`）和字符串转数字（`parseFloat`/`parseInt`/词法数字/ToNumber）是 JSON 序列化、数值密集基准和词法扫描的核心瓶颈。QuickJS 内置千行 `dtoa.c`，而我们遵循 `./skill/rust.md` 规范使用高速短浮点格式化库 `zmij` 与整数格式化库 `itoa`，配合手写精确状态机处理全部 ECMA-262 边界；同时用 `fearless_simd` 与 `memchr` 封装 Latin1/UTF-16 底层热点函数。

## 二、核心设计与规范要求

1. `num.rs` 实现完整的 ECMA-262 数字转换原语：
   - `f64_to_ecma_str(val: f64, buf: &mut [u8; 32]) -> &str`：严格实现 ECMA-262 `Number::toString(x, 10)` 规范——处理 `NaN`/`Infinity`/`-Infinity`/`-0.0`（输出 `"0"`）、快速路径 `i32`/`i64` 走 `itoa`、`f64` 尾数生成走 `zmij::Buffer` 后按 ECMA-262 指数阈值（`-6 <= n <= 21` 定点，其余科学计数法）零堆分配输出。
   - `f64_to_radix_str(val: f64, radix: u8, buf: &mut [u8; 128]) -> &str`：支持 `2..=36` 进制转换。
   - `str_to_ecma_f64(bytes: &[u8]) -> f64` 与 `parse_int_ecma(bytes: &[u8], radix: i32) -> f64`：手写确定性有限状态机（DFA）处理前导/尾随空白、正负号、`0x`/`0X`/`0b`/`0o` 前缀、`Infinity`、十进制高精度解析与四舍五入（避免退化到 `str::parse` 导致不兼容 `Infinity`/`0b`/`_`/前导 `+` 等 ECMA 语义）。
   - `to_int32(f64) -> i32`、`to_uint32(f64) -> u32`、`to_integer_or_infinity(f64) -> f64`、`js_fmod(a: f64, b: f64) -> f64`。
2. `simd.rs` 实现零拷贝 SIMD 字符串底层操作（供 `rejs_object`、`rejs_parse`、`rejs_builtin` 复用）：
   - `is_ascii(bytes: &[u8]) -> bool`（`fearless_simd` 高位掩码批量检测）。
   - `latin1_to_utf8_len` / `latin1_to_utf8`（ASCII 整块 `memcpy`，含 `>= 0x80` 字节才展开两字节）。
   - `utf16_eq_latin1(a: &[u16], b: &[u8]) -> bool`、`utf16_find_char(hay: &[u16], needle: u16) -> Option<usize>`、`bytes_find_byte(hay: &[u8], needle: u8) -> Option<usize>`（`memchr`）。
   - `utf8_to_latin1_or_utf16` 单次扫描探测输出缓冲区，纯 Latin1 文本直接压缩存储为 1 字节/字符，内存减半。

## 三、相对参考路径

- `./crate/rejs_core/src/`
- `./skill/rust.md`
- `../git/quickjs/dtoa.c`
- `../git/quickjs/cutils.c`

## 四、验收标准与执行命令

1. 使用 `cargo add -p rejs_core zmij itoa memchr fearless_simd` 添加依赖。
2. 单元测试覆盖：ECMA-262 边界数值格式化（`1e20` -> `"100000000000000000000"`、`1e21` -> `"1e+21"`、`1e-6` -> `"0.000001"`、`1e-7` -> `"1e-7"`、`-0.0` -> `"0"`、`Number.MAX_SAFE_INTEGER`、`Number.MIN_VALUE`）、`parseInt("0x10", 0)`、`parseFloat("1.23e-4xyz")`、ASCII/Latin1/UTF-16 各种对齐与非对齐长度 SIMD 校验。
3. 运行 `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
