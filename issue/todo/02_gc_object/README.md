# 工期 02：单线程分代 GC 与紧凑对象模型

实现零原子零锁的 Bump-Pointer 新生代、大小分级老生代、卡片表写屏障、两阶段弱引用与外部 Trace 钩子，以及支持 5 种物理布局的 `JsStr`、隐藏类 `Shape` 树、内联槽 `JsObj`、DOM 拦截器与自适应 `JsArray` Elements Kind。

- 波次：第 2 波（与 [03_front_compiler](../03_front_compiler/README.md)、[029_regex_engine](../06_builtin_ext/029_regex_engine.md) 并行）
- 涉及包：`rejs_gc`、`rejs_object`
- 前置工期：[01_workspace_core](../01_workspace_core/README.md)
- 下游解锁：[04_vm_ic](../04_vm_ic/README.md)

## 任务清单

- [006_gc_arena_nursery.md](006_gc_arena_nursery.md) 实现 8 字节堆头、Bump-Pointer 新生代与精确句柄根栈（包：`rejs_gc`；前置 `002`）
- [007_gc_oldgen_barrier.md](007_gc_oldgen_barrier.md) 实现大小分级老生代、512B 卡片表写屏障与增量标记清扫（包：`rejs_gc`；前置 `006`）
- [008_gc_weak_external_hook.md](008_gc_weak_external_hook.md) 实现 Ephemeron 弱引用、WeakRef 与 `miniblink132` 外部 Trace/弱回调钩子（包：`rejs_gc`；前置 `007`）
- [009_object_string_rope.md](009_object_string_rope.md) 实现五布局 `JsStr`（Latin1/UTF-16/Rope/Slice/External）与 SIMD 字符串操作（包：`rejs_object`；前置 `003`, `004`, `005`, `006`）
- [010_object_shape_jsobj.md](010_object_shape_jsobj.md) 实现隐藏类 `Shape` 转移树、4 内联槽 `JsObj` 与索引/命名属性拦截器（包：`rejs_object`；前置 `003`, `007`, `009`）
- [011_object_array_typed_buf.md](011_object_array_typed_buf.md) 实现自适应 Elements Kind `JsArray`、`ArrayBuffer` 与 11 种 `TypedArray`（包：`rejs_object`；前置 `010`）

## 出口验收

1. 新生代快分配内联到 3 条指针递增与边界检查指令；全量 Miri 或压测下移动 GC 指针更新零悬垂。
2. `./sh/clippy.sh` 确认 `rejs_gc` 与 `rejs_object` 零 `Arc`/`Mutex`/`Atomic*`、零 `std` 哈希；`./test.sh` 全绿通过。

## 导航

- [上一工期：01](../01_workspace_core/README.md) | [返回工期总览](../README.md) | [下一工期：03](../03_front_compiler/README.md)
