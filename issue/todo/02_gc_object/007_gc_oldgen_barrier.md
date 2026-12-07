# 007 实现分级老生代、卡片表 + BOT 写屏障与完整 Mark-Remark-Sweep

目标包: `rejs_gc`
目标文件: `crate/rejs_gc/src/{oldgen.rs,card.rs,mark.rs,sweep.rs}`
前置依赖: `006`

## 一、背景与动机

长期存活对象晋升至老生代后需要低碎片、低停顿与绝对内存安全的跨代记忆集管理。针对原规范中“8B 空闲桶容不下 8B header + 8B next_free 指针”、“脏卡无法定位跨卡大对象起点导致读取载荷当堆头”、“`LargeObj` 走普通段卡片公式越界崩溃”以及“增量标记缺少 Remark 与并发 Minor GC 三色守卫”四项 P0 缺陷，本单同步落地工业级修正（后续并在 `078` 增补按页压缩与 `gc-stress` 毒化模式）。

## 二、核心设计与规范要求

1. **大小分级老生代段（`OldSegment` / `OldGen`）**：
   - 每个老生代段为 2 MiB 对齐虚拟内存段（`#[cfg(miri)]` 下缩为 64 KiB `std::alloc`），强制校验范围 `< (1usize << 48)`。
   - 最小分配单元 `MIN_CELL_SIZE = 16`（确保每个空闲单元稳定容纳 `8B GcHeader + 8B next_free`）：Size-Segregated Free List 按 **`16..=512`（步长 8B，63 桶）**、`512..=2048`（步长 64B）与 2 的幂分桶。
   - **段头双表**：头部并排挂载 **512B 卡片表（`card_table`）** 与 **块偏移表 `CardObjectTable`（BOT，`card_obj_offset`）**，分配老生代对象跨过 512B 边界时写入起止偏移（支持对数步长回跳），保证 Minor GC 从任意脏卡精确还原真实 `GcHeader` 起点而绝不解引用字段载荷！
   - 超大对象（`LargeObj`，`is_large == true`）进入独立双向链表，绝不落在 `OldSegment` 卡片地址运算范围。
2. **完整安全的写屏障（`write_barrier`）**：
   - 当往容器写非原始 `Value` 时：
     - 跨代屏障：仅当 `is_old(container) && is_nursery(val)` 时进入冷路径——若 `container.header.is_large()` 成立，加入 **`dirty_large_li` 记忆集**（绝不执行 `addr & SEG_MASK`！）；否则置脏对应段卡片 `card[(addr & SEG_MASK) >> 9] = CARD_DIRTY`。
     - 增量标记屏障（`marking_active`）：压入新值/被覆盖白色对象进 `gray_stack`。
3. **完整增量 Major GC 周期（Incremental Mark -> STW Remark -> Lazy Sweep）**：
   - `mark_step(budget)` 每次增量推进固定字节预算（暂停 **< 1 ms**）。
   - **增量标记期间触发 Minor GC 的强制不变式**：任何晋升进老生代的存活对象强制标为 `Gray` 并压入 `gray_stack`（绝不留白被误收，也绝不直接标黑漏扫子老生代对象）。
   - 标记队列清空后进入 **STW Remark**：重扫 VM 栈/`HandleScope`/`PersistentTable` 脏根 -> 排空 `gray_stack` -> 触发 Ephemeron 不动点（`008`）-> 清理弱引用/外部弱回调 -> 执行 Lazy Sweep 合并相邻空闲块归桶。
4. **内存配额与统计**：提供 `set_memory_limit(limit)`、`set_gc_threshold(threshold)`（禁用 `bytes` 等复数参数名）与 `HeapStat`，超限返回明确 `MemoryLimit` 错误。

## 三、相对参考路径

- `./crate/rejs_gc/src/`
- `./skill/rust.md`
- `../git/v8/src/heap/paged-spaces.cc`（`PagedSpace`：页式老生代的空闲链表分配、扩容与清扫衔接）
- `../git/v8/src/heap/free-list.h`（`FreeListCategory` 尺寸分级桶）
- `../git/v8/src/heap/free-list.cc`（空闲块分类、查找与合并实现）
- `../git/v8/src/heap/heap-write-barrier.cc`（写屏障总入口：分代/标记屏障分派）
- `../git/v8/src/heap/heap-write-barrier-inl.h`（`WriteBarrier` 热路径内联快路径）
- `../git/v8/src/heap/marking-barrier.cc`（标记屏障慢路径：三色着色与灰栈推进）
- `../git/v8/src/heap/remembered-set.h`（`RememberedSet`：记忆集槽位集合接口）
- `../git/v8/src/heap/slot-set.cc`（`SlotSet` 分桶位图与老生代到新生代槽位迭代）
- `../git/v8/src/heap/incremental-marking.cc`（增量标记步骤、预算与推进条件）
- `../git/v8/src/heap/marking.cc`（主标记循环与 `MarkingProgressTracker`）
- `../git/v8/src/heap/mark-compact.cc`（Remark 收尾：根重扫、弱引用清理与清扫启动）
- `../git/v8/src/heap/sweeper.cc`（惰性/并行清扫与空闲链表回填）
- `../git/v8/src/heap/memory-chunk.h`（页标志 `FROM_PAGE`/`TO_PAGE`/`EVACUATION_CANDIDATE` 与元数据布局）
- `../git/v8/src/heap/heap.cc`（`Heap::CollectGarbage` 选路、内存限额与近限额回调）
- `../git/hermes/doc/Hades.md`
- `../git/hermes/lib/VM/gcs/`

## 四、验收标准与执行命令

1. 单元测试与压测覆盖：**跨 512B 卡片边界对象**的脏卡还原测试（验证 BOT）、**向 `LargeObj` 写入新生代指针**的写屏障测试（验证走 `dirty_large_li` 零越界）、**增量标记中途频繁触发 Minor GC** 的并发三色完备性测试、以及 `MemoryLimit` 边界返回。
2. `./miri.sh -p rejs_gc` 验证老生代 16B+ 桶分配、块拆分合并与清扫无 UB（包装脚本绕开 `.cargo/config.toml` 的 `build-std`；同 `006` 约束，Miri 用例路径不得经过 `ihash`）。
3. 运行 `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
