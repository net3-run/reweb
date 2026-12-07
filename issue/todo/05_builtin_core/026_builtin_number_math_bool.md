# 026 实现 Number、Math、Boolean、Error 与 URI 编解码

目标包: `rejs_builtin`
目标文件: `crate/rejs_builtin/src/{number.rs,math.rs,bool.rs,error_obj.rs,uri.rs}`
前置依赖: `004`, `021`

## 一、背景与动机

`Number` 多进制格式化直接依赖 `004` 的 1152B 安全缓冲；`Math.sumPrecise` 与 `Math.f16round` 分别由 `xsum` 与 `half` 实现精确 IEEE-754 语义；`Math.random` 使用 `fastrand::Rng` 实例（非静态锁）挂在 `Vm` 上兼顾速度与合规；`Error.isError`/`SuppressedError` 与 URI 状态机共同构成核心基础包。

## 二、核心设计与规范要求

1. **`Number` 与 `Boolean`（`number.rs`, `bool.rs`）**：
   - `Number` 常量与静态方法：`MAX_VALUE`/`MIN_VALUE`/`NaN`/`POSITIVE_INFINITY`/`NEGATIVE_INFINITY`/`MAX_SAFE_INTEGER`/`MIN_SAFE_INTEGER`/`EPSILON`、`isFinite`/`isInteger`/`isNaN`/`isSafeInteger`；**`Number.parseInt === globalThis.parseInt`** 与 **`Number.parseFloat === globalThis.parseFloat`** 严格同一引用！
   - `Number.prototype`：`toString(radix)`（调用 `004` `f64_to_radix_str` 完整支持 2..=36 进制浮点格式化）、`toFixed`、`toExponential`、`toPrecision`、`valueOf`、`toLocaleString`（支持 `IntlHookTable` 扩展）。
   - `Boolean` 与 `Boolean.prototype` 装箱与 `toString`/`valueOf`。
2. **`Math`（`math.rs`）**：
   - 完整常数与 ES2015+ 函数（`abs`/`acos`..`trunc`/`imul`/`clz32`/`fround`/`hypot`）。
   - ES2025 **`Math.f16round(x)`**（直接复用 `rejs_core` 导出的 `half::f16` 精确转换）与 ES2026 **`Math.sumPrecise(iterable)`**（调用 **`xsum::XsumAuto`** 确保无误差 IEEE-754 求和：`Math.sumPrecise([]) === -0`、`+0` 与 `-0` 符号保留，且遇非数字元素按规范调用 **`IteratorClose`**！）。
   - `Math.random()`：使用无锁的 **`fastrand::Rng`** 挂载于单线程 `Vm`（支持按种子或 OS 熵初始化）。
3. **`Error` 家族（`error_obj.rs`）**：
   - `Error`、`TypeError`、`RangeError`、`ReferenceError`、`SyntaxError`、`URIError`、`EvalError`、`AggregateError`（`{ cause }`）及 **`SuppressedError(error, suppressed, message)`**；**`Error.isError(arg)`** 跨 Realm 校验内部 `ErrorData` 槽（`Proxy` 返回 `false`）；懒 `.stack` 与 `Error.captureStackTrace`（`021`）。
4. **URI 编解码与全局解析函数（`uri.rs`）**：
   - 128-bit 位掩码手写 UTF-8/percent 状态机：`encodeURI`/`decodeURI`/`encodeURIComponent`/`decodeURIComponent`/`isNaN`/`isFinite`/`parseInt`/`parseFloat`。

## 三、相对参考路径

- `./crate/rejs_builtin/src/`
- `./skill/rust.md`
- `../git/brimstone/src/js/runtime/intrinsics/{math_object.rs,number_prototype.rs}`

## 四、验收标准与执行命令

1. 通过 `cargo add -p rejs_builtin fastrand xsum half` 补全对应依赖。
2. 单元测试覆盖：`(-Number.MIN_VALUE).toString(2)`、`Number.parseInt === parseInt`、`Math.sumPrecise([]) === -0`、`Math.sumPrecise([1e20, 0.1, -1e20]) === 0.1`、非数字中止触发 `IteratorClose`、`Math.f16round` 边界、`Error.isError`、`SuppressedError` 与 `URIError`。
3. 运行 `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
