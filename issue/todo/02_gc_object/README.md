# 工期 02：Orinoco 级单线程分代压缩 GC 与 V8 级对象模型

实现零原子零锁的 Bit-0 转发 Bump-Pointer 新生代、Size-Class + Block Offset Table（BOT）老生代、安全 `LargeObj` 写屏障、增量 Mark-Remark-Sweep、`HostTracer` 两阶段弱清理协议；并在 `rejs_object` 实现五布局 `JsStr`、变长尾部内联槽 `JsObj` + V8 Slack Tracking、`FieldRepr` + `ValidityCell` 级联原型守卫、7 钩子 DOM 拦截器、GC 堆内自适应 7 态 `ElemKind`、`Resizable ArrayBuffer`（防 UAF 预留底仓）、12 种 `TypedArray` 与 `JsBigInt` 算术核心。

- 波次：第 2 波（与 [03_front_compiler](../03_front_compiler/README.md)、[029_regex_engine](../06_builtin_ext/029_regex_engine.md) 并行）
- 涉及包：`rejs_gc`、`rejs_object`
- 前置工期：[01_workspace_core](../01_workspace_core/README.md)、[065_macro_gc_object_builtin](../../reviewed/13_macro_snapshot/065_macro_gc_object_builtin.md)（**已归档**）
- 下游解锁：[04_vm_ic](../04_vm_ic/README.md)

## 任务清单

- [../../reviewed/02_gc_object/006_gc_arena_nursery.md](../../reviewed/02_gc_object/006_gc_arena_nursery.md) 实现 Bit-0 转发 8B 堆头、Bump 新生代、固定页 `HandleScope` 与零-`dyn` `CellOps`（包：`rejs_gc`；前置 `002`, `065`）（**已归档**）
- [007_gc_oldgen_barrier.md](007_gc_oldgen_barrier.md) 实现分级老生代、512B 卡片表 + `CardObjectTable`（BOT）与完整 Mark-Remark-Sweep（包：`rejs_gc`；前置 `006`）
- [008_gc_weak_external_hook.md](008_gc_weak_external_hook.md) 实现 Minor/Major Ephemeron、`KeepDuringJob` 与宿主协同 Trace/两阶段弱清理钩子（包：`rejs_gc`；前置 `007`）
- [009_object_string_rope.md](009_object_string_rope.md) 实现 16B 头五布局 `JsStr`（跨编码哈希一致与 `Rope` 转发展平）（包：`rejs_object`；前置 `003`, `004`, `005`, `007`, `008`, `065`）
- [010_object_shape_jsobj.md](010_object_shape_jsobj.md) 实现变长内联槽 `JsObj` + Slack Tracking、`ValidityCell`/`FieldRepr` `Shape`、7 钩子拦截器与 `JsBigInt`/特殊细胞（包：`rejs_object`；前置 `003`, `007`, `008`, `009`）
- [011_object_array_typed_buf.md](011_object_array_typed_buf.md) 实现 GC 堆 7 态 `ElemKind` `JsArray`、防 UAF 可调 `ArrayBuffer` 与 12 种 `TypedArray`（包：`rejs_object`；前置 `008`, `010`）

## 出口验收

1. 新生代快分配内联到 3 条指针递增与边界检查指令；全量 Miri 与压测下移动 GC 指针更新零悬垂、零泄漏。
2. `./sh/clippy.sh` 确认 `rejs_gc` 与 `rejs_object` 零 `Arc`/`Weak`/`Mutex`/`Atomic*`、零 `std` 哈希；`./test.sh` 全绿通过。

## 导航

- [上一工期：01](../01_workspace_core/README.md) | [返回工期总览](../README.md) | [下一工期：03](../03_front_compiler/README.md)
