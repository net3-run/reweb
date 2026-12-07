# 工期 04：寄存器虚拟机、Quickening、4-Way PIC 与异常系统

实现连续定址寄存器调用栈帧、支持尾调用（`become`）/Switch 双模分派的主循环、运行时就地字节码 Quickening、4-Way 多态内联缓存（PIC）、零开销 PC 范围异常表、V8 风格懒栈回溯及 `eval`/TDZ/`with` 支持。

- 波次：第 3 波（核心关键路径核心节点）
- 涉及包：`rejs_vm`
- 前置工期：[02_gc_object](../02_gc_object/README.md)、[03_front_compiler](../03_front_compiler/README.md)
- 下游解锁：[05_builtin_core](../05_builtin_core/README.md)、[06_builtin_ext](../06_builtin_ext/README.md)（`030`..`034`）、[07_async_module](../07_async_module/README.md)、[09_jit_baseline](../09_jit_baseline/README.md)

## 任务清单

- [018_vm_frame_dispatch.md](018_vm_frame_dispatch.md) 实现 VM 连续寄存器栈帧、Realm 与尾调用/Switch 双模分派器（包：`rejs_vm`；前置 `008`, `011`, `017`）
- [019_vm_arith_control_closure.md](019_vm_arith_control_closure.md) 实现基础运算控制流指令、运行时 Quickening 与闭包/构造函数语义（包：`rejs_vm`；前置 `018`）
- [020_vm_pic_property.md](020_vm_pic_property.md) 实现 4-Way 多态内联缓存（PIC）与原型负匹配属性访问（包：`rejs_vm`；前置 `019`）
- [021_vm_exception_stack.md](021_vm_exception_stack.md) 实现零成本异常表二分展开、Abrupt Completion 与 V8 懒栈追踪（包：`rejs_vm`；前置 `019`）
- [022_vm_eval_strict_var.md](022_vm_eval_strict_var.md) 实现直接/间接 `eval`、`Function`、全局词法 TDZ 与隔离慢路径 `with`（包：`rejs_vm`；前置 `020`, `021`）

## 出口验收

1. 纯算法与微基准（`fib`、`nbody`、`sieve`、单态属性读写循环）在 Tier 1 解释器下即可稳定超越 QuickJS。
2. `./sh/clippy.sh` 与 `./test.sh` 全绿通过。

## 导航

- [上一工期：03](../03_front_compiler/README.md) | [返回工期总览](../README.md) | [下一工期：05](../05_builtin_core/README.md)
