# 011 实现 GC 堆 7 态 ElemKind JsArray、安全可调 ArrayBuffer 与 12 种 TypedArray

目标包: `rejs_object`
目标文件: `crate/rejs_object/src/{array.rs,buf.rs,typed_array.rs}`
前置依赖: `008`, `010`

## 一、背景与动机

自适应未装箱数组（`Elements Kind`）是 V8 数值循环与容器性能的核心支柱，而 `../git/brimstone` 目前尚无此优化导致性能落后。同时针对旧设计存在的“短命数组在新生代使用堆外 `Vec` 导致内存泄漏”、“缺少 `HoleyF64` 与 `-0.0` 升级”、“稀疏数组缺少 `PropAttr` 无法表达 `freeze`/不可配置截断”以及“`TypedArray::cached_data_ptr` 在 `Resizable ArrayBuffer` 重分配时引发 Use-After-Free”四大 P0 漏洞，本单一步到位给出完全内存安全的高性能设计（统一采用单数命名 `ElemKind` / `elem`）。

## 二、核心设计与规范要求

1. **全 GC 托管 7 态自适应 `ElemKind`（彻底消除短命数组 `Vec` 泄漏）**：
   - 所有密集后备缓冲 **`ElemStore` 直接作为 GC 单元格（`CellKind::ElemStore`）分配在 Nursery/OldGen 堆上**（超 32 KiB 路由 `LargeObj`），与 `JsArray` 同享 0 析构高速回收，`PackedI32`/`PackedF64`/`HoleyF64` 无需任何写屏障与 GC 子指针扫描！
   - 严格单调降级格：`Empty -> PackedI32 -> PackedF64 -> HoleyF64 -> PackedVal -> HoleyVal -> SparseDict(ihash::HashMap<u32, ElemEntry { val: Value, attr: PropAttr }>)`：
     - **`HoleyF64`**：复用负静默 NaN 毒值 **`HOLE_F64_BITS = 0xFFF8_0000_0000_0001`** 标记空洞，零额外位图、零 GC 扫描（`new Array(1000)` 填入浮点全速运行不退化为全装箱！）。
     - **懒尾部空洞（`storage.len() < array.len`）**：`new Array(1000)` 按索引顺序写入保持 `PackedI32` / `PackedF64`。
     - **`-0.0` 保护**：向 `PackedI32` 写入 `-0.0` 必须升级为 `PackedF64` 保留 `Object.is(a[i], -0.0) === true`。
     - **完整描述符语义**：仅当 `ElemStore` 为 `SparseDict`（挂 `has_finalizer` 在死亡时释放）时支持只读/不可配置/访问器数组元素，`arr.length = n` 遇到 `!CONFIGURABLE` 元素严格中止截断并抛 `TypeError`；常规 `Holey*` 当 `NoElementsProtector` 有效时越界或空洞读零查找直返 `Undefined`。
2. **抗 UAF `ArrayBuffer`（含 ES2024 可调大小/迁移）与 `SharedArrayBuffer`（`buf.rs`）**：
   - **`Owned(Box<[u8]>)`**、`External { ptr, len, free_cb, opaque, owner: Value }`（原生服务 Blink 与 `rejs_wasm` 零拷贝内存，`owner` 保活所属 `WasmMemory`）、`Detached`。
   - **`Resizable` 防 UAF 铁律**：构造 `new ArrayBuffer(len, { maxByteLength })` 时**一次性按 `max_byte_len` 预保留后备缓冲容量（不二次重分配移动地址）**，内部仅更新逻辑 `byte_len`（确保指针永不悬垂！），并支持 `resize()`、`transfer()` 与 `transferToFixedLength()`；`Detached`/`External`/`SparseDict` 统一走 `has_finalizer` 清理。
   - `JsSharedArrayBuffer` 支持固定与可增长模式，保留零 `dyn` 的外部分配/释放函数指针钩子。
3. **`DataView` 与全套 12 种 `TypedArray`（`typed_array.rs`）**：
   - 单一 `TypedArrayKind` 枚举（`Uint8Clamped`, `Int8`, `Uint8`, `Int16`, `Uint16`, `Int32`, `Uint32`, `Float16` via `half::f16`, `Float32`, `Float64`, `BigInt64`, `BigUint64`）统一驱动。
   - 区分定长视图快路径（直接缓存 `byte_length` 与基址）与 **`is_resizable_or_growable`（含 `is_length_tracking`）动态视图**：可调视图每次读写实时校验 `buffer.is_detached()` 与 `buffer.current_byte_len()`，准确实现 ES2024 `IsTypedArrayOutOfBounds`（缩容越界返回 `undefined` / `length == 0`，`DataView` 抛 `TypeError`），彻底杜绝 `cached_data_ptr` 悬垂。

## 三、相对参考路径

- `./crate/rejs_object/src/`
- `./skill/rust.md`
- `../git/v8/src/objects/elements-kind.h`（`ElementsKind` 格与转移函数：PACKED/HOLEY × SMI/DOUBLE/ELEMENTS -> DICTIONARY）
- `../git/v8/src/objects/elements-kind.cc`（`ElementsKind` 单调降级转移规则）
- `../git/v8/src/objects/elements.cc`（`FastElementsAccessor` 各 kind 的读/写/增删实现与字典元素访问器）
- `../git/v8/src/objects/fixed-array.h`（`FixedDoubleArray` 与空洞表示：对照 `HOLE_F64_BITS`）
- `../git/v8/src/objects/hole.h`（`TheHole` 等空洞种类）
- `../git/v8/src/objects/js-array.h`（`JSArray`：`length` 字段）
- `../git/v8/src/objects/js-array-buffer.h`（`JSArrayBuffer`/`JSArrayBufferView`/`JSTypedArray`/`JSDataView` 布局与可调整大小缓冲字段）
- `../git/v8/src/objects/js-array-buffer.cc`（`JSTypedArray::GetLengthOrOutOfBounds`：可调整大小缓冲上的视图越界判定）
- `../git/v8/src/objects/backing-store.cc`（`BackingStore::TryAllocateAndPartiallyCommitMemory`/`ResizeInPlace`：预留地址空间不搬移的可调整缓冲）
- `../git/v8/src/objects/allocation-site.h`（`AllocationSite`：数组字面量的 ElementsKind 反馈）
- `../git/v8/src/objects/literal-objects.cc`（字面量 boilerplate 的拷贝与分配点更新）
- `../git/v8/src/runtime/runtime-array.cc`（数组增长/收缩运行时入口）
- `../git/brimstone/src/js/runtime/array_properties.rs`
- `../git/brimstone/src/js/runtime/intrinsics/typed_array_fast.rs`
- `../git/hermes/lib/VM/FastArray.cpp`

## 四、验收标准与执行命令

1. 使用 `cargo add -p rejs_object half ihash` 添加依赖（`half::f16` 供 `Float16Array` 元素转换，`rejs_object` 不经 `rejs_core` 二次导出获取）。
2. 单元测试覆盖：100 万次短命数组循环分配零堆外内存泄漏、`PackedI32` 写入 `-0.0` 升 `PackedF64`、`HoleyF64` 空洞与合法非规范 NaN 隔离、`new Array(1000)` 顺序写保持紧致、不可配置元素阻止 `arr.length = 0`、`Resizable ArrayBuffer` 扩缩容与 `Detached` 下 12 种 `TypedArray`（含 `Float16Array`）零 UAF 与越界语义。
3. 运行 `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
