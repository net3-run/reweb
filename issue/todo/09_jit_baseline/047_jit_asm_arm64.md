# 047 实现零依赖手写 AArch64 原生汇编编码器

目标包: `rejs_jit`
目标文件: `crate/rejs_jit/src/asm/arm64.rs`
前置依赖: `046`

## 一、背景与动机

Apple Silicon（macOS ARM64）与 ARM64 服务器是 `rejs` 在 `zoo.js.org` 冲刺第一的主力架构。手写强类型 32-bit 定长 AArch64 编码器不仅支撑 Tier-2 Sparkplug 基线 JIT，后续也被 `rejs_opt`（`075`）与 `regex_jit`（`077`）直接复用。本单显式封堵 `SP`/`XZR` 编码碰撞、`tbz` ±32 KiB 跳距溢出与 Linux ARM64 I-Cache 等所有硬件坑点。

## 二、核心设计与规范要求

1. **强类型分离 `SP` 与 `XZR`**：
   - `ArmReg` 编码必须用独立构造/类型区分通用寄存器、**栈指针 `SP`** 与 **零寄存器 `XZR`**（两者机器码同为 31 但语义随指令截然不同，编译器静态防混用！），配合 `ArmFReg(u8)`（`D0..D31`）与包含无序 `NaN` 浮点条件码的 `Cond`。
2. **完整指令编码与长偏移保护**：
   - 数据与 64-bit 常量：**`movz` / `movk`** 4 条以内构造任意 64 位慢路径绝对地址或 NaN-box 常量（禁止对跨块绝对慢路径地址使用仅有 ±1 MiB 范围的 `adr`！）。
   - 算术/逻辑/位操作：`add`/`adds`/`sub`/`subs`/`mul`/`sdiv`/`and`/`ands`/`orr`/`eor`/`lsl`/`lsr`/`asr`/`ubfx`/`bfi`/`sxtw`/`cmp`/`tst`。
   - 内存访存：`ldr`/`str`（access **`reg_base[idx * 8]`**，当 `idx >= 4096` 超出比例无符号立即数上限时自动降级 `movz + reg-offset ldr`！）、`ldp`/`stp`（强校验 16B 栈对齐）、`ldrb`/`strb`/`strb [base, idx]`（供卡片表写屏障使用！）。
   - 双精度 `f64`：`fmov`/`scvtf`/`fcvtzs`/`fadd`/`fsub`/`fmul`/`fdiv`/`fcmp`（正确区分 `NaN` 无序条件）。
   - 控制流与安全跳转回填：针对 **`tbz`/`tbnz` 仅 ±32 KiB 跳距限制**，冷慢路径远跳统一使用 `tst + b.ne`（±1 MiB）或自动生成中继跳转桩（Veneer），`b`/`b_cond`/`cbz`/`cbnz`/`blr`/`ret` 维护前向回填表。

## 三、相对参考路径

- `./crate/rejs_jit/src/`
- `./skill/rust.md`
- `../git/v8/src/codegen/arm64/register-arm64.h`（`Register`/`CPURegister` 与 SP/XZR 的编码区分）
- `../git/v8/src/codegen/arm64/utils-arm64.h`（指令位域工具）
- `../git/v8/src/codegen/arm64/instructions-arm64.h`（AArch64 指令编码常量：各指令的 opcode/位域掩码）
- `../git/v8/src/codegen/arm64/instructions-arm64-constants.cc`（指令掩码/值表与位移字段定义）
- `../git/v8/src/codegen/arm64/constants-arm64.h`（条件码 `Condition` 与移位类型枚举）
- `../git/v8/src/codegen/arm64/assembler-arm64.h`（`Assembler` 接口：`movz/movk/ldr/str/stp/tbz/b.cond` 等）
- `../git/v8/src/codegen/arm64/assembler-arm64.cc`（编码实现：SP 的特殊处理、跳转范围检查与 veneer 发射）
- `../git/v8/src/codegen/arm64/assembler-arm64-inl.h`（指令写入内联）
- `../git/v8/src/codegen/arm64/macro-assembler-arm64.cc`（`MacroAssembler`：算术/访存/比较与尾调用）
- `../git/v8/src/codegen/arm64/decoder-arm64.h`（指令解码器：自检编码正确性）
- `../git/v8/src/codegen/arm64/decoder-arm64.cc`（逐指令解码实现）
- `../git/v8/src/diagnostics/disassembler.cc`（反汇编器：对照机器码字节的测试预言机）
- `../git/v8/src/builtins/arm64/builtins-arm64.cc`（AArch64 上的内建序言/尾调用）
- `../git/hermes/lib/VM/JIT/`

## 四、验收标准与执行命令

1. 单元测试逐条比对生成 32-bit `u32` 机器码与官方 ARMv8 汇编解码一致，重点涵盖：`SP` vs `XZR` 区别、`reg_idx >= 4096` 溢出口径、`> 32 KiB` 大偏移冷跳转回填、`movz/movk` 64-bit 地址调用、以及本机生成循环累加+浮点 `fcmp NaN` 调用验证。
2. `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
