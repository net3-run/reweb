# 075 实现复用 rejs_jit 汇编器的 ARM64/x64 热冷分离代码生成

目标包: `rejs_opt`, `rejs_jit`
目标文件: `crate/rejs_opt/src/{emit.rs,codegen_arm64.rs,codegen_x64.rs}`
前置依赖: `047`, `048`, `074`

## 一、背景与动机

依托 `047` 与 `048` 已经经过逐指令编码校验的 AArch64 与 x86_64 原生汇编器（且两个后端文件 **`codegen_arm64.rs` 与 `codegen_x64.rs` 完全正交，可直接并行开发！**），本单将分配好寄存器的低级 SSA 序列降级为高度紧凑的原生机器码：热循环内纯寄存器运算与裸内存访存，将全部少见的 Side-Exit Deopt 桩分离排放到代码块尾部以最大化 CPU I-Cache 命中率。

## 二、核心设计与规范要求

1. **公共低级代码生成骨架与热冷代码分区（`emit.rs`）**：
   - 将常规热路径（Hot Section）全部连续顺排排放；所有 `DeoptIf` 慢跳统一记录延迟列表，待热循环与退出路径全发射完毕后再统一排放尾部 **Cold Deopt Thunks（仅保存 `deopt_id` 并跳入共用去优化桥）**，杜绝热路径内插大量恢复垃圾代码污染指令缓存。
2. **AArch64 与 x86_64 高密代码降级（`codegen_arm64.rs`, `codegen_x64.rs`）**：
   - 未装箱 `Int32`/`Float64` 循环全寄存器原生 ALU/FP 运算，无 NaN-box 拆装盒开销。
   - **数组与 `TypedArray` 零边界检查直接寻址**：结合 `072` BCE 后，直接按 `[base + idx * 4]` / `[base + idx * 8]` / SIMD 访存加载；对象字段按 `[obj + slot_offset]` 直接读写。
   - **内联 3 指令 Bump-Pointer 分配 + 4 指令卡片写屏障**：仅当对象确实未通过标量替换消除且未触及慢路径限额时内联分配。
   - 序言/尾声与调用安全点严格遵守各自 ABI 与 `074` 生成的 `StackMap` 原生帧布局（GC 可顺调用链精准解析 Callee-Saved 与溢出槽上的活 `GcRef`）。

## 三、相对参考路径

- `./crate/rejs_opt/src/`
- `./crate/rejs_jit/src/asm/`
- `./skill/rust.md`
- `../git/v8/src/maglev/maglev-code-generator.cc`（热路径顺序发射 + 尾部集中发射去优化出口/异常跳板：热冷分离）
- `../git/v8/src/maglev/maglev-code-generator.h`（代码生成器接口与去优化出口记录）
- `../git/v8/src/maglev/maglev-code-gen-state.h`（发射状态：当前块/偏移/标签映射）
- `../git/v8/src/maglev/maglev-assembler.h`（与体系结构无关的机器操作接口）
- `../git/v8/src/maglev/maglev-assembler-inl.h`（压栈/出栈/调用/批量读写内联）
- `../git/v8/src/maglev/maglev-assembler.cc`（通用辅助实现）
- `../git/v8/src/maglev/maglev-pre-regalloc-codegen-processors.h`（分配前把 IR 节点降为体系结构无关的机器操作）
- `../git/v8/src/codegen/x64/macro-assembler-x64.cc`（x64 宏汇编：内存操作数、调用与尾跳）
- `../git/v8/src/codegen/arm64/macro-assembler-arm64.cc`（arm64 宏汇编：内存操作数与远跳中继）
- `../git/v8/src/maglev/maglev-ir.cc`（节点的寄存器约束与发射成对）

## 四、验收标准与执行命令

1. 单元测试与反汇编字节核对：在宿主本机编译发射并直接执行经典循环累加、`RayTrace` 标量替换数学核与 `TypedArray` BCE 循环，检验热循环内机器指令密度且与解释器全等，验证尾部冷桩分离。
2. `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
