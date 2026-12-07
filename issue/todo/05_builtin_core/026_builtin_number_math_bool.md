# 026 实现 Number、Math、Boolean、Error 与 URI 编解码

目标包: `rejs_builtin`
目标文件: `crate/rejs_builtin/src/{number.rs,math.rs,bool.rs,error_obj.rs,uri.rs}`
前置依赖: `004`, `021`

## 一、背景与动机

`Number` 格式化依赖 `rejs_core::num`（`zmij`/`itoa`），而 ES2025/ES2026 新增了 3 浏览器共同支持的 `Math.f16round`、`Math.sumPrecise`、`Error.isError` 与 `SuppressedError`。本单用统一极简的表驱动状态机完成这批基础构造器与全局函数，零额外依赖。

## 二、核心设计与规范要求

1. **`Number` 与 `Boolean`（`number.rs`, `bool.rs`）**：
   - `Number` 常量与静态方法：`MAX_VALUE`/`MIN_VALUE`/`NaN`/`POSITIVE_INFINITY`/`NEGATIVE_INFINITY`/`MAX_SAFE_INTEGER`/`MIN_SAFE_INTEGER`/`EPSILON`、`isFinite`/`isInteger`/`isNaN`/`isSafeInteger`/`parseInt`/`parseFloat`。
   - `Number.prototype`：`toString(radix)`、`toFixed`、`toExponential`、`toPrecision`、`valueOf`、`toLocaleString`。
   - `Boolean` 与 `Boolean.prototype` 装箱与 `toString`/`valueOf`。
2. **`Math`（`math.rs`）**：
   - 完整常数与 ES2015+ 数学函数（`abs`/`acos`/`acosh`/`asin`/`asinh`/`atan`/`atanh`/`atan2`/`cbrt`/`ceil`/`clz32`/`cos`/`cosh`/`exp`/`expm1`/`floor`/`fround`/`hypot`/`imul`/`log`/`log1p`/`log10`/`log2`/`max`/`min`/`pow`/`round`/`sign`/`sin`/`sinh`/`sqrt`/`tan`/`tanh`/`trunc`）。
   - ES2025 **`Math.f16round(x)`**（IEEE-754 binary16 round-to-nearest-even 精确舍入）与 ES2026 **`Math.sumPrecise(iterable)`**（使用 Shewchuk 无误差自适应浮点累加或双倍精度补偿算法避免大数吃小数误差）。
   - `Math.random()`：使用无状态锁的快速 `xoshiro128++` 伪随机数生成器（可按需以 OS 熵初始化）。
3. **`Error` 家族（`error_obj.rs`）**：
   - `Error`、`TypeError`、`RangeError`、`ReferenceError`、`SyntaxError`、`URIError`、`EvalError`、`AggregateError`（支持 `{ cause }` `options`）及 ES2026 **`SuppressedError(error, suppressed, message)`**。
   - ES2026 **`Error.isError(arg)`**：基于内部 `ErrorData` 插槽的跨 Realm 精确判断（`Proxy` 返回 `false`，结构化错误返回 `true`）。
   - 接入 `rejs_vm::stack` 懒构造 `.stack` 访问器属性与 `Error.captureStackTrace`。
4. **URI 编解码（`uri.rs`）**：
   - 用编译期 128-bit 位掩码表实现手写单遍 UTF-8/percent-encoding 状态机：`encodeURI`、`decodeURI`、`encodeURIComponent`、`decodeURIComponent`、`isNaN`、`isFinite`、`parseInt`、`parseFloat`，严格校验非法 `%` 序列与孤立代理对抛 `URIError`。

## 三、相对参考路径

- `./crate/rejs_builtin/src/`
- `./skill/rust.md`
- `../git/quickjs/quickjs.c`
- `../git/hermes/lib/VM/JSLib/`

## 四、验收标准与执行命令

1. 单元测试覆盖：`Math.sumPrecise([1e20, 0.1, -1e20]) === 0.1`、`Math.f16round` 次正规数/溢出/舍入边界、`Error.isError` 跨 Realm 与 `Proxy` 区分、`SuppressedError` 构造、`decodeURIComponent("%E0%A4%A")` 抛 `URIError`。
2. 运行 `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
