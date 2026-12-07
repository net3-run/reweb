# 032 实现 ArrayBuffer、DataView、12 种 TypedArray、Base64/Hex 与 Atomics

目标包: `rejs_builtin`
目标文件: `crate/rejs_builtin/src/{array_buf.rs,data_view.rs,typed_array.rs}`
前置依赖: `011`, `024`

## 一、背景与动机

`ArrayBuffer`、`DataView` 与 12 种 `TypedArray`（含最新 3 浏览器共同支持的 `Float16Array`）是 WebGL/WebGPU、音视频编码、WebAssembly 共享线性内存与 Blink 宿主二进制传输的核心。本单统一绑定全部原型方法，落地 ES2024 可调整大小与迁移缓冲区、ES2026 `Uint8Array` SIMD 原生 Base64/Hex 编解码，以及 `Atomics`（含 `waitAsync` 钩子）。

## 二、核心设计与规范要求

1. **`ArrayBuffer` 与 `SharedArrayBuffer`（`array_buf.rs`）**：
   - 构造：`new ArrayBuffer(len, { maxByteLength })`；原型属性 `byteLength`/`maxByteLength`/`resizable`/`detached`；方法 `slice`、`resize(newLen)`、`transfer(newLen)`、`transferToFixedLength(newLen)`（`transfer` 后原缓冲立即 `detached`）。
   - `SharedArrayBuffer`：`byteLength`/`maxByteLength`/`growable`、`slice`、`grow(newLen)`。
2. **`DataView`（`data_view.rs`）**：
   - 统一泛型端序读写支持全部宽度（`Int8`/`Uint8`/`Int16`/`Uint16`/`Int32`/`Uint32`/`Float16`/`Float32`/`Float64`/`BigInt64`/`BigUint64` 含 **`getFloat16`** / **`setFloat16`**），每步校验未分离（detached）及越界检查。
3. **全部 12 种 `TypedArray`（`typed_array.rs`）**：
   - 由 `%TypedArray%.prototype` 统一承载共享原型逻辑（`set`/`subarray`/`slice`/`fill`/`copyWithin`/`map`/`filter`/`reduce`/`find*`/`toSorted`/`toReversed`/`with`/`at`/`keys`/`values`/`entries`/`join`/`indexOf`/`includes`），零重复实现。
   - **原生数值排序快路径**：未传入自定义 JS 比较器时，`sort()` 直接调用底层 Rust 切片按 IEEE-754 totalOrder（含 `-0.0 < +0.0` 与 `NaN` 尾置）或整数比较原地排序，提速数十倍。
   - **ES2026 `Uint8Array` Base64/Hex 编解码（手写 SIMD 状态机）**：
     - `Uint8Array.fromBase64(str, options)`（支持 `alphabet: "base64" | "base64url"` 与 `lastChunkHandling`）、`toBase64(options)`、`setFromBase64(str, options)`。
     - `Uint8Array.fromHex(str)`、`toHex()`、`setFromHex(str)`。
4. **`Atomics`（可挂载于 `typed_array.rs`）**：
   - 在单线程模式下精确语义实现 `load`/`store`/`add`/`sub`/`and`/`or`/`xor`/`exchange`/`compareExchange`/`isLockFree`/`pause`，并为 `wait` 与 `waitAsync` 提供宿主可插拔阻塞/Promise 钩子（默认受 `can_block` 控制，参考 QuickJS `JS_SetCanBlock`）。

## 三、相对参考路径

- `./crate/rejs_builtin/src/`
- `./skill/rust.md`
- `../git/quickjs/quickjs.c`
- `../git/hermes/lib/VM/JSTypedArray.cpp`

## 四、验收标准与执行命令

1. 单元测试验证：`Float16Array` 与 `DataView.getFloat16/setFloat16`、可调整大小 `ArrayBuffer` 缩容导致视图越界读取抛 `TypeError`、`Uint8Array.fromBase64`/`toBase64`（含 `base64url` 与严格/松散尾部填充）、`Uint8Array.fromHex`/`toHex`、以及大 `Float64Array.sort()` `-0.0`/`NaN` 序与性能。
2. 运行 `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
