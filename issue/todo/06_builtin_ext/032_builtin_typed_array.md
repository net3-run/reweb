# 032 实现可调 ArrayBuffer、DataView、12 种 TypedArray、Base64/Hex 与 Atomics

目标包: `rejs_builtin`
目标文件: `crate/rejs_builtin/src/{array_buf.rs,data_view.rs,typed_array.rs}`
前置依赖: `011`, `024`

## 一、背景与动机

`ArrayBuffer`、`DataView` 与 12 种 `TypedArray`（含 `Float16Array`）是 Wasm、二进制流处理与 `rejs_capi` 宿主传输的核心。结合 `011` 修复的防 UAF 可调缓冲模型，本单一次性落地 `ArrayBuffer.isView`、全套 `TypedArray` 原型方法与 `typed_array_fast` 无分支读写快路径、ES2026 `Uint8Array` SIMD Base64/Hex 编解码，以及 `Atomics`（补全 `Atomics.notify`、`pause` 及单线程 `waitAsync` + 零 `dyn` 宿主 SAB 钩子）。

## 二、核心设计与规范要求

1. **`ArrayBuffer` 与 `SharedArrayBuffer`（`array_buf.rs`）**：
   - 构造、`ArrayBuffer.isView(arg)`、属性 `byteLength`/`maxByteLength`/`resizable`/`detached`、方法 `slice`/`resize`/`transfer`/`transferToFixedLength`。
   - `SharedArrayBuffer`：`byteLength`/`maxByteLength`/`growable`、`slice`、`grow`。
2. **`DataView`（`data_view.rs`）**：支持全部 12 种数值宽度含 `getFloat16`/`setFloat16`，每次实时核验 `is_detached` 与 `is_resizable` 实时缩容越界（缩容越界抛 `TypeError`）。
3. **12 种 `TypedArray`（`typed_array.rs`）**：
   - 静态方法 `from`/`of`/`BYTES_PER_ELEMENT` 与全套 `%TypedArray%.prototype` 方法（含 `findLast`/`findLastIndex`/`lastIndexOf`/`reduceRight`/`reverse`/`every`/`some`/`forEach`/`toSorted`/`toReversed`/`with`/`at`/`toLocaleString`/`toString`/`[Symbol.iterator]`/`[Symbol.toStringTag]`）；**结合 `HandleScope` 保护回调期间可调缓冲/数组安全**。
   - **区分定长快路径（`typed_array_fast`）与可调整视图动态校验**：`is_resizable_or_growable` 视图绝不依赖过期静态长度，遵循 `IsTypedArrayOutOfBounds` 语义。
   - 原生 `sort()` 按 totalOrder 原地排序；手写 SIMD `Uint8Array.{fromBase64,toBase64,setFromBase64,fromHex,toHex,setFromHex}`。
4. **`Atomics`（受 ECMA `Agent [[CanBlock]]` 控制，剥离 `JS_SetCanBlock` 命名）**：
   - 补全 **`Atomics.notify`**，连同 `load`/`store`/`add`/`sub`/`and`/`or`/`xor`/`exchange`/`compareExchange`/`isLockFree`/`pause`/`wait` 与 **`waitAsync`**：在单线程引擎下，`waitAsync` 当值不等或 `timeout === 0` 时同步返回 `{ async: false, value: "not-equal" | "timed-out" }`；支持注册零-`dyn` 函数指针 `SabBlockerHook` 供多 Agent 宿主接入异步唤醒（异步 Promise 分支在 `036` 接入 `promise_core` 联调）。

## 三、相对参考路径

- `./crate/rejs_builtin/src/`
- `./skill/rust.md`
- `../git/v8/src/builtins/arraybuffer.tq`（`ArrayBuffer` 构造器与 `slice`/`resize`/`transfer`）
- `../git/v8/src/builtins/builtins-arraybuffer.cc`（`ArrayBufferIsView`/`ArrayBufferPrototypeSlice` 等内建）
- `../git/v8/src/builtins/builtins-sharedarraybuffer.cc`（`Atomics` 内建：`AtomicsLoad`/`AtomicsStore`/`AtomicsNotify`/`AtomicsPause`/`wait`/`waitAsync`）
- `../git/v8/src/execution/futex-emulation.cc`（`FutexEmulation`：`waitAsync` 的异步唤醒列表）
- `../git/v8/src/runtime/runtime-atomics.cc`（原子操作运行时入口与共享内存校验）
- `../git/v8/src/builtins/data-view.tq`（`DataView` 的 get/set 方法族与字节序）
- `../git/v8/src/builtins/builtins-dataview.cc`（`DataView` 构造与越界检查）
- `../git/v8/src/builtins/data-view-ops.h`（DataView 读写操作定义表）
- `../git/v8/src/builtins/typed-array.tq`（`%TypedArray%`/`%TypedArray%.prototype`：`length`/`byteLength`/`buffer` 与迭代器）
- `../git/v8/src/builtins/typed-array-createtypedarray.tq`（按描述符/类数组/可迭代对象构造）
- `../git/v8/src/builtins/typed-array-set.tq`（`set` 的同类型快路径与越界语义）
- `../git/v8/src/builtins/typed-array-sort.tq`（`sort`：totalOrder 比较与复制排序）
- `../git/v8/src/builtins/typed-array-with.tq`（`with`/`toSorted`/`toReversed` 共用的越界规则）
- `../git/v8/src/builtins/builtins-typed-array.cc`（`Uint8ArrayFromBase64` 等 Base64/Hex 编解码实现）
- `../git/v8/src/objects/js-array-buffer.cc`（定长/长度追踪视图与可调整大小缓冲的越界判定）
- `../git/brimstone/src/js/runtime/intrinsics/{typed_array_fast.rs,typed_array_prototype.rs}`
- `../git/hermes/lib/VM/JSTypedArray.cpp`

## 四、验收标准与执行命令

1. 单元测试覆盖：`ArrayBuffer.isView`、`Float16Array`、`Resizable` 缩容下 `TypedArray` vs `DataView` 差异语义、`TypedArray` 全原型方法含 `findLast*`/`reverse`/`reduceRight`、Base64/Hex SIMD 编解码、以及 `Atomics.notify`/`pause`/`waitAsync` 单线程同步返回值验证。
2. 运行 `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
