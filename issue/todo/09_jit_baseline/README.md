# 工期 09：零依赖手写基线 JIT（AArch64 / x86_64）与 OSR

在零外部 JIT 依赖的前提下，自底向上手写 W^X 可执行内存分配器、AArch64 与 x86_64 原生指令编码器、1:1 字节码基线 JIT 编译器（内联 `i32`/`f64`/密集数组/4-Way PIC 快路径与去优化），以及热点循环栈上替换（OSR），使核心计算与面向对象基准达到 QuickJS 的 6 倍以上并显著超越 Hermes 解释器。

- 波次：第 6 波（与 [08_capi_miniblink](../08_capi_miniblink/README.md)、[10_wasm_runtime](../10_wasm_runtime/README.md)、[11_temporal_intl](../11_temporal_intl/README.md) 并行）
- 涉及包：`rejs_jit`、`rejs_vm`
- 前置工期：[04_vm_ic](../04_vm_ic/README.md)、[07_async_module](../07_async_module/README.md)
- 下游解锁：[12_bench_compat](../12_bench_compat/README.md)

## 任务清单

- [046_jit_mem_abi.md](046_jit_mem_abi.md) 实现 W^X 可执行内存管理、固定寄存器 ABI 与热点计数器（包：`rejs_jit`；前置 `018`, `039`）
- [047_jit_asm_arm64.md](047_jit_asm_arm64.md) 实现零依赖手写 AArch64 原生汇编编码器（包：`rejs_jit`；前置 `046`）
- [048_jit_asm_x64.md](048_jit_asm_x64.md) 实现零依赖手写 x86_64 原生汇编编码器（包：`rejs_jit`；前置 `046`）
- [049_jit_baseline_compiler.md](049_jit_baseline_compiler.md) 实现 1:1 基线 JIT 编译、内联 PIC 桩与精确去优化（包：`rejs_jit`；前置 `020`, `047`, `048`）
- [050_jit_osr_verify.md](050_jit_osr_verify.md) 实现循环头部 OSR 接入与解释器/JIT 全量差分等价测试（包：`rejs_jit`, `rejs_vm`；前置 `049`）

## 出口验收

1. 在 AArch64（Apple Silicon）与 x86_64 宿主下均能无告警编译运行；关闭 `jit` 特性时 `rejs_vm` 零额外体积与依赖。
2. 解释器与基线 JIT 差分测试 100% 一致；`./sh/clippy.sh` 与 `./test.sh` 全绿通过。

## 导航

- [上一工期：08](../08_capi_miniblink/README.md) | [返回工期总览](../README.md) | [下一工期：10](../10_wasm_runtime/README.md)
