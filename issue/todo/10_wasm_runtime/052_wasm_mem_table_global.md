# 052 实现 ResourceLimiter 内存、Memory64、toResizableBuffer、Table/Global 与 Tag/Exception

目标包: `rejs_wasm`
目标文件: `crate/rejs_wasm/src/{memory.rs,table.rs,global.rs,exception.rs}`
前置依赖: `011`, `051`

## 一、背景与动机

针对原 `052` 存在的四项严重缺口与 UAF 风险：① 若 Wasm 模块自身内部执行 `memory.grow` 指令而非 JS 调用 `mem.grow()`，旧 `ArrayBuffer` 未分离直接引发 UAF；② `new Memory().buffer` 存活而 `WasmMemory` 对象不可达时生命周期倒置，且无 `Store` 配额会在循环建 `Memory` 时 OOM；③ 缺失三浏览器均已实现的 **Memory64**（`{ address: "i64" }`）与 **`toResizableBuffer()` / `toFixedLengthBuffer()`**；④ 缺失 Baseline 2025 **Wasm Exception Handling（`Tag`/`Exception`/`JSTag`）** 与 **WasmGC** 引用类型。

## 二、核心设计与规范要求

1. **安全零拷贝 `WebAssembly.Memory` 与 `ResourceLimiter`（`memory.rs`）**：
   - 支持 `{ initial, maximum?, shared?, address?: "i32" | "i64" }`（**Memory64 支持 `BigInt` 页数并消除 65536 页硬上限**）。
   - **全局拦截 Wasm 内部 `memory.grow`**：在 `WasmStore` 上挂载 **`wasmtime::ResourceLimiter::memory_growing`** 拦截一切（JS API + Wasm 内部指令）内存增长并校验单 `Store` 虚存/实例配额——增长成功时立即把缓存的固定 `JsArrayBuffer` 置 **`Detached`**（防 UAF！），或若处于 `toResizableBuffer()` 模式则保证预留虚拟地址空间不移动并更新逻辑长度。
   - **双向防倒置生命周期**：`JsArrayBuffer::External::owner` 持有 `WasmMemory` GC 强引用（仅保存 `buf` 时 `Memory` 与 `Store` 绝不提前释放），同时 `WasmMemory::cached_buffer` 受 `rejs_gc` 扫描维护转发地址保证 `mem.buffer === mem.buffer`。
   - **ES2025+ `toResizableBuffer()` & `toFixedLengthBuffer()`**（Chrome 144 / FF 145 / Safari 26.2）：支持两种缓冲模式互转且切换时自动 `detach` 前序缓存视图；`shared: true` 保持 `SharedArrayBuffer` 不分离语义。
2. **`WebAssembly.Table`（`table.rs`）**：
   - 支持 **`new WebAssembly.Table(descriptor, value?)` 可选第 2 初始值参数**及全部引用元素类型（`anyfunc`/`externref`/`anyref`/`eqref`/`i31ref`/`structref`/`arrayref`/`exnref`）与 Memory64 `address` 索引、`table.get(0) === table.get(0)` 引用一致。
3. **`WebAssembly.Global`（`global.rs`）**：
   - 支持 `i32`/`i64`（`BigInt`）/`f32`/`f64`/`v128`（JS 读写按规范抛 `TypeError`）/全部 WasmGC 与 `exnref` 引用类型。
4. **`WebAssembly.Tag`、`Exception` 与 `JSTag`（`exception.rs`）**：
   - 完整实现 Wasm Exception Handling JS API：`new WebAssembly.Tag({ parameters })`、`new WebAssembly.Exception(tag, payload, options?)`（`.is(tag)`/`.getArg(tag, idx)`/`.stack`）与预置 **`WebAssembly.JSTag`**，支持 JS <-> Wasm 双向抛出与捕获原生/Wasm 异常。

## 三、相对参考路径

- `./crate/rejs_wasm/src/`
- `./crate/rejs_object/src/`
- `./skill/rust.md`
- `./issue/compat_matrix.nt`
- `../git/v8/src/wasm/wasm-js.cc`（`WebAssembly.Memory`/`Table`/`Global`/`Tag`/`Exception` 的 JS API 实现）
- `../git/v8/src/wasm/wasm-objects.cc`（`WasmMemoryObject::Grow`：增长后更新缓冲与实例；表/全局对象操作）
- `../git/v8/src/objects/backing-store.cc`（`BackingStore::GrowWasmMemoryInPlace`/`ResizeInPlace`：内存增长的地址空间策略）
- `../git/v8/src/wasm/module-instantiate.cc`（`InstanceBuilder`：导入匹配校验）
- `../git/v8/src/wasm/wasm-module.h`（`WasmModule`/`WasmMemory`/`WasmTable`：memory64、共享与最大页数描述）
- `../git/v8/src/wasm/value-type.h`（`ValueType`：数值/引用类型编码）
- `../git/v8/src/wasm/effect-handler.h`（异常处理效果处理器栈）
- `../git/v8/src/runtime/runtime-wasm.cc`（标签异常相关运行时入口）
- `../git/v8/src/wasm/function-body-decoder-impl.h`（`memory.grow`/`table.*`/`try_table` 的验证）

## 四、验收标准与执行命令

1. 单元测试验证：**Wasm 内部执行 `memory.grow(1)` 自动触发 JS `ArrayBuffer.detached === true`**、仅保留 `mem.buffer` 触发 GC 零 UAF、`Store` 配额超限报错、`Memory64` `BigInt`、**`toResizableBuffer()` / `toFixedLengthBuffer()`**、Wasm `try_table` / `Tag` / `Exception` / `JSTag` 与 JS `try/catch` 双向穿透、`v128` 读写拒绝与 `Table(desc, initVal)`。
2. `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
