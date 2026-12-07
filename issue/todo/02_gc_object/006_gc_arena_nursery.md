# 006 实现 8 字节堆头、Bump-Pointer 新生代与精确句柄根栈

目标包: `rejs_gc`
目标文件: `crate/rejs_gc/src/{lib.rs,header.rs,nursery.rs,root.rs,cell.rs}`
前置依赖: `002`

## 一、背景与动机

QuickJS 对每个堆对象调用 `malloc`/`free` 并维护 `ref_count`，导致短生命周期对象（闭包、中间数组、临时字符串）产生巨额分配开销；而 Hermes 的 `Hades` 为支持后台线程引入了原子 CAS 与互斥锁。`rejs` 立足单线程隔离上下文，在 `rejs_gc` 中实现完全无锁、无原子、8 字节对齐的 Bump-Pointer 新生代，使短命对象分配降至 3 条机器指令并在 Minor GC 中零成本整体丢弃死亡对象。

## 二、核心设计与规范要求

1. 定义 8 字节对齐 `#[repr(C)] pub struct GcHeader { word: u64 }`：
   - 位段布局（禁止使用原子指令）：
     - `kind: CellKind`（8 bit：`Str`, `Obj`, `Array`, `Func`, `Env`, `BigInt`, `ArrayBuf`, `TypedArray`, `Map`, `Set`, `WeakMap`, `WeakRef`, `Shape`, `ProtoData` 等，使用 `strum` 映射）。
     - `mark_gen_flag: u8`（2-bit 颜色 `White/Gray/Black`、1-bit `is_old`、1-bit `is_forwarded`、1-bit `has_finalizer`、1-bit `has_external_userdata`）。
     - `size_bytes: u32`（8 字节对齐对象总字节数，或转发状态下低位编码 `forwarded_ptr`）。
   - 转发状态：当 `is_forwarded` 置位时，整个 `word` 高位保存新地址（8 字节对齐保留低 3 位做标签），避免额外指针表开销。
2. 设计 `Nursery`（默认 2 MiB，可通过配置扩至 4 MiB，按固定对齐块分配以便 `addr >> 9` 直接索引卡片表，且 4 MiB 对齐可用位掩码直接判断 `is_in_nursery(ptr)`）：
   - `alloc_fast(layout_size_aligned: usize) -> Option<NonNull<GcHeader>>`：`ptr + size <= end` 则递增 `cursor` 并返回，纯顺序局部性且无空闲链表遍历。
   - 若请求字节数大于大对象阈值（如 32 KiB），直接路由到大对象/老生代路径，避免占满新生代。
3. 实现 **Cheney 广度优先疏散（Minor GC）**：
   - 扫描全部根集（VM 寄存器栈、`RootStack`、`AtomTable` 活跃字符串、`CapiHandleTable` 强引用根、跨代记忆集/卡片表脏卡），将可达新生代对象疏散至老生代（或可选 Survivor 空间，简化 1 次晋升减半拷贝次数），在原位置写入转发指针并就地修补所有 `Value` / `GcPtr` 引用。
   - 疏散完成后仅需将 `nursery.cursor = nursery.start`，O(1) 回收全部死亡短命对象。
4. 设计精确句柄根栈 `RootStack` 与 RAII 作用域 `RootScope<'a>`、`Root<T>`：
   - 参考 Hermes `Locals` + `PinnedValue` 设计，Rust 侧跨越可能触发 GC 的调用时通过 `RootScope` 在连续向量中固定槽位；栈帧退出 O(1) 弹出，防止移动 GC 悬垂指针。
   - 堆分配器底层接入 `rusty_alloc`（遵循 `./skill/rust.md`），并确保 `Heap` 标记 `!Send + !Sync`。

## 三、相对参考路径

- `./crate/rejs_gc/src/`
- `./skill/rust.md`
- `../git/hermes/doc/GenGC.md`
- `../git/hermes/lib/VM/GCBase.cpp`

## 四、验收标准与执行命令

1. 单元测试模拟 100 万次短命对象循环分配与 10% 存活对象晋升，验证无内存泄漏、转发指针去重（同一对象多引用只拷贝一次）与 `RootScope` 自动更新。
2. 使用 `cargo +nightly miri test -p rejs_gc` 验证核心新生代分配与 Cheney 疏散路径无未定义行为（UB）。
3. 运行 `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
