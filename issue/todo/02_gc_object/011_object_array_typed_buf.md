# 011 实现自适应 Elements Kind JsArray、ArrayBuffer 与 12 种 TypedArray

目标包: `rejs_object`
目标文件: `crate/rejs_object/src/{array.rs,buf.rs,typed_array.rs}`
前置依赖: `010`

## 一、背景与动机

QuickJS 中数组一律按 `JSValue`（8 字节/元素）存储；Hermes 虽区分了 `FastArray` 与 `ArrayStorage`，但仍全量装箱。`rejs` 引入受 V8 启发的 **自适应 Elements Kind**，让纯整数数组与纯浮点数组直接以未装箱 `i32` / `f64` 连续数组存储，配合指令 Quickening 实现无装箱读取与写屏障豁免（`PackedI32`/`PackedF64` 不含任何 `GcPtr`，GC Trace 完全跳过数组扫描）。

## 二、核心设计与规范要求

1. **自适应 `ElementsKind` 与自动降级状态机**：
   - 定义单向降级格（Lattice）：`Empty` -> `PackedI32(Vec<i32> / GcSlice)` -> `PackedF64` -> `PackedValue` -> `HoleyValue` -> `SparseDict(ihash::HashMap<u32, Value>)`。
   - **关键不变量**：`PackedI32` 与 `PackedF64` 内部不含 `GcPtr`（`needs_gc_trace == false`），GC 扫描零开销；一旦写入非 `i32` 数字自动无缝转为 `PackedF64`，写入对象/字符串或产生空洞（`arr[idx] = v` 当 `idx > len` 或 `delete arr[i]`）单向降级为 `PackedValue` / `HoleyValue` / `SparseDict`。
   - 空洞检查使用专门哨兵 `Value::empty()`，当 `HoleyValue` 原型链干净（`is_std_array_proto == true`）时快路径直接返回 `undefined`，无需向上查原型链。
   - 支持数组具名额外属性溢出到 `JsObj` 自身 `Shape` 槽位（例如 `arr.foo = 1` 不破坏密集数组快路径）。
2. **`ArrayBuffer`（含 ES2024 可调整大小/迁移）与 `SharedArrayBuffer`（`buf.rs`）**：
   - `JsArrayBuffer` 支持四种所有权与状态：`Owned(Vec<u8>)`、`Resizable { buf: Vec<u8>, max_byte_len: usize }`（支持 `resize(new_len)` 与 `transfer()`/`transferToFixedLength()`）、`External { ptr, len, free_cb, opaque }`（精准对接 `miniblink132` 与 `rejs_wasm` 零拷贝线性内存）、`Detached`（`detach()` 后字节长度归零，所有关联视图读写抛出 `TypeError`）。
   - `JsSharedArrayBuffer` 支持固定与可增长模式，并保留外部 `sab_alloc` / `sab_free` / `sab_dup` 钩子。
3. **`DataView` 与全套 12 种 `TypedArray`（`typed_array.rs`）**：
   - 用单个 `TypedArrayKind` 枚举（`Uint8Clamped`, `Int8`, `Uint8`, `Int16`, `Uint16`, `Int32`, `Uint32`, `Float16`, `Float32`, `Float64`, `BigInt64`, `BigUint64`）统一驱动元素宽度、有符号/无符号转换、`Float16` IEEE-754 半精度编解码、`Uint8Clamped` 饱和截断与端序存取，零重复逻辑与零 `dyn`。
   - 直接保存 `(buffer: GcPtr<JsArrayBuffer>, byte_offset: usize, byte_length: usize, cached_data_ptr: *mut u8)`，每次循环迭代仅需单次越界与 `is_detached` 检查即可裸指针读写，性能对齐 C 数组。

## 三、相对参考路径

- `./crate/rejs_object/src/`
- `./skill/rust.md`
- `../git/hermes/lib/VM/FastArray.cpp`
- `../git/hermes/lib/VM/ArrayStorage.cpp`
- `../git/quickjs/quickjs.c`
- `../git/miniblink132/quickjs/quickjs.h`

## 四、验收标准与执行命令

1. 单元测试验证：`PackedI32` -> `PackedF64` -> `PackedValue` -> `HoleyValue` -> `SparseDict` 全状态转移正确且数据无损；`ArrayBuffer::detach()` 使所有共享 `TypedArray`/`DataView` 立即失效；12 种 `TypedArray`（含 `Float16Array` 精度与 NaN/Inf 舍入）越界、负值截断、`Uint8Clamped` 银行家舍入及 `Resizable` 缩容失效行为。
2. 运行 `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
