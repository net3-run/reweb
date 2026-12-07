# 004 实现 ECMA 数字解析格式化与 SIMD 字符串原语

目标包: `rejs_core`
目标文件: `crate/rejs_core/src/{num.rs,simd.rs}`
前置依赖: `002`

## 一、背景与动机

ECMA-262 数字转换与字符串字节操作是 JSON、算术输出与词法分析核心热点。结合 `./skill/rust.md` 与 `../git/brimstone` 的选型经验证明：`zmij`/`ryu-js` + `itoa`、`xsum`（精准 IEEE-754 无损求和 `Math.sumPrecise`）与 `half`（`f16`）可零妥协满足 ES2026 标准，而 `f64_to_radix_str(radix=2)` 对 `(-Number.MIN_VALUE).toString(2)` 需要 1077 字节输出缓冲，必须彻底杜绝固定 128B 溢出风险。

## 二、核心设计与规范要求

1. `num.rs` 实现完整 ECMA-262 数值转换原语：
   - `f64_to_ecma_str(val: f64, buf: &mut [u8; 32]) -> &str`：严格按 ECMA-262 `Number::toString(x, 10)` 格式化（`NaN`/`Infinity`/`-0.0 -> "0"`、`i32`/`i64` 走 `itoa`；`f64` 以 `zmij` 取最短往返十进制数字串与指数，再按规范的 `k`/`n` 规则排版：定点阈值 `1e-6 <= |x| < 1e21`、指数不带前导 `+` 与前导零）。
   - `f64_to_radix_str(val: f64, radix: u8, buf: &mut [u8; 1152]) -> &str`：支持 `2..=36` 进制完整精度输出（1152B 缓冲足以安全容纳 `(-Number.MIN_VALUE).toString(2)` 的 1077 字节，严禁截断溢出）；**直接移植 V8 `DoubleToRadixStringView` 的 `delta` 半 ULP 精度截断 + 舍入进位回溯算法**，保证与 V8 逐字节一致（非 2 的幂进制展开不终止，规范允许实现自定义位数，必须对齐 V8）。
   - 拆分手写 DFA 解析三入口：`to_number_str`（仅前导/尾随 ECMA Unicode 空白 + `0x`/`0b`/`0o` 或十进制/科学计数法/`Infinity`，不允许尾部垃圾）、`parse_float_ecma`（支持前导 Unicode 空白 `\u{00A0}`/`\u{FEFF}`/`\u{3000}` 与有效十进制前缀截断，`0x10 -> 0.0`）、`parse_int_ecma(buf, radix)`，十进制串先校验语法后再经 Eisel-Lemire/精确大整数回退防止双重舍入误差；禁止任何裸 ASCII 空白误判，显式支持 Latin1 与 UTF-16 两套无歧义输入入口。
   - `to_int32(f64) -> i32`、`to_uint32(f64) -> u32`、`to_integer_or_infinity(f64) -> f64`、`js_fmod(a: f64, b: f64) -> f64`。**不封装、不二次导出 `xsum`/`half`**（`skill/rust.md` 禁止二次导出）：`Math.sumPrecise` 由 `rejs_builtin` 直接依赖 `xsum::XsumAuto`（`026`），`Float16Array` 由 `rejs_object` 直接依赖 `half::f16`（`011`）。
2. `simd.rs` 实现零拷贝 SIMD 字符串原语（所有函数名与参数名严禁英文复数，用 `buf`/`slice` 代替 `bytes`）：
   - `is_ascii(buf: &[u8]) -> bool`（`fearless_simd` 高位掩码检测）。
   - `latin1_to_utf8_len` / `latin1_to_utf8`（纯 ASCII 整块拷贝，含 `>= 0x80` 按需双字节展开）。
   - `utf16_eq_latin1(left: &[u16], right: &[u8]) -> bool`、`utf16_find_char(hay: &[u16], needle: u16) -> Option<usize>`、`find_byte(hay: &[u8], needle: u8) -> Option<usize>`（`memchr`）。
   - `utf8_to_latin1_or_utf16` 单次扫描探测并输出最小编码布局。

## 三、相对参考路径

- `./crate/rejs_core/src/`
- `./skill/rust.md`
- `../git/v8/src/numbers/conversions.cc`（`DoubleToStringView`/`DoubleToRadixStringView`/`StringToDouble`：对照 `f64_to_ecma_str`/`f64_to_radix_str` 与十进制解析）
- `../git/v8/src/numbers/conversions.h`（`kDoubleToRadixMaxChars` 缓冲上限与转换器接口）
- `../git/v8/src/numbers/integer-literal.h`（`IntegerValue` 三态：Smi/Double/BigInt 字面量取值）
- `../git/v8/src/builtins/number.tq`（`Number.prototype.toString/toFixed/toExponential/toPrecision` 规范算法）
- `../git/v8/src/builtins/builtins-number.cc`（`Number.prototype.toString` 进制分派）
- `../git/v8/src/objects/number-string-cache.cc`（数值到字符串缓存：`toString` 热路径加速参照）
- `../git/v8/src/strings/char-predicates.h`（`IsWhiteSpace`/`IsLineTerminator`/`IsDecimalDigit`：对照解析入口的空白判定）
- `../git/v8/src/strings/unicode-decoder.cc`（UTF-8 解码状态机与非法序列替换：对照 `utf8_to_latin1_or_utf16`）
- `../git/v8/src/objects/string.cc`（`String::WriteToFlat` 单/双字节平铺拷贝：对照 `latin1_to_utf8*`）
- `../git/v8/src/objects/simd-search.cc`（SIMD 子串搜索的向量化扫描框架：对照 `simd.rs` 原语）
- `../git/brimstone/src/js/common/numeric.rs`
- `../git/brimstone/src/js/runtime/intrinsics/math_object.rs`
- `../git/quickjs/dtoa.c`

## 四、验收标准与执行命令

1. 使用 `cargo add -p rejs_core zmij itoa memchr fearless_simd` 与 `cargo add -D -p rejs_core ryu-js` 添加依赖（`ryu-js` 为 ECMAScript compliant 实现，仅作 dev-dependency 差分预言机，不进入运行时依赖图）。
2. 单元测试覆盖：`(f64::MAX).toString(2)`（1024 位）与 `(-f64::from_bits(1)).toString(2)`（1077 字节 `-0.000...1`）不溢出、随机 `f64` × `radix 2..=36` 与 V8 `DoubleToRadixStringView` 算法移植逐字节一致、`f64_to_ecma_str` 与 `ryu-js` 全域差分一致、`parseFloat("0x10") == 0.0` vs `to_number_str("-0x10").is_nan()`、Unicode 空白（`\u{00A0}`/`\u{FEFF}`/`\u{3000}`）、双舍入敏感边界十进制数、以及各类非对齐长度 SIMD 校验。
3. 运行 `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
