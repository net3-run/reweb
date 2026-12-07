# 026 实现 Number、Math、Boolean、Error 与 URI 编解码

目标包: `rejs_builtin`
目标文件: `crate/rejs_builtin/src/{number.rs,math.rs,bool.rs,error_obj.rs,uri.rs}`
前置依赖: `004`, `020`, `021`

## 一、背景与动机

`Number` 多进制格式化直接依赖 `004` 的 1152B 安全缓冲；`Math.sumPrecise` 与 `Math.f16round` 分别由 `xsum` 与 `half` 实现精确 IEEE-754 语义；`Math.random` 使用 `fastrand::Rng` 实例（非静态锁）挂在 `Vm` 上兼顾速度与合规；`Error.isError`/`SuppressedError` 与 URI 状态机共同构成核心基础包。

## 二、核心设计与规范要求

1. **`Number` 与 `Boolean`（`number.rs`, `bool.rs`）**：
   - `Number` 常量与静态方法：`MAX_VALUE`/`MIN_VALUE`/`NaN`/`POSITIVE_INFINITY`/`NEGATIVE_INFINITY`/`MAX_SAFE_INTEGER`/`MIN_SAFE_INTEGER`/`EPSILON`、`isFinite`/`isInteger`/`isNaN`/`isSafeInteger`；**`Number.parseInt === globalThis.parseInt`** 与 **`Number.parseFloat === globalThis.parseFloat`** 严格同一引用！
   - `Number.prototype`：`toString(radix)`（调用 `004` `f64_to_radix_str` 完整支持 2..=36 进制浮点格式化）、`toFixed`、`toExponential`、`toPrecision`、`valueOf`、`toLocaleString`（支持 `IntlHookTable` 扩展）。
   - `Boolean` 与 `Boolean.prototype` 装箱与 `toString`/`valueOf`。
2. **`Math`（`math.rs`）**：
   - 完整常数与 ES2015+ 函数（`abs`/`acos`..`trunc`/`imul`/`clz32`/`fround`/`hypot`）。
   - ES2025 **`Math.f16round(x)`**（`rejs_builtin` 直接依赖 `half::f16` 做精确转换；`rejs_core` 不二次导出，见 `004`）与 ES2026 **`Math.sumPrecise(iterable)`**（直接依赖 **`xsum::XsumAuto`** 确保无误差 IEEE-754 求和：`Math.sumPrecise([]) === -0`、`+0` 与 `-0` 符号保留，且遇非数字元素按规范调用 **`IteratorClose`**！）。
   - `Math.random()`：使用无锁的 **`fastrand::Rng`** 挂载于单线程 `Vm`（支持按种子或 OS 熵初始化）。
3. **`Error` 家族（`error_obj.rs`）**：
   - `Error`、`TypeError`、`RangeError`、`ReferenceError`、`SyntaxError`、`URIError`、`EvalError`、`AggregateError`（`{ cause }`）及 **`SuppressedError(error, suppressed, message)`**；**`Error.isError(arg)`** 跨 Realm 校验内部 `ErrorData` 槽（`Proxy` 返回 `false`）；懒 `.stack` 与 `Error.captureStackTrace`（`021`）。
4. **URI 编解码与全局解析函数（`uri.rs`）**：
   - 128-bit 位掩码手写 UTF-8/percent 状态机：`encodeURI`/`decodeURI`/`encodeURIComponent`/`decodeURIComponent`/`isNaN`/`isFinite`/`parseInt`/`parseFloat`。

## 三、相对参考路径

- `./crate/rejs_builtin/src/`
- `./skill/rust.md`
- `../git/v8/src/builtins/number.tq`（`Number` 静态方法与 `toString`/`toFixed`/`toExponential`/`toPrecision`/`valueOf`）
- `../git/v8/src/builtins/builtins-number.cc`（`Number.prototype.toString` 进制分派）
- `../git/v8/src/builtins/builtins-number-gen.cc`（`NumberToString` 缓存查询与 `StringToNumber`）
- `../git/v8/src/builtins/math.tq`（`Math.*` 各函数的规范分派）
- `../git/v8/src/builtins/builtins-math.cc`（`Math.*` 的 C++ 实现）
- `../git/v8/src/builtins/builtins-math-xsum.cc`（`Math.sumPrecise` 精确求和算法）
- `../git/v8/src/builtins/builtins-math-xsum.h`（精确累加器数据结构）
- `../git/v8/src/numbers/ieee754.cc`（fdlibm 移植：`pow`/`exp`/`log`/三角函数）
- `../git/v8/src/numbers/math-random.cc`（`MathRandom`：状态型 RNG 与缓存填充）
- `../git/v8/src/builtins/boolean.tq`（`Boolean` 构造器与原型）
- `../git/v8/src/builtins/builtins-error.cc`（`Error` 家族、`ErrorUtils`、`Error.isError`/`Error.captureStackTrace`）
- `../git/v8/src/builtins/suppressed-error.tq`（`SuppressedError` 构造器）
- `../git/v8/src/builtins/aggregate-error.tq`（`AggregateError`）
- `../git/v8/src/strings/uri.cc`（URI 百分号编解码状态机）
- `../git/v8/src/strings/uri.h`（URI 编解码接口与掩码常量）
- `../git/v8/src/init/bootstrapper.cc`（`parseInt`/`parseFloat` 与 `Number.parseInt` 共享同一函数对象的安装方式）
- `../git/brimstone/src/js/runtime/intrinsics/{math_object.rs,number_prototype.rs}`

## 四、验收标准与执行命令

1. 通过 `cargo add -p rejs_builtin fastrand xsum half` 添加依赖（`xsum`/`half` 是 `rejs_builtin` 的直接依赖，不经 `rejs_core` 转出）。
2. 单元测试覆盖：`(-Number.MIN_VALUE).toString(2)`、`Number.parseInt === parseInt`、`Math.sumPrecise([]) === -0`、`Math.sumPrecise([1e20, 0.1, -1e20]) === 0.1`、非数字中止触发 `IteratorClose`、`Math.f16round` 边界、`Error.isError`、`SuppressedError` 与 `URIError`。
3. 运行 `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
