# 006 实现 Bit-0 转发 8 字节堆头、Bump 新生代与固定页 HandleScope

目标包: `rejs_gc`
目标文件: `crate/rejs_gc/src/{lib.rs,header.rs,nursery.rs,root.rs,cell.rs}`
前置依赖: `002`, `065`

## 一、背景与动机

QuickJS 对每个堆对象调用 `malloc`/`free` 并维护 `ref_count`，Hermes 的 `Hades` 为支持后台并发引入原子 CAS 与锁，而 `../git/brimstone` 的单半空间缺少分代与老生代隔离。`rejs` 基于单线程隔离上下文，在 `rejs_gc` 中实现完全无锁、无原子的 Bump-Pointer 新生代与固定页 `HandleScope`/`PersistentTable`（同时直接服务上层 Rust 代码及 `rejs_capi` 原生 `include/rejs.h` 句柄模型），并从头规避转发指针位碰撞与 `Vec` 扩容悬垂陷阱。

## 二、核心设计与规范要求

1. 定义 8 字节对齐 `#[repr(C)] pub struct GcHeader { word: u64 }`（严格锁定无碰撞位域布局）：
   - **Bit 0 (`0x1`) = `is_forwarded`**：当 `word & 1 == 1` 时，`(word & !1)` 即 8 字节对齐转发指针（全 64 位地址无损编码，彻底杜绝高位标签碰撞）。
   - 当 `word & 1 == 0`（正常状态）：
     - `[2:1]` 2-bit 三色标记（`White`/`Gray`/`Black`）
     - Bit 3 `is_old`、Bit 4 `is_large`、Bit 5 `has_finalizer`、Bit 6 `has_external_userdata`、Bit 7 `is_pinned`
     - `[15:8]` `kind: CellKind`（`strum` 映射：`Str`/`Obj`/`Array`/`Func`/`Env`/`Upvalue`/`AccessorPair`/`PropStore`/`ElemStore`/`BigInt`/`ArrayBuf`/`TypedArray`/`Map`/`Set`/`WeakMap`/`WeakSet`/`WeakRef`/`FinalizationReg`/`Proxy`/`Promise`/`Generator`/`RegExp`/`Temporal`/`WasmItem` 等，上限 32）
     - `[47:16]` `byte_len: u32`（8 字节对齐总字节数，非复数命名）
     - `[63:48]` 16-bit 子类内联标志区（直接供 `JsStr` `StrFlag` 与 `JsObj` `ObjFlag` 复用，省去 4–8 字节对象头膨胀！）。
2. 定义零 `dyn` 静态分派协议 `CellOps { trace: fn(*mut GcHeader, &mut Tracer), finalize: Option<fn(*mut GcHeader)> }` 与固定表 `[CellOps; 32]`（按 `CellKind as u8` 索引，由 `rejs_object`/`rejs_vm` 初始化注册），并在 `rejs_macro` 编译期验证 `!needs_drop::<T>()`。
3. 设计 `Nursery`（默认 2 MiB，可配至 4 MiB；原生经 OS `mmap`/`VirtualAlloc` 申请并强校验 `< (1usize << 48)` 地址约束以匹配 `002` `Value`，`#[cfg(miri)]` 下缩为 64 KiB `std::alloc`）：
   - 判断边界 `is_in_nursery(ptr)` 采用 `addr.wrapping_sub(nursery_start) < nursery_len`（兼容可变尺寸）。
   - `alloc_fast(layout_size_aligned: usize)` 仅做 `cursor + size <= end` 检查与指针递增；超过大对象阈值（如 32 KiB）直接路由至老生代/大对象路径。
   - **固定 1 步 Cheney 疏散（Minor GC）**：直接晋升至老生代（无 Survivor 50% 空间浪费）；扫描 VM `reg_buf`、固定页 `HandleScope`、`PersistentTable`、记住集与卡片表脏卡，写入 Bit-0 转发头并原地更新引用（遇老生代不足或接近限额时允许当轮疏散完成后抛 `MemoryLimit`，严禁半疏散返回）；通过解耦后的 `atom_sweep_cb` 通知外部 `AtomTable` 标记与清扫而非强持有 `AtomTable` 为强根；最后 `nursery.cursor = nursery.start` O(1) 回收全部短命对象。
   - **零 `dyn` 根扫描契约**：`rejs_gc` 对 `rejs_vm` 零依赖，根集经纯函数指针 `RootHook { scan_stack: fn(&mut Tracer, opaque: usize), sweep_atom: fn(mark: bool, opaque: usize), opaque: usize }` 注册——VM `reg_buf[0..sp]`、`ShapeTable` 原型表与 Symbol 原子根均由上层注册（`018`/`010`/`003` 对接），缺失注册时 `debug_assert!` 报错而非静默漏根。
