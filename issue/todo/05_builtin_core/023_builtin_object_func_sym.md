# 023 实现 Object、Function 与 Symbol（含 ES2024–ES2026 扩展）

目标包: `rejs_builtin`
目标文件: `crate/rejs_builtin/src/{object.rs,func.rs,symbol.rs}`
前置依赖: `020`, `022`

## 一、背景与动机

`Object`、`Function` 与 `Symbol` 是所有内建原型继承链和元编程协议的基座。三大主流浏览器现已支持 `Object.groupBy`、`Object.hasOwn`、`Symbol.dispose`/`asyncDispose`；本单严格通过 `vm.root_scope()` 保护移动式 GC 跨调用中间值，并通过直接委托 `rejs_vm::eval` 实现 `Function` 与 `eval` 以保持 `rejs_builtin` 不反向依赖 `rejs_parse`/`rejs_bc`。

## 二、核心设计与规范要求

1. **`Object` 与 `Object.prototype`（`object.rs`）**：
   - 静态方法：`create`、`defineProperty`、`defineProperties`、`getOwnPropertyDescriptor`、`getOwnPropertyDescriptors`、`getOwnPropertyNames`、`getOwnPropertySymbols`、`keys`/`values`/`entries`/`fromEntries`、`assign`（同 `Shape` 快路径拷贝）、`is`、`hasOwn`、`groupBy`（重入回调时 `HandleScope` 根保护累加结果对象）、`freeze`/`seal`/`preventExtensions`/`isFrozen`/`isSealed`/`isExtensible`、`getPrototypeOf`/`setPrototypeOf`（触发 `ValidityCell` 级联失效）。
   - 原型方法：`hasOwnProperty`、`isPrototypeOf`、`propertyIsEnumerable`、`toString`（识别 `Symbol.toStringTag` 与内建 `CellKind`）、`valueOf`、`toLocaleString`、`__proto__` getter/setter。
2. **`Function` 与 `Function.prototype`（`func.rs`）**：
   - 构造器 **`Function(...)`**：直接委托 `rejs_vm::eval::compile_dynamic_function`（`022`），确保 `rejs_builtin` 零依赖 `rejs_parse`/`rejs_bc`。
   - `call`、`apply`（快速识别 `Packed*` 数组直接切片传参）、`bind`（扁平化连续 `BoundFunction` 链并合并 **`bound_arg_li`**，禁用复数 `bound_args`）、`toString`（字节码函数保留或格式化源码，原生函数输出 `"function name() { [native code] }"`）、`[Symbol.hasInstance]`、`length`/`name` 描述符。
3. **`Symbol`（`symbol.rs`）**：
   - `Symbol(desc)`、`Symbol.for(key)` / `Symbol.keyFor(sym)`（`Vm` 全局符号表 `ihash::HashMap`）。
   - 挂载全部 Well-Known Symbol：`iterator`、`asyncIterator`、`toStringTag`、`toPrimitive`、`hasInstance`、`isConcatSpreadable`、`species`、`unscopables`、`match`/`matchAll`/`replace`/`search`/`split`、以及 ES2026 **`dispose`** 与 **`asyncDispose`**。
   - **命名豁免**：`getOwnPropertyNames`/`getOwnPropertyDescriptors`/`getOwnPropertySymbols`/`defineProperties`/`keys`/`values`/`entries`/`fromEntries` 与 Well-Known Symbol `unscopables`/`isConcatSpreadable` 是 ECMA-262 规定的 JS 属性名字符串，不受 `rust.md` 复数命名禁令约束（禁令只管 Rust 标识符）；注册表以字符串字面量登记，Rust 侧处理函数与局部变量仍须单数或 `_li` 后缀。

## 三、相对参考路径

- `./crate/rejs_builtin/src/`
- `./skill/rust.md`
- `../git/v8/src/builtins/object.tq`（`Object` 静态方法：`assign`/`create`/`defineProperty`/`freeze`/`keys`/`values`/`entries`/`hasOwn`/`is` 等）
- `../git/v8/src/builtins/builtins-object-gen.cc`（`ObjectAssign` 等 CSA 快路径）
- `../git/v8/src/builtins/object-groupby.tq`（`Object.groupBy` 规范算法）
- `../git/v8/src/builtins/object-fromentries.tq`（`Object.fromEntries`）
- `../git/v8/src/builtins/builtins-object.cc`（C++ 内建：`ObjectDefineProperties`/`ObjectSeal` 等）
- `../git/v8/src/builtins/function.tq`（`Function.prototype.call/apply/bind/toString/[Symbol.hasInstance]`）
- `../git/v8/src/builtins/builtins-function.cc`（`BUILTIN(FunctionPrototypeBind)`：绑定参数扁平化与 `length`/`name`）
- `../git/v8/src/objects/js-function.h`（`JSFunction`/`JSBoundFunction` 布局）
- `../git/v8/src/builtins/symbol.tq`（`Symbol` 构造器与 `Symbol.for`/`keyFor`）
- `../git/v8/src/builtins/builtins-symbol.cc`（Symbol 的 C++ 内建）
- `../git/v8/src/roots/roots.h`（`WELL_KNOWN_SYMBOL_ROOT_LIST`：Well-Known Symbol 清单）
- `../git/v8/src/init/bootstrapper.cc`（内建函数挂载与属性特性）
- `../git/v8/src/builtins/builtins-definitions.h`（内建描述表：名称/参数个数/实现类型）
- `../git/brimstone/src/js/runtime/intrinsics/`
- `../git/hermes/lib/VM/JSObject.cpp`

## 四、验收标准与执行命令

1. 单元测试验证：`Object.assign` 属性顺序、`Object.groupBy`（回调中触发 GC 无悬垂）、多层 `bind` 的 `bound_arg_li` 与 `new` 忽略 `boundThis`、`new Function(...)` 委托编译与 `Symbol.for`/`Symbol.dispose` 注册。
2. 运行 `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
