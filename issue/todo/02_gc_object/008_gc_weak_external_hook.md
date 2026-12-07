# 008 实现 Minor/Major Ephemeron、KeepDuringJob 与宿主协同 Trace 协议

目标包: `rejs_gc`
目标文件: `crate/rejs_gc/src/{weak.rs,external.rs}`
前置依赖: `007`

## 一、背景与动机

ECMAScript 要求完备的 `WeakMap`/`WeakSet`/`WeakRef`/`FinalizationRegistry`（含 ES2021 `KeepDuringJob` 与 ES2023 非注册 `Symbol` 弱键）；同时裁剪版 Chromium/Blink 与 Tauri 等 C++ 宿主需要在纯原生 `rejs_capi` 之上安全回收 C++ DOM 节点与 JS 包装器组成的跨语言引用环，通过协同 Trace、`trace_epoch` 防环与 `WeakStep::Scan -> WeakStep::Free` 两阶段弱清理避免析构重入。

## 二、核心设计与规范要求

1. **全代际 Ephemeron（`WeakMap` / `WeakSet`）处理**：
   - Major GC 标记阶段后执行标准 Ephemeron 不动点循环（支持链式 `k1 -> v1(k2) -> v2`）；同时补齐 **Minor GC 专有弱表清理与疏散**：老生代 `WeakMap` 持有 `(old_key -> nursery_val)` 时疏散并更新 `nursery_val` 转发地址；`(nursery_key -> nursery_val)` 中死 key 不被卡片表误强留活（WeakMap 条目写屏障不走强引用卡片扫描，而是纳入 `nursery_weak_li` 统一迭代裁决）。
   - 同时支持对象与 **ES2023 非注册 `Symbol`** 作为 `WeakMap` 键、`WeakSet` 值、`WeakRef` 目标与 `FinalizationRegistry` 注册对象/`unregister_token`。
2. **`WeakRef`（ES2021 `KeepDuringJob`）与 `FinalizationRegistry`**：
   - `Heap::add_to_kept_objects(val)` 与 `Heap::clear_kept_objects()`（供微任务队列在作业边界清空）：不仅 `.deref()`，连 **`new WeakRef(target)` 构造时也必须调用 `add_to_kept_objects`** 防止同轮作业中被提前回收；目标死亡后由单线程 GC **直接清零**为 `Undefined`（严禁原子操作）。
   - `FinalizationRegistry` 严格保持：**`held_value` 为强引用**（必须 Trace 并随 Minor GC 转发更新），**`unregister_token` 与 `target` 为弱引用**（死亡时清理映射并投递回调任务至队列）。
3. **纯原生宿主外部追踪与两阶段弱清理协议（`external.rs`，彻底剥离 QuickJS `JS_*` 历史命名）**：
   - 为带外部 `userdata` 的对象或字符串维护紧凑记录 `ExternalEntry { userdata: *mut c_void, weak_cb: Option<ExternalWeakFn>, trace_epoch: u32 }`：
     - `HostTracer` 回调钩子 `set_external_tracer(cb, opaque)`：在标记/Remark 阶段通知 `rejs_capi` 回调宿主 `trace_host_cb`，宿主通过 `mark_val` / `trace_epoch` 防止 C++/JS 双向引用死循环。
     - **两阶段弱清理**：死亡外部对象先批处理 `WeakStep::Scan`（允许宿主解绑句柄/清空反向指针且严禁销毁槽位与重入 JS），再第二趟批处理 `WeakStep::Free`（真正释放宿主 C++ 内存与外部数据结构）；同样应用于所有携带 `has_finalizer` 的 `External` 字符串与 `ArrayBuffer` 在常规 GC 及 `Heap::drop` 阶段的完整销毁。

## 三、相对参考路径

- `./crate/rejs_gc/src/`
- `./skill/rust.md`
- `../git/v8/src/objects/js-weak-refs.cc`（`JSWeakRef`/`JSFinalizationRegistry` 内部槽与清理调度）
- `../git/v8/src/objects/js-weak-refs.h`（`JSWeakRef`/`JSFinalizationRegistry` 声明与 kept 对象接口）
- `../git/v8/src/objects/ordered-hash-table.cc`（`EphemeronHashTable`：弱键表的插入、重哈希与死亡键清理）
- `../git/v8/src/heap/ephemeron-remembered-set.h`（弱表的跨代记忆集：对照 `nursery_weak_li`）
- `../git/v8/src/heap/marking-visitor-inl.h`（Ephemeron 不动点处理与弱引用 visits）
- `../git/v8/src/heap/weak-object-worklists.cc`（弱对象工作表：各阶段的弱清理次序）
- `../git/v8/src/heap/finalization-registry-cleanup-task.cc`（`FinalizationRegistryCleanupTask`：清理回调投递到任务队列）
- `../git/v8/src/handles/global-handles.cc`（两阶段弱回调：`InvokeFirstPassWeakCallbacks` -> `InvokeSecondPassPhantomCallbacks`）
- `../git/v8/include/v8-weak-callback-info.h`（`WeakCallbackType::kParameter`/`kInternalFields` 与 first/second pass 语义）
- `../git/v8/src/heap/cppgc-js/unified-heap-marking-visitor.cc`（JS 与宿主堆联合标记：协同 Trace 防重入）
- `../git/v8/include/v8-embedder-heap.h`（`EmbedderHeapTracer`：宿主图追踪协议）
- `../git/miniblink132/quickjs/MiniV8Impl.cpp`
- `../git/hermes/doc/GenGC.md`

## 四、验收标准与执行命令

1. 单元测试验证：链式 `WeakMap`、`WeakRef` `KeepDuringJob`（`clear_kept_objects` 前绝不回收，之后立即回收）、Minor GC 下 `(old_key -> nursery_val)` 保活 vs `(nursery_key -> nursery_val)` 回收、`FinalizationRegistry` 弱 `unregister_token` + 强 `held_value`、ES2023 非注册 `Symbol` 弱键，以及 `WeakStep::Scan -> Free` 双向环无重入回收。
2. 运行 `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
