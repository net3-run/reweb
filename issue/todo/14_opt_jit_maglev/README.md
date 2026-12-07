# 工期 14：Tier-3 Maglev 级 SSA 优化 JIT（`rejs_opt`，可选 `opt-jit`）

实现直面追平并反超 **V8 14.7.0（Maglev/TurboFan）** 的决定性引擎核心——单遍/轻量 CFG-SSA 优化编译器 `rejs_opt`（严格受 Cargo 可选特性 `opt-jit` 隔离，iOS `--no-default-features` 零编入）。参照 Firefox `WarpOracle` + V8 `Maglev` 架构：消费 `067` 冻结 `FeedbackSnapshot` 构建含 `FrameState` 的 SSA 图，连续执行**单/多态函数内联、热点内建降级、全链路 `i32`/`f64` 拆箱与值域分析、GVN/LICM/数组边界检查消除（BCE）、流敏感逃逸分析与标量替换（Allocation Sinking）、双轨线性拆分寄存器分配 + 精确 GC StackMap、ARM64/x64 热冷分离代码生成、以及 Eager/Lazy Deopt + OSR**。

- 波次：第 7 波（与 [12_bench_compat](../12_bench_compat/README.md) 并行或紧随 `050`/`067`）
- 涉及包：`rejs_opt`、`rejs_jit`、`rejs_vm`、`rejs`
- 前置工期：[09_jit_baseline](../09_jit_baseline/README.md)、[067_vm_feedback_cacheir](../13_macro_snapshot/067_vm_feedback_cacheir.md)
- 下游解锁：[079_bench_zoo_v8_parity](../15_regex_jit_v8_parity/079_bench_zoo_v8_parity.md)、[080_fuzzilli_snapshot_suite](../15_regex_jit_v8_parity/080_fuzzilli_snapshot_suite.md)

## 任务清单

- [069_opt_oracle_ssa_graph.md](069_opt_oracle_ssa_graph.md) 实现 WarpOracle 冻结反馈、ValidityCell 订阅与 CFG-SSA 图构建（包：`rejs_opt`；前置 `046`, `067`）
- [070_opt_inlining_builtin.md](070_opt_inlining_builtin.md) 实现 1–4 态函数内联、多帧 `FrameState` 与高频内建 IR 降级（包：`rejs_opt`；前置 `069`）
- [071_opt_type_spec_unbox.md](071_opt_type_spec_unbox.md) 实现类型特化、全链路 `i32`/`f64` 拆箱、值域分析与密集跳转表（包：`rejs_opt`；前置 `069`, `070`）
- [072_opt_gvn_licm_bce.md](072_opt_gvn_licm_bce.md) 实现支配树、GVN 守卫消除、LICM 与归纳变量边界检查消除 BCE（包：`rejs_opt`；前置 `071`）
- [073_opt_escape_scalar_replace.md](073_opt_escape_scalar_replace.md) 实现过程内逃逸分析、标量替换（Allocation Sinking）与虚拟对象物化（包：`rejs_opt`；前置 `071`, `072`）
- [074_opt_regalloc_stackmap.md](074_opt_regalloc_stackmap.md) 实现 GPR/FPR 活跃拆分线性扫描寄存器分配与精确 GC StackMap（包：`rejs_opt`；前置 `072`, `073`）
- [075_opt_codegen_arm64_x64.md](075_opt_codegen_arm64_x64.md) 实现复用 `rejs_jit` 的 ARM64/x64 热冷分离机器码生成与内联分配/屏障（包：`rejs_opt`, `rejs_jit`；前置 `047`, `048`, `074`）
- [076_opt_deopt_osr_verify.md](076_opt_deopt_osr_verify.md) 实现 Eager/Lazy Deopt、虚对象物化、Tier-3 OSR、`rejs` 装配与 `gc-stress` 差分（包：`rejs_opt`, `rejs_vm`, `rejs`；前置 `050`, `075`）

## 出口验收

1. 在 `Richards`/`DeltaBlue`/`RayTrace`/`Crypto`/`NavierStokes`/`Box2D`/`zlib`/`Gameboy` 上直达或超越同机 **V8 14.7.0**（`0.85x–1.20x V8`），编译延迟低于 TurboFan 5 倍以上。
2. 3 层（Interp vs Tier-2 vs Tier-3 + `gc-stress`）全量差分等价 0 偏差；`./sh/clippy.sh` 与 `./test.sh` 全绿通过。

## 导航

- [上一工期：13](../13_macro_snapshot/README.md) | [返回工期总览](../README.md) | [下一工期：15](../15_regex_jit_v8_parity/README.md)
