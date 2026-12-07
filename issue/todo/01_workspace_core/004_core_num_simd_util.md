# 004 实现 ECMA 数字解析格式化与 SIMD 字符串原语

目标包: `rejs_core`
目标文件: `crate/rejs_core/src/{num.rs,simd.rs}`
前置依赖: `002`

## 一、背景与动机

ECMA-262 数字转换与字符串字节操作是 JSON、算术输出与词法分析核心热点。结合 `./skill/rust.md` 与 `../git/brimstone` 的选型经验证明：`zmij`/`ryu-js` + `itoa`、`xsum`（精准 IEEE-754 无损求和 `Math.sumPrecise`）与 `half`（`f16`）可零妥协满足 ES2026 标准，而 `f64_to_radix_str(radix=2)` 对 `(-Number.MIN_VALUE).toString(2)` 需要 1077 字节输出缓冲，必须彻底杜绝固定 128B 溢出风险。

## 二、核心设计与规范要求

1. `num.rs` 实现完整 ECMA-262 数值转换原语：
   - `f64_to_ecma_str(val: f64, buf: &mut [u8; 32]) -> &str`：严格按 ECMA-262 `Number::toString(x, 10)` 格式化（`NaN`/`Infinity`/`-0.0 -> "0"`、`i32`/`i64` 走 `itoa`、`f64` 基于 `zmij` / `ryu-js` 做 ECMA-262 `.0` 去除、正指数 `+` 号与 `1e-6 <= |x| < 1e21` 定点阈值对齐）。
   - `f64_to_radix_str(val: f64, radix: u8, buf: &mut [u8; 1152]) -> &str`：支持 `2..=36` 进制完整精度输出（1152B 缓冲足以安全容纳 `(-Number.MIN_VALUE).toString(2)` 的 1077 字节，严禁截断溢出）。
   - 拆分手写 DFA 解析三入口：`to_number_str`（仅前导/尾随 ECMA Unicode 空白 + `0x`/`0b`/`0o` 或十进制/科学计数法/`Infinity`，不允许尾部垃圾）、`parse_float_ecma`（支持前导 Unicode 空白 `\u{00A0}`/`\u{FEFF}`/`\u{3000}` 与有效十进制前缀截断，`0x10 -> 0.0`）、`parse_int_ecma(buf, radix)`，十进制串先校验语法后再经 Eisel-Lemire/精确大整数回退防止双重舍入误差；禁止任何裸 ASCII 空白误判，显式支持 Latin1 与 UTF-16 两套无歧义输入入口。
   - `to_int32(f64) -> i32`、`to_uint32(f64) -> u32`、`to_integer_or_infinity(f64) -> f64`、`js_fmod(a: f64, b: f64) -> f64`；封装导出 `xsum::XsumAuto` 与 `half::f16` 供上层 `Math.sumPrecise`/`Float16Array` 复用。
2. `simd.rs` 实现零拷贝 SIMD 字符串原语（所有函数名与参数名严禁英文复数，用 `buf`/`slice` 代替 `bytes`）：
   - `is_ascii(buf: &[u8]) -> bool`（`fearless_simd` 高位掩码检测）。
   - `latin1_to_utf8_len` / `latin1_to_utf8`（纯 ASCII 整块拷贝，含 `>= 0x80` 按需双字节展开）。
   - `utf16_eq_latin1(left: &[u16], right: &[u8]) -> bool`、`utf16_find_char(hay: &[u16], needle: u16) -> Option<usize>`、`find_byte(hay: &[u8], needle: u8) -> Option<usize>`（`memchr`）。
   - `utf8_to_latin1_or_utf16` 单次扫描探测并输出最小编码布局。

## 三、相对参考路径

- `./crate/rejs_core/src/`
- `./skill/rust.md`
- `../git/brimstone/src/js/common/numeric.rs`
- `../git/brimstone/src/js/runtime/intrinsics/math_object.rs`
- `../git/quickjs/dtoa.c`

## 四、验收标准与执行命令

1. 使用 `cargo add -p rejs_core zmij ryu-js itoa xsum half memchr fearless_simd` 添加依赖。
2. 单元测试覆盖：`(f64::MAX).toString(2)`（1024 位）与 `(-f64::from_bits(1)).toString(2)`（1077 字节 `-0.000...1`）不溢出、`parseFloat("0x10") == 0.0` vs `to_number_str("-0x10").is_nan()`、Unicode 空白（`\u{00A0}`/`\u{FEFF}`/`\u{3000}`）、双舍入敏感边界十进制数、以及各类非对齐长度 SIMD 校验。
3. 运行 `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
