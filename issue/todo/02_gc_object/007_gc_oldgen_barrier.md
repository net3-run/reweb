# 007 实现大小分级老生代、512B 卡片表写屏障与增量标记清扫

目标包: `rejs_gc`
目标文件: `crate/rejs_gc/src/{oldgen.rs,card.rs,mark.rs,sweep.rs}`
前置依赖: `006`

## 一、背景与动机

长期存活的对象（原型链、函数字节码、Shape、大数组、DOM 包装器）从新生代晋升至老生代后需要低碎片、低暂停的管理。参考 Hermes `Hades` 的大小分级空闲链表与卡片表机制，并在单线程前提下剔除全部锁与原子写屏障，打造极低开销的老生代分配器与增量三色标记清扫器。

## 二、核心设计与规范要求

1. **大小分级老生代段（`OldSegment` / `OldGen`）**：
   - 每个老生代段为固定尺寸（如 2 MiB 对齐段），头部挂载该段的空闲位图与 **512B 粒度卡片表（Card Table）**。
   - 空闲链表按对象大小严格分级（Size-Segregated Free List）：`8..=512` 字节按 8 字节步长分 64 个桶，`512..=2048` 按 64 字节分桶，更大块按 2 的幂分桶，分配时优先从最接近尺寸桶弹出，O(1) 满足常规对象分配，无紧凑移动开销。
   - 超大对象（如大 `ArrayBuffer` 包装器、长字符串）进入独立双向链表，直接由分配器托管并计入堆配额。
2. **零原子卡片表写屏障（`write_barrier`）**：
   - 当往老生代对象槽位写入新生代 `Value`（或增量标记进行期间向黑色对象写入未标记白色对象）时，执行无分支快路径：
     - `is_old_ptr(container)` 且 `is_nursery_ptr(val)` -> 计算段内卡片索引 `card[(addr & SEG_MASK) >> 9] = CARD_DIRTY`（单条字节存储指令，无锁无原子）。
     - 若处于增量标记阶段（`marking_active`），同时将被覆盖或新写入的白色对象推入 `gray_stack`（Dijkstra/Yuasa 混合屏障保证三色不变式）。
3. **增量三色标记与按需清扫（Major GC）**：
   - 维持 `White`/`Gray`/`Black` 状态机；`mark_step(budget_bytes)` 每次推进固定扫描工作量（例如 16 KiB 对象图），将单次标记停顿控制在 **< 1 ms**；若老生代占用超过阈值，同步完成剩余标记并进入分段惰性清扫（Lazy Sweep），将相邻空闲块合并回对应 Size-Class 桶。
4. **内存配额与可观测统计**：
   - 支持 `set_memory_limit(bytes)`、`set_gc_threshold(bytes)` 与 `HeapStat { nursery_used, old_used, total_allocated, minor_count, major_count, max_pause_ns }`，超出内存限制时返回明确 `MemoryLimit` 错误而非 `panic`。

## 三、相对参考路径

- `./crate/rejs_gc/src/`
- `./skill/rust.md`
- `../git/hermes/doc/Hades.md`
- `../git/hermes/lib/VM/gcs/`

## 四、验收标准与执行命令

1. 编写高晋升率、跨代老指新引用（验证卡片表精确捕捉与清理脏卡）、增量标记中途写屏障压测与内存超限返回测试。
2. 运行 `cargo +nightly miri test -p rejs_gc` 验证老生代分级分配、块拆分合并与清扫无内存越界与别名 UB。
3. 运行 `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
