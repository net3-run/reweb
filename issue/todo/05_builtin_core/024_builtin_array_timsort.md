# 024 实现 Array 全套方法、Elements Kind 快路径与手写稳定 TimSort

目标包: `rejs_builtin`
目标文件: `crate/rejs_builtin/src/{array.rs,timsort.rs}`
前置依赖: `011`, `020`

## 一、背景与动机

数组高阶方法（`map`/`filter`/`reduce`/`sort`/`slice`/`splice`）与 ES2023 不可变数组方法（`toSorted`/`toReversed`/`toSpliced`/`with`）及 `Array.fromAsync` 在日常脚本中最为常用。充分利用 `rejs_object` 的 `ElementsKind`，可以在纯数值与密集无空洞场景跳过属性查询与装箱转换，并手写工业级稳定 TimSort 确保无任何栈溢出和比较器重入副作用。

## 二、核心设计与规范要求

1. **静态方法**：`isArray`（穿透 `Proxy` 检查目标与撤销检查）、`from`（`PackedI32`/`PackedF64` 无空洞快速克隆 + 通用迭代器路径）、`fromAsync`（与 `JobQueue` 协同处理异步/同步可迭代对象，返回 `Promise`）、`of`。
2. **原型变更与只读方法**：
   - ES5–ES2023 全覆盖：`push`/`pop`/`shift`/`unshift`/`concat`/`join`/`reverse`/`slice`/`splice`/`indexOf`/`lastIndexOf`/`includes`/`every`/`some`/`forEach`/`map`/`filter`/`reduce`/`reduceRight`/`find`/`findIndex`/`findLast`/`findLastIndex`/`flat`/`flatMap`/`fill`/`copyWithin`/`at`/`keys`/`values`/`entries`/`[Symbol.iterator]`/`toString`/`toLocaleString`。
   - ES2023 不可变方法：`toReversed`、`toSorted`、`toSpliced`、`with`。
   - 对 `PackedI32`、`PackedF64`、`PackedValue` 且 `is_std_array_proto` 成立时启用零空洞检查内循环快路径；无自定义回调且非数字排序或默认字典序排序时，对 `PackedI32` 先直接转字符串或按快速路径处理。
3. **手写稳定 TimSort（`timsort.rs`）**：
   - 无第三方排序依赖，严格遵守 ECMA-262 23.1.3.30 规范：排序前快照非空洞元素并在末尾写回，兼容比较器内部修改原数组（Pre-sort snapshot 语义）；支持任意 `Value` 比较器抛异常安全中止；对默认无比较器的 `PackedI32`/`PackedF64` 走快速升序路径或按标准 UTF-16 字典序比较。

## 三、相对参考路径

- `./crate/rejs_builtin/src/`
- `./skill/rust.md`
- `../git/quickjs/quickjs.c`
- `../git/hermes/lib/VM/JSArray.cpp`

## 四、验收标准与执行命令

1. 单元测试验证：`PackedI32` 在 `push` 浮点或字符串时无缝降级、`Array.prototype.sort` 稳定性（相同键值维持原序）与比较器重入修改数组、`toSorted`/`with` 不修改原数组且空洞转 `undefined`、`Array.fromAsync` 异步生成器收集。
2. 运行 `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
