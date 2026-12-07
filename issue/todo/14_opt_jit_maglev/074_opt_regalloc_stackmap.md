# 074 实现双轨活跃拆分寄存器分配与精确 GC StackMap

目标包: `rejs_opt`
目标文件: `crate/rejs_opt/src/{liveness.rs,regalloc.rs,stackmap.rs}`
前置依赖: `072`, `073`

## 一、背景与动机

与 `rejs_jit` 基线 JIT（总是将值写回 `reg_buf` 内存）截然不同，Tier-3 `rejs_opt` 的热循环变量与未装箱 `i32`/`f64`/指针全速留在物理 **GPR 与 FPR 硬件寄存器** 中不写内存！这就要求编译器在跨过任意可能触发 Minor/Major GC 的调用或分配安全点时，必须生成**绝对精确的 `StackMap`（位图标明哪些物理 GPR 与原生栈溢出槽当前正持有需要 GC 扫描与转发更新的 `GcRef` / `Tagged Value`，而绝不能误把未装箱 `i32`/`f64` 裸值当指针解引用！）**。

## 二、核心设计与规范要求

1. **稀疏活跃区间与环回边延伸（`liveness.rs`）**：
   - 计算全 SSA 图按逆后序线性化（RPO）后的精确生存期区间 `[start, end]`（处理循环头 `Phi` 与回边活跃间隙，记录每次使用期望寄存器类与固定寄存器约束）。
2. **双轨线性扫描 + 活跃区间拆分寄存器分配（`regalloc.rs`）**：
   - **GPR 池**（保存指针、`Tagged Value` 与未装箱 **`Int32`**）与 **FPR 池**（保存未装箱 **`Float64`**）分别独立执行带拆分（Live-Range Splitting）的线性扫描分配与空洞合并，优先利用 Callee-Saved 寄存器跨越内建/慢路径调用并最小化溢出移动（`MoveResolver` 正确破除并行拷贝循环如 `(R1, R2) = (R2, R1)`）。
   - 记录每个原生溢出槽的类型标记（`Tagged`/`Int32`/`Float64`），禁止把 `Float64` 槽纳入指针扫描。
3. **精确 GC StackMap 与 Deopt 位置表（`stackmap.rs`）**：
   - 在每个 `Safepoint`（函数调用、内联分配慢路径、`Deopt` 边前）记录紧凑 `SafepointEntry { native_pc_offset: u32, gpr_gc_mask: u32, spill_slot_gc_bitset: ... }`（区分纯原始未装箱寄存器与含 `GcPtr` 寄存器/栈槽！）以及每处 `Deopt` 点的 **`DeoptLocation` 映射（说明某逻辑虚拟寄存器当前是在 GPR `Xn`、FPR `Dn`、固定栈槽还是纯常量中，配合 `VirtualObjectDesc`）**。

## 三、相对参考路径

- `./crate/rejs_opt/src/`
- `./skill/rust.md`
- `../git/v8/src/maglev/maglev-regalloc.cc`（通用/浮点双轨寄存器分配：活跃区间、溢出与提示）
- `../git/v8/src/maglev/maglev-regalloc.h`（寄存器分配器接口）
- `../git/v8/src/maglev/maglev-regalloc-data.h`（寄存器状态与溢出槽）
- `../git/v8/src/maglev/maglev-regalloc-node-info.h`（每节点的寄存器/栈位结果）
- `../git/v8/src/maglev/maglev-register-frame-array.h`（帧内寄存器值数组）
- `../git/v8/src/maglev/maglev-code-generator.cc`（并行 move 解析与安全点表构建）
- `../git/v8/src/codegen/maglev-safepoint-table.cc`（Maglev 安全点表）
- `../git/v8/src/codegen/maglev-safepoint-table.h`（安全点表读取接口与位图布局）
- `../git/v8/src/codegen/safepoint-table.cc`（通用安全点表：寄存器位图/栈槽位图）
- `../git/v8/src/codegen/aligned-slot-allocator.cc`（按值宽度分配对齐帧槽）
- `../git/v8/src/compiler/backend/register-allocator.cc`（TurboFan 寄存器分配：活跃区间拆分与线性扫描）
- `../git/v8/src/compiler/backend/register-allocator.h`（活跃区间结构）
- `../git/v8/src/compiler/backend/gap-resolver.cc`（并行 move 的环破解 = 对照 `MoveResolver`）
- `../git/v8/src/compiler/backend/register-allocator-verifier.cc`（分配结果的数据流校验器）
- `../git/v8/src/compiler/backend/instruction.h`（指令操作数：寄存器/栈槽/立即数/分配前）
- `../git/v8/src/codegen/reglist.h`（寄存器位集运算）
- `../git/firefox/js/src/jit/{BacktrackingAllocator.h,Snapshots.h}`

## 四、验收标准与执行命令

1. 单元测试验证：`MoveResolver` 交换循环破除正确；同时存活超过可用物理寄存器数（如 24 个活变量、`i32` + `f64` + `GcPtr` 混用）强制溢出与拆分后，验证所有 `Safepoint` 的 `StackMap` 精确仅覆盖 `Tagged/GcPtr` 位置、绝不漏标也绝不误扫裸整数/浮点！
2. `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
