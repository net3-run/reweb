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

## 三、相对参考路径

- `./crate/rejs_builtin/src/`
- `./skill/rust.md`
- `../git/brimstone/src/js/runtime/intrinsics/`
- `../git/hermes/lib/VM/JSObject.cpp`

## 四、验收标准与执行命令

1. 单元测试验证：`Object.assign` 属性顺序、`Object.groupBy`（回调中触发 GC 无悬垂）、多层 `bind` 的 `bound_arg_li` 与 `new` 忽略 `boundThis`、`new Function(...)` 委托编译与 `Symbol.for`/`Symbol.dispose` 注册。
2. 运行 `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
