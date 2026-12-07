# 工期 09：Tier-2 Sparkplug 级零依赖基线 JIT（AArch64 / x86_64）与 OSR

在零外部 JIT 依赖与**严格受可选特性 `jit` 控制（iOS `--no-default-features` 零编入）**的前提下，自底向上手写跨平台安全 W^X 内存池（macOS `MAP_JIT` / Linux `memfd_create` RW+RX 双映射）、AArch64 与 x86_64 汇编器、基于零-`dyn` `JitHookTable` 与 GC 安全点不变式的 1:1 基线 JIT（数据驱动 `CacheIR` 桩 + 内联 3 指令 bump 分配 + 4 指令卡片写屏障 + OSR），直接对齐 V8 Sparkplug 并为 Tier-3 [14_opt_jit_maglev](../14_opt_jit_maglev/README.md) 与 [077_regex_jit_irregexp](../15_regex_jit_v8_parity/077_regex_jit_irregexp.md) 铺路。

- 波次：第 6 波（与 [08_capi_miniblink](../08_capi_miniblink/README.md)、[10_wasm_runtime](../10_wasm_runtime/README.md)、[11_temporal_intl](../11_temporal_intl/README.md) 并行）
- 涉及包：`rejs_jit`、`rejs_vm`、`rejs`
- 前置工期：[04_vm_ic](../04_vm_ic/README.md)、[067_vm_feedback_cacheir](../13_macro_snapshot/067_vm_feedback_cacheir.md)（`050` 依赖 `039` 装配 `rejs`）
- 下游解锁：[14_opt_jit_maglev](../14_opt_jit_maglev/README.md)、[077_regex_jit_irregexp](../15_regex_jit_v8_parity/077_regex_jit_irregexp.md)

## 任务清单

- [046_jit_mem_abi.md](046_jit_mem_abi.md) 实现双映射 W^X 可执行内存、单一 `u64` `JitExit` ABI 与 `JitHookTable`（包：`rejs_jit`；前置 `018`, `019`, `020`）
- [047_jit_asm_arm64.md](047_jit_asm_arm64.md) 实现零依赖手写 AArch64 原生汇编编码器（包：`rejs_jit`；前置 `046`）
- [048_jit_asm_x64.md](048_jit_asm_x64.md) 实现零依赖手写 x86_64 原生汇编编码器（含 Win64 ABI）（包：`rejs_jit`；前置 `046`）
- [049_jit_baseline_compiler.md](049_jit_baseline_compiler.md) 实现 1:1 Sparkplug 基线 JIT、CacheIR 原生桩与内联分配/写屏障（包：`rejs_jit`；前置 `047`, `048`, `067`）
- [050_jit_osr_verify.md](050_jit_osr_verify.md) 实现循环头部 OSR、`rejs` 装配与 `gc-stress` 差分等价测试（包：`rejs_jit`, `rejs`；前置 `039`, `049`）

## 出口验收

1. Tier-2 基线 JIT 吞吐对标 `V8 --no-opt`（Sparkplug），关闭 `jit` 时 `rejs`/`rejs_capi` 零 W^X 与机器码生成符号；AArch64 与 x86_64 下均零告警构建。
2. 解释器与基线 JIT 50+ 差分用例在 `gc-stress` 下 100% 等价；`./sh/clippy.sh` 与 `./test.sh` 全绿通过。

## 导航

- [上一工期：08](../08_capi_miniblink/README.md) | [返回工期总览](../README.md) | [下一工期：10](../10_wasm_runtime/README.md)
