# 078 实现老生代按页增量压缩、LargeObjSpace、ReadOnlySpace 与 gc-stress

目标包: `rejs_gc`
目标文件: `crate/rejs_gc/src/{compact.rs,large_space.rs,readonly_space.rs,stress.rs}`
前置依赖: `007`, `008`

## 一、背景与动机

查看 [zoo.js.org](https://zoo.js.org/) V8 14.7.0 得分分布，**`SplayLatency`（128,375）** 与 Web Tooling（TS/Babel/ESLint 大长寿对象交替分配）高度敏感于老生代碎片与单次 GC 停顿；此外 `rejs_snapshot`（`068`）要求零扫描不可变 `ReadOnlySpace`，而 `../git/brimstone/src/js/runtime/gc/heap.rs` 的 `gc_stress_test` 毒化模式则是提前抓出移动 GC 与 JIT StackMap 漏根的最强利器！

## 二、核心设计与规范要求

1. **老生代按页增量标记-压缩（`compact.rs`）**：
   - 在 `007` 大小分级空闲链表之上，为每个 2 MiB `OldSegment` 内 64 KiB **Page** 追踪存活字节数（`live_byte`）：
     - 碎片率超阈值（如存活率 `< 40%`）的稀疏页选入 Evacuation Candidates，在增量清扫阶段将少量候选页内活对象增量迁移至高密度页并更新 Remembered Set / 指针与 BOT（单步受预算约束，控制 **`P99` 停顿远低于 V8 `SplayLatency`**！），完整释放整张空闲 OS 物理页 (`madvise(MADV_DONTNEED)`)。
2. **`LargeObjSpace` 与 `ReadOnlySpace`（`large_space.rs`, `readonly_space.rs`）**：
   - **`LargeObjSpace`**：独立管理 `> 32 KiB` 大数组/大 `TypedArray`/大字符串，永不搬移，受写屏障 `dirty_large_li` 精确跟踪，Major Sweep 直接归还 OS 虚存页。
   - **`ReadOnlySpace`**：承接 `068` `rejs_snapshot` 映射的不可变 `Shape`/内建代码/`JsStr` 与常量，标记期与写屏障 O(1) 位区间跳过（零扫描、零写屏障、多 `Realm` 只读零拷贝共享）。
3. **`gc-stress` 毒化自检特性（`stress.rs`）**：
   - 借鉴 Brimstone：启用 Cargo feature `gc-stress` 时，每次堆分配均强制触发完整 Minor GC（并按配置周期触发增量 Major 压缩）且用 **`0x01` 毒字节彻底覆写所有已释放老生代与新生代旧半区**——任意一处漏掉的 `HandleScope` 根、遗漏写屏障或错误 `StackMap` 将立刻暴露而非潜伏！

## 三、相对参考路径

- `./crate/rejs_gc/src/`
- `./skill/rust.md`
- `../git/v8/src/heap/mark-compact.cc`（`CollectEvacuationCandidates`：按页存活率选疏散候选；疏散与指针更新）
- `../git/v8/src/heap/mark-compact.h`（`MarkCompactCollector`：阶段枚举与疏散候选页列表）
- `../git/v8/src/heap/evacuation-allocator.cc`（疏散目标空间的分配器）
- `../git/v8/src/heap/evacuation-verifier.cc`（疏散后活对象位置与指针更新校验）
- `../git/v8/src/heap/sweeper.cc`（增量/并发清扫与空闲链表回填、可释放页判定）
- `../git/v8/src/heap/large-spaces.cc`（大对象空间：大对象页直通与清扫）
- `../git/v8/src/heap/large-page.h`（一页一对象的大对象页）
- `../git/v8/src/heap/read-only-spaces.cc`（只读页共享、标记期 O(1) 跳过）
- `../git/v8/src/heap/read-only-heap.cc`（只读堆：多 isolate 共享）
- `../git/v8/src/heap/read-only-promotion.cc`（只读晋升判定）
- `../git/v8/src/heap/memory-chunk.h`（页标志与元数据布局、标记位图）
- `../git/v8/src/heap/mutable-page.h`（页元数据：存活字节、记忆集与活跃系统页）
- `../git/v8/src/heap/heap-layout.h`（按页标志的 O(1) 空间判定：新生代/只读空间）
- `../git/v8/src/heap/zapping.cc`（调试态毒化空闲内存）
- `../git/v8/src/heap/stress-scavenge-observer.cc`（按分配步长强制 Minor GC）
- `../git/v8/src/heap/allocation-observer.cc`（分配路径上的压测观察器）
- `../git/v8/src/heap/base/active-system-pages.cc`（向 OS 归还物理页）
- `../git/v8/src/heap/marking-progress-tracker.h`（增量标记进度跟踪与预算估计）
- `../git/brimstone/src/js/runtime/gc/{heap.rs,garbage_collector.rs}`

## 四、验收标准与执行命令

1. 运行 `cargo test -p rejs_gc --features gc-stress` 全绿通过（验证全部 GC/对象/弱引用测试在极苛刻每分配必回收+全毒化环境下 0 UAF）。
2. 模拟 `Splay` 高压长寿平衡树插入删除循环，验证稀疏页碎片自动压缩归还物理页且 P99 单次暂停控制在亚毫秒级。
3. `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
