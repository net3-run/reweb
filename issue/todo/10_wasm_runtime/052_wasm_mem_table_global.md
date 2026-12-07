# 052 实现零拷贝 WebAssembly.Memory、Table 与 Global

目标包: `rejs_wasm`
目标文件: `crate/rejs_wasm/src/{memory.rs,table.rs,global.rs}`
前置依赖: `011`, `051`

## 一、背景与动机

JS 与 Wasm 协作（如图像解码、物理引擎、音频 DSP）90% 的数据交互通过线性内存 `WebAssembly.Memory.prototype.buffer` 完成。如果每次访问 `.buffer` 都拷贝整块内存，性能将惨败给 V8。本单利用 `wasmtime::Memory::data_ptr` 直接零拷贝映射为 `rejs_object::JsArrayBuffer::External`，并在 `grow()` 时严格按 WebAssembly JS API 规范分离旧 `ArrayBuffer` 视图。

## 二、核心设计与规范要求

1. **零拷贝 `WebAssembly.Memory`（`memory.rs`）**：
   - 构造 `new WebAssembly.Memory({ initial, maximum?, shared? })`（校验 `initial <= maximum`、64 KiB 页上限 65536，非法值抛 `RangeError`）。
   - **非共享内存 `.buffer` 缓存与分离语义**：
     - 首次访问 `memory.buffer` 时读取当前 `data_ptr()` 与 `data_size()`，创建一个 `JsArrayBuffer::External`（只负责视图而不释放由 `wasmtime` 管理的虚存段，随 `WasmMemory` 实例生命周期存活）并缓存到该对象的内联槽位。
     - 调用 `memory.grow(delta)` 时：若 `grow` 失败（超出 `maximum` 或内存上限）抛 `RangeError`；若成功且存在已缓存的 `ArrayBuffer`，**立即调用 `JsArrayBuffer::detach()` 使旧视图失效**并清除缓存，下次读取 `.buffer` 重新映射新长度的零拷贝视图。
   - **共享内存（`shared: true`）**：使用 `wasmtime::SharedMemory`（要求声明 `maximum`），`.buffer` 返回关联共享底层指针且 `grow()` 后不分离（`non-detaching`）的 `JsSharedArrayBuffer`。
2. **`WebAssembly.Table`（`table.rs`）**：
   - 支持 `anyfunc` (`"funcref"`) 与 `"externref"` 两种元素类型；实现 `.length`、`get(index)`、`set(index, value)`、`grow(delta, value?)`（越界抛 `RangeError`，错误函数引用类型抛 `TypeError`）。
   - 存入 `funcref` 时校验必须为导出的 Wasm 函数包装对象；读取时返回稳定缓存的 JS 函数包装器（满足 `table.get(0) === table.get(0)` 引用相等要求）。
3. **`WebAssembly.Global`（`global.rs`）**：
   - 支持 `i32`/`i64`（JS 侧强制与 `BigInt` 互转！）/`f32`/`f64`/`externref`/`anyfunc`、`mutable` 标志及 `value` getter/setter 与 `valueOf()`（不可变全局变量写入抛 `TypeError`，无参数调用或传 `i64` 越界准确校验）。

## 三、相对参考路径

- `./crate/rejs_wasm/src/`
- `./crate/rejs_object/src/`
- `./skill/rust.md`

## 四、验收标准与执行命令

1. 单元测试验证：从 JS `new Uint32Array(mem.buffer)` 写入数据后 Wasm 函数立即可见（地址零拷贝），调用 `mem.grow(1)` 后旧 `ArrayBuffer.detached === true` 且读取旧视图抛 `TypeError`，新 `.buffer` 保留原数据并扩容 64 KiB；`shared: true` 下 `SharedArrayBuffer` 不分离。
2. 测试 `Table.get(i) === Table.get(i)`、`Global({ value: 'i64', mutable: true }, 123n)` 与不可变写入报错。
3. 运行 `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
