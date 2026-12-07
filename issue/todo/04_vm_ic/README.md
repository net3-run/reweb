# 工期 04：寄存器虚拟机、COW Quickening、4-Way PIC 与 MOP/异常系统

实现固定地址寄存器缓冲、`<= 32B` `CallFrame`、优化 Switch/可选 `#[cfg(rejs_tail_call)]` 分派、`HookTable` 无环解耦与 `RealmIntrinsic` 固定表、惰性 COW Quickening（冷零拷贝 `.rjsb` 零 SIGSEGV）、`ValidityCell` 4-Way PIC、完整 MOP/`Proxy` 陷阱分发核、不相交异常区间展开、`EndFinally`、V8 懒栈追踪及 `%eval%`/TDZ/`with`。

- 波次：第 3 波（核心关键路径核心节点）
- 涉及包：`rejs_vm`
- 前置工期：[02_gc_object](../02_gc_object/README.md)、[03_front_compiler](../03_front_compiler/README.md)、[029_regex_engine](../06_builtin_ext/029_regex_engine.md)
- 下游解锁：[05_builtin_core](../05_builtin_core/README.md)、[06_builtin_ext](../06_builtin_ext/README.md)（`030`..`034`）、[07_async_module](../07_async_module/README.md)、[067_vm_feedback_cacheir](../13_macro_snapshot/067_vm_feedback_cacheir.md)、[09_jit_baseline](../09_jit_baseline/README.md)

## 任务清单

- [018_vm_frame_dispatch.md](018_vm_frame_dispatch.md) 实现固定 `reg_buf`、`<=32B CallFrame`、`RealmIntrinsic`/零-`dyn` `HookTable` 与分派器（包：`rejs_vm`；前置 `008`, `010`, `011`, `017`, `029`）
- [019_vm_arith_control_closure.md](019_vm_arith_control_closure.md) 实现运算/BigInt 指令、惰性 COW Quickening、`Construct` 与寄存器 `JsEnv`（包：`rejs_vm`；前置 `018`）
- [020_vm_pic_property.md](020_vm_pic_property.md) 实现 `ValidityCell` 4-Way PIC、`ConstructCache` 与 ECMA-262 13 MOP/`JsProxy` 引擎（包：`rejs_vm`；前置 `019`）
- [021_vm_exception_stack.md](021_vm_exception_stack.md) 实现不相交异常表二分展开、`IteratorClose` 异常优先级与 V8 懒栈追踪（包：`rejs_vm`；前置 `019`）
- [022_vm_eval_strict_var.md](022_vm_eval_strict_var.md) 实现 `%eval%` 身份直/间接求值、`Function` 分离校验、全局 TDZ 与 `with`（包：`rejs_vm`；前置 `020`, `021`）

## 出口验收

1. 纯算法与微基准（`fib`、`nbody`、`sieve`、单态/多态属性读写循环）在 Tier-1 无 JIT 解释器下稳定超越 QuickJS 且对标 Hermes-v1。
2. `./sh/clippy.sh`（严格零告警）与 `./test.sh` 全绿通过。

## 导航

- [上一工期：03](../03_front_compiler/README.md) | [返回工期总览](../README.md) | [下一工期：05](../05_builtin_core/README.md)