4. 设计 **固定页不可移动 `HandleScope`** 与 **`PersistentTable`**：
   - 根句柄池由链式/向量固定页 `Box<[Value; 512]>` 组成，**底层槽位页地址永不重分配移动**（彻底杜绝原 `Vec` 重分配导致 `Local<T>` 与原生 C `RejsVal` 悬垂 UB）；支持 `HandleScope` O(1) 水位弹出与 `EscapeHandleScope` 向上迁移单一返回值。
   - `PersistentTable` 分配带 32-bit `generation` 防 ABA 的持久槽位，同时服务 Rust 宿主与 `rejs_capi`（取代废弃的 `CapiHandleTable`）。
   - **不在 `rejs_gc` 内声明 `#[global_allocator]`**（`rusty_alloc` 仅由二进制入口 `rejs`/`rejs_bench` 启用）。

## 三、相对参考路径

- `./crate/rejs_gc/src/`
- `./skill/rust.md`
- `../git/v8/src/heap/linear-allocation-area.h`（`LinearAllocationArea`：top/limit 双指针 Bump 分配区与 `Allocate` 快路径）
- `../git/v8/src/heap/main-allocator-inl.h`（`MainAllocator::AllocateRaw`：Bump 快路径与 LAB 用尽转慢路径）
- `../git/v8/src/heap/new-spaces.cc`（新生代半空间：线性区 refill、`AllocateRawSlow` 与容量伸缩）
- `../git/v8/src/heap/scavenger.cc`（Minor GC 疏散：根集收集、存活对象拷贝与晋升判定 `Heap::ShouldBePromoted`）
- `../git/v8/src/objects/map-word-inl.h`（`MapWord::FromForwardingAddress`/`IsForwardingAddress`：转发指针编码与原位回写）
- `../git/v8/src/handles/handles.h`（`HandleScope`/`Handle`/`MaybeHandle` 语义：进入/退出/转义）
- `../git/v8/src/handles/handle-scope-implementer.h`（固定块句柄池 `kHandleBlockSize`：对照固定页 `Box<[Value; 512]>`）
- `../git/v8/src/handles/handles.cc`（`HandleScope::DeleteExtensions` 与作用域扩展块管理）
- `../git/v8/src/handles/global-handles.h`（`GlobalHandles` 持久句柄节点：对照 `PersistentTable`）
- `../git/v8/src/heap/factory-inl.h`（`Factory::AllocateRaw`/`NewFillerObject`：分配入口与对齐）
- `../git/brimstone/src/js/runtime/gc/`
- `../git/hermes/doc/GenGC.md`
- `../git/hermes/lib/VM/GCBase.cpp`

## 四、验收标准与执行命令

1. 单元测试覆盖：100 万次短命对象循环分配与 10% 晋升、Bit-0 转发指针全 64 位对齐地址零碰撞测试、`> 32 KiB` 大对象直通老生代、嵌套 `HandleScope` + `EscapeHandleScope` 跨页扩容（> 1000 句柄）经多轮 Minor GC 零悬垂、`RootHook` 解耦根扫描与原子清扫回调。
2. `./miri.sh -p rejs_gc` 验证核心分配与 Cheney 疏散路径零 UB（脚本从仓库外目录以 `--manifest-path` 调用 Miri，绕开 `.cargo/config.toml` 的 `build-std` 与 `+aes`）。**Miri 硬约束**：`ihash` 硬件层是 `aese` 内联汇编，Miri 下直接 abort（实测 ihash 0.2.5 在 aarch64 上即使不加 `+aes` 也会编入），因此 `rejs_gc` 核心路径只用数组/位图/自由链表/函数指针表，不得引入任何哈希表。
3. 运行 `./sh/clippy.sh` 与 `./test.sh` 全绿通过。

