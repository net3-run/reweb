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
4. 设计 **固定页不可移动 `HandleScope`** 与 **`PersistentTable`**：
   - 根句柄池由链式/向量固定页 `Box<[Value; 512]>` 组成，**底层槽位页地址永不重分配移动**（彻底杜绝原 `Vec` 重分配导致 `Local<T>` 与原生 C `RejsVal` 悬垂 UB）；支持 `HandleScope` O(1) 水位弹出与 `EscapeHandleScope` 向上迁移单一返回值。
   - `PersistentTable` 分配带 32-bit `generation` 防 ABA 的持久槽位，同时服务 Rust 宿主与 `rejs_capi`（取代废弃的 `CapiHandleTable`）。
   - **不在 `rejs_gc` 内声明 `#[global_allocator]`**（`rusty_alloc` 仅由二进制入口 `rejs`/`rejs_bench` 启用）。

## 三、相对参考路径

- `./crate/rejs_gc/src/`
- `./skill/rust.md`
- `../git/brimstone/src/js/runtime/gc/`
- `../git/hermes/doc/GenGC.md`
- `../git/hermes/lib/VM/GCBase.cpp`

## 四、验收标准与执行命令

1. 单元测试覆盖：100 万次短命对象循环分配与 10% 晋升、Bit-0 转发指针全 64 位对齐地址零碰撞测试、`> 32 KiB` 大对象直通老生代、嵌套 `HandleScope` + `EscapeHandleScope` 跨页扩容（> 1000 句柄）经多轮 Minor GC 零悬垂、`AtomTable` 解耦清扫回调。
2. `cargo +nightly miri test -p rejs_gc` 验证核心分配与 Cheney 疏散路径（不调用含 AES 的 `ihash` 或走 `#[cfg(miri)]` 路径，按独立 Miri 参数绕开 `.cargo/config.toml` 的 `build-std`）零 UB。
3. 运行 `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
