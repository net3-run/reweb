# 工期 13：过程宏基础设施、Pre-Parser 懒解析、统一反馈与启动堆快照

补齐从 Brimstone 与 V8 提炼的四项高杠杆基础设施：① `rejs_macro` 零 `dyn` 过程宏（消除 GC Trace / 变长内联槽 / 静态内建表样板代码）；② V8 Pre-Parser 懒跳过未调用函数（攻克 `CodeLoad` 冷启动瓶颈）；③ SpiderMonkey `CacheIR -> Warp` 风格的统一 `FeedbackVector`（打通 Tier-1/2/3 数据通路）；④ 基于 `../git/brimstone/src/brimstone_serialized_heap/` 的 `< 50 µs` 编译期预序列化 Realm 启动堆快照（无需 JIT，iOS `--no-default-features --features snapshot` 同样全速受惠！）。

- 波次：分散并入 W1（`065`）、W3–W4（`066`, `067`）、W5（`068`）并行轨道
- 涉及包：`rejs_macro`、`rejs_parse`、`rejs_bc`、`rejs_vm`、`rejs_snapshot`、`rejs_gc`
- 前置工期：[01_workspace_core](../01_workspace_core/README.md)（`001r1`）、`014`/`016`/`018`、`020`、`028`/`078`
- 下游解锁：[02_gc_object](../02_gc_object/README.md)、[07_async_module](../07_async_module/README.md)、[09_jit_baseline](../09_jit_baseline/README.md)、[14_opt_jit_maglev](../14_opt_jit_maglev/README.md)

## 任务清单

- [../../reviewed/13_macro_snapshot/065_macro_gc_object_builtin.md](../../reviewed/13_macro_snapshot/065_macro_gc_object_builtin.md) 实现 `rejs_macro` 零-`dyn` GC/对象/内建过程宏与 `match_u32!`（包：`rejs_macro`；前置 `001r1`）（**已归档**）
- [../../reviewed/13_macro_snapshot/065r1_macro_test_cleanup.md](../../reviewed/13_macro_snapshot/065r1_macro_test_cleanup.md) 清理 `rejs_macro` 测试中的废话断言并补齐编译期拒绝用例（审查拆卡；包：`rejs_macro`；前置 `065`）（**已归档**）
- [066_parse_preparse_lazy.md](066_parse_preparse_lazy.md) 实现 V8 风格 Pre-Parser 懒跳过与首次调用按需编译（包：`rejs_parse`, `rejs_bc`, `rejs_vm`；前置 `014`, `016`, `018`）
- [067_vm_feedback_cacheir.md](067_vm_feedback_cacheir.md) 实现统一 `FeedbackVector`、线性 `CacheIR` 与 `TieringBudget`（包：`rejs_vm`；前置 `020`）
- [068_snapshot_realm_prebuild.md](068_snapshot_realm_prebuild.md) 实现 `rejs_snapshot` 编译期预序列化 Realm 启动堆快照（`< 50 µs` 启动）（包：`rejs_snapshot`, `rejs_gc`；前置 `028`, `078`）

## 出口验收

1. Pre-Parser 跳过含 1 MB 未执行函数的大脚本解析提速 `>= 3x`；`rejs_snapshot` 启动完整 ES2026 Realm 耗时 `< 50 µs`。
2. `./sh/clippy.sh` 与 `./test.sh` 全绿通过。

## 导航

- [上一工期：12](../12_bench_compat/README.md) | [返回工期总览](../README.md) | [下一工期：14](../14_opt_jit_maglev/README.md)