## Dev Execution Report
- Runner: claude CLI (default, effort=high)
- Branch: issue/006_gc_arena_nursery
- Elapsed: 1939.0s
- Log: /tmp/reweb/log/dev-006_gc_arena_nursery-20261207-064436.log
- Gates (L1-diff): Gate 1 (fmt + oxlint), Gate 2 (clippy + no-allow + <=800 lines), Gate 3 (feature matrix), Gate 4 (nextest)
- Diff: Cargo.lock                                         | 127 +++-;  crate/rejs_core/Cargo.toml                         |   2 +;  crate/rejs_core/README.mdt                         |   3 +;  crate/rejs_core/examples/atom.rs                   |  37 ++;  crate/rejs_core/i18n/zh/README.md                  |  67 +++;  crate/rejs_core/src/atom.rs                        | 665 +++++++++++++++++++++;  crate/rejs_core/src/lib.rs                         |  10 +-;  crate/rejs_core/src/predefined.rs                  | 474 +++++++++++++++;  crate/rejs_core/tests/atom.rs                      | 460 ++++++++++++++;  crate/rejs_gc/Cargo.toml                           |  12 +;  crate/rejs_gc/README.mdt                           |   3 +;  crate/rejs_gc/examples/basic.rs                    |  41 ++;  crate/rejs_gc/i18n/zh/README.md                    | 101 ++++;  crate/rejs_gc/src/cell.rs                          | 398 ++++++++++++;  crate/rejs_gc/src/error.rs                         |  24 +-;  crate/rejs_gc/src/header.rs                        | 337 +++++++++++;  crate/rejs_gc/src/lib.rs                           | 312 ++++++++++;  crate/rejs_gc/src/nursery.rs                       | 402 +++++++++++++;  crate/rejs_gc/src/root.rs                          | 384 ++++++++++++;  crate/rejs_gc/tests/header.rs                      | 106 ++++;  crate/rejs_gc/tests/heap.rs                        | 182 ++++++;  crate/rejs_gc/tests/root.rs                        | 194 ++++++;  crate/rejs_gc/tests/trace.rs                       | 209 +++++++;  crate/rejs_macro/i18n/zh/README.md                 |   6 +-;  crate/rejs_macro/src/js_builtin.rs                 |  42 +-;  crate/rejs_macro/src/js_object.rs                  |  32 +-;  crate/rejs_macro/src/lib.rs                        |   8 +-;  crate/rejs_macro/tests/gc_trace.rs                 |  76 +--;  crate/rejs_macro/tests/js_builtin.rs               |  13 +;  crate/rejs_macro/tests/js_object.rs                |  29 +;  crate/rejs_macro/tests/match_u32.rs                |  16 +;  crate/rejs_macro/tests/ui/gc_trace_rejects_arc.rs  |  21 +;  .../tests/ui/gc_trace_rejects_arc.stderr           |   5 +;  crate/rejs_macro/tests/ui/gc_trace_rejects_rc.rs   |  21 +;  .../rejs_macro/tests/ui/gc_trace_rejects_rc.stderr |   5 +;  .../rejs_macro/tests/ui/gc_trace_rejects_union.rs  |  20 +;  .../tests/ui/gc_trace_rejects_union.stderr         |   5 +;  crate/rejs_macro/tests/ui/gc_trace_rejects_vec.rs  |  21 +;  .../tests/ui/gc_trace_rejects_vec.stderr           |   5 +;  .../tests/ui/js_builtin_rejects_duplicate_name.rs  |  16 +;  .../ui/js_builtin_rejects_duplicate_name.stderr    |   5 +;  .../tests/ui/js_builtin_rejects_empty_module.rs    |   6 +;  .../ui/js_builtin_rejects_empty_module.stderr      |   5 +;  .../ui/js_builtin_rejects_non_function_item.rs     |   9 +;  .../ui/js_builtin_rejects_non_function_item.stderr |   6 +;  .../ui/js_builtin_rejects_signature_mismatch.rs    |  16 +;  .../js_builtin_rejects_signature_mismatch.stderr   |   8 +;  .../tests/ui/js_object_rejects_duplicate_slot.rs   |  14 +;  .../ui/js_object_rejects_duplicate_slot.stderr     |   6 +;  .../ui/js_object_rejects_generic_zero_size_slot.rs |  14 +;  ...js_object_rejects_generic_zero_size_slot.stderr |  11 +;  .../tests/ui/js_object_rejects_non_tail_slot.rs    |  13 +;  .../ui/js_object_rejects_non_tail_slot.stderr      |   6 +;  .../tests/ui/js_object_rejects_packed.rs           |  12 +;  .../tests/ui/js_object_rejects_packed.stderr       |   5 +;  .../tests/ui/js_object_rejects_zero_size_slot.rs   |  12 +;  .../ui/js_object_rejects_zero_size_slot.stderr     |   5 +;  crate/rejs_unicode/gen/README.md                   |  31 +-;  crate/rejs_unicode/gen/unicode_gen.py              | 222 ++++++-;  crate/rejs_unicode/src/lib.rs                      |  12 +;  crate/rejs_unicode/src/prop.rs                     |  78 ++-;  crate/rejs_unicode/src/prop_name.rs                |  57 ++;  62 files changed, 5336 insertions(+), 108 deletions(-)
