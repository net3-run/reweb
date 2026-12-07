# 023 实现 Object、Function 与 Symbol（含 ES2024–ES2026 扩展）

目标包: `rejs_builtin`
目标文件: `crate/rejs_builtin/src/{object.rs,func.rs,symbol.rs}`
前置依赖: `020`, `022`

## 一、背景与动机

`Object`、`Function` 与 `Symbol` 是所有内建原型继承链和元编程协议的基座。三大主流浏览器现已完整支持 `Object.groupBy`、`Object.hasOwn`、`Symbol.dispose` 与 `Symbol.asyncDispose` 等最新标准，本单在同一套 Shape/PropertyDescriptor 内核上一次性落地，避免重复遍历属性表。

## 二、核心设计与规范要求

1. **`Object` 与 `Object.prototype`（`object.rs`）**：
   - 静态方法：`create`、`defineProperty`、`defineProperties`、`getOwnPropertyDescriptor`、`getOwnPropertyDescriptors`、`getOwnPropertyNames`、`getOwnPropertySymbols`、`keys`/`values`/`entries`/`fromEntries`、`assign`（同 Shape 快路径拷贝）、`is`、`hasOwn`、`groupBy`、`freeze`/`seal`/`preventExtensions`/`isFrozen`/`isSealed`/`isExtensible`、`getPrototypeOf`/`setPrototypeOf`（触发 `proto_epoch` 更新）。
   - 原型方法：`hasOwnProperty`、`isPrototypeOf`、`propertyIsEnumerable`、`toString`（识别 `Symbol.toStringTag` 与内建 `CellKind`）、`valueOf`、`toLocaleString`、`__proto__` getter/setter。
2. **`Function` 与 `Function.prototype`（`func.rs`）**：
   - `call`、`apply`（快速识别 `Packed*` 数组直接切片传参，避免临时装箱拷贝）、`bind`（扁平化连续 `BoundFunction` 链，合并 `bound_args` 避免多层嵌套调用）、`toString`（字节码函数保留或格式化标准源码片段，原生函数输出 `function name() { [native code] }`，匹配 `miniblink132` 需求）、`[Symbol.hasInstance]`、`length`/`name` 描述符。
3. **`Symbol`（`symbol.rs`）**：
   - `Symbol(desc)`、`Symbol.for(key)` / `Symbol.keyFor(sym)`（`Vm` 全局符号表 `ihash::HashMap`）。
   - 挂载全部 Well-Known Symbol：`iterator`、`asyncIterator`、`toStringTag`、`toPrimitive`、`hasInstance`、`isConcatSpreadable`、`species`、`unscopables`、`match`/`matchAll`/`replace`/`search`/`split`、以及 ES2026 **`dispose`** 与 **`asyncDispose`**。

## 三、相对参考路径

- `./crate/rejs_builtin/src/`
- `./skill/rust.md`
- `../git/quickjs/quickjs.c`
- `../git/hermes/lib/VM/JSObject.cpp`

## 四、验收标准与执行命令

1. 单元测试验证：`Object.assign` 属性顺序与 Symbol 顺序一致、`Object.groupBy` 对任意可迭代对象分组且返回 `null`-proto 对象、多层 `Function.prototype.bind` 传参顺序与 `new` 忽略 `boundThis`、`Symbol.for` 全局唯一性与 `Symbol.dispose` 注册。
2. 运行 `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
