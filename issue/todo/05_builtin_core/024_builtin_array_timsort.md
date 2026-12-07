# 024 实现 Array 全套方法、ElemKind 快路径与 UTF-16 字典序 TimSort

目标包: `rejs_builtin`
目标文件: `crate/rejs_builtin/src/{array.rs,timsort.rs}`
前置依赖: `011`, `020`

## 一、背景与动机

数组高阶方法与 ES2023 不可变数组方法在日常脚本与基准（`Richards`/`DeltaBlue`/`EarleyBoyer`）中最为高频。本单明确修正原规范中的两项严重错误：① ECMA-262 规定 `Array.prototype.sort()` 无比较器时**必须按 UTF-16 字符串字典序**（`[10, 2, 1].sort()` -> `[1, 10, 2]`），**严禁走数值升序**；② `Array.fromAsync` 依赖在第 5 波 `036`/`037` 才落地的异步生成器与 `Promise`，迁至 `037` 实现以保持依赖无环。

## 二、核心设计与规范要求

1. **静态方法**：`isArray`（穿透 `Proxy` 检查目标与撤销状态）、`from`（`PackedI32`/`PackedF64` 无空洞快速克隆 + 通用迭代器路径；注：`Array.fromAsync` 归属 `037` 实现）、`of`。
2. **原型变更与只读方法**：
   - 全覆盖 `push`/`pop`/`shift`/`unshift`/`concat`/`join`/`reverse`/`slice`/`splice`/`indexOf`/`lastIndexOf`/`includes`/`every`/`some`/`forEach`/`map`/`filter`/`reduce`/`reduceRight`/`find`/`findIndex`/`findLast`/`findLastIndex`/`flat`/`flatMap`/`fill`/`copyWithin`/`at`/`keys`/`values`/`entries`/`[Symbol.iterator]`/`toString`/`toLocaleString`。
   - ES2023 不可变方法：`toReversed`、`toSorted`、`toSpliced`、`with`。
   - 对 `PackedI32`/`PackedF64`/`PackedVal` 且 `NoElementsProtector` 有效时启用零空洞检查内循环快路径；**凡回调 re-entrant 进入 `vm.call`（`map`/`filter`/`forEach`/`reduce`）均需使用 `HandleScope` 根保护结果数组与累积器**。
3. **手写稳定 TimSort（`timsort.rs`）**：
   - 无第三方排序依赖，严格遵守 ECMA-262 Sort 规范：排序前快照非空洞元素至 **受 GC 根保护的临时切片/句柄缓冲** 并于末尾写回，兼容比较器内部修改原数组与重入触发移动 GC；比较器返回值经 `ToNumber` 后为 `NaN` 时按 `SortCompare` 归一为 `+0`（与 V8 `SortCompareUserFn` 一致，**不抛 `TypeError`**），调用比较器自身抛错则原样向外传播；允许对默认无比较器的 `PackedI32` 走**无堆分配十进制字符串字典序比较**，但严禁按数值大小升序排序！

## 三、相对参考路径

- `./crate/rejs_builtin/src/`
- `./skill/rust.md`
- `../git/v8/third_party/v8/builtins/array-sort.tq`（TimSort：run 收集、合并、gallop 与 `SortCompareUserFn`/`SortCompareDefault`）
- `../git/v8/third_party/v8/builtins/array-sort.h`（排序状态访问器）
- `../git/v8/src/objects/sort-state.h`（`SortState` 堆对象字段：work/temp 数组、pending runs）
- `../git/v8/src/builtins/array.tq`（`Array` 构造器、`isArray`/`of` 与原型框架）
- `../git/v8/src/builtins/array-from.tq`（`Array.from`：快路径与迭代器路径）
- `../git/v8/src/builtins/builtins-array-gen.cc`（`Array.prototype.push/pop/shift` 等的 CSA 实现）
- `../git/v8/src/builtins/array-map.tq`（`map` 回调重入与结果数组构造）
- `../git/v8/src/builtins/array-slice.tq`（`slice` 的元素搬移与参数钳制）
- `../git/v8/src/builtins/array-splice.tq`（`splice`）
- `../git/v8/src/builtins/array-to-sorted.tq`（ES2023 `toSorted`：复制后排序）
- `../git/v8/src/builtins/array-with.tq`（ES2023 `with`：越界与长度语义）
- `../git/v8/src/builtins/array-to-reversed.tq`（ES2023 `toReversed`）
- `../git/v8/src/builtins/array-to-spliced.tq`（ES2023 `toSpliced`）
- `../git/v8/src/objects/elements.cc`（各 ElementsKind 的 `Push`/`Pop`/`Shift` 访问器实现）
- `../git/brimstone/src/js/runtime/intrinsics/array_prototype.rs`
- `../git/hermes/lib/VM/JSArray.cpp`

## 四、验收标准与执行命令

1. 单元测试验证：`[10, 2, 1].sort()` 结果精确为 `[1, 10, 2]`、`Array.prototype.sort` 稳定性与比较器重入改数组+触发 GC 不悬垂、比较器返回 `NaN` 视为相等且不抛错、`PackedI32` 写入非整型无缝降级、`toSorted`/`with` 空洞转 `undefined`。
2. 运行 `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
