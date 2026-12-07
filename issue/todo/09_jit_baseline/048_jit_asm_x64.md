# 048 实现零依赖手写 x86_64 原生汇编编码器（含 Win64 ABI）

目标包: `rejs_jit`
目标文件: `crate/rejs_jit/src/asm/x64.rs`
前置依赖: `046`

## 一、背景与动机

x86_64（Linux/macOS System V AMD64 与 Windows Microsoft x64）同样需要完整可复用的原生指令编码器，同时供 Tier-2 基线 JIT、Tier-3 `rejs_opt`（`075`）与 `regex_jit`（`077`）共享。本单集中攻克 ModRM/SIB 硬件特例、`ucomisd NaN` 条件标志及 Win64 调用约定保存寄存器的所有细节。

## 二、核心设计与规范要求

1. 定义 `X64Reg(u8)`（`Rax..R15`）、`XmmReg(u8)`（`Xmm0..Xmm15`）、完整条件码 `Cc`（含奇偶/无序标志 **`Jp` / `Jnp`** 处理 **`ucomisd` 遇 `NaN` 置 `ZF=PF=CF=1`**！）与 `LabelId(u32)`。
2. 统一提取 `emit_rex`、`emit_modrm_disp`、`emit_modrm_sib` 辅助函数（彻底覆盖 **`RBP`/`R13` 无偏移需强制编码 `[mod=01, disp8=0]`** 及 **`RSP`/`R12` 基址必须插入 SIB `0x24`** 硬件陷阱！）：
   - 访存 **`reg_base[idx * 8]`**（`mov_rm` / `mov_mr`）、`movzx`/`movsx`、`mov_ri64`、`lea`、`push`/`pop`。
   - ALU：`add`/`sub`/`imul`/`cdq`/`idiv`（精确生成带溢出检测的 `jo`）/位运算/`cmp`/`test`/`mov byte [reg], imm8`（卡片写屏障）。
   - SSE2 `f64`：`movq`/`cvtsi2sd`/`cvttsd2si`/`addsd`/`subsd`/`mulsd`/`divsd`/`ucomisd`。
   - 控制流：`jmp_rel32`、`jcc_rel32`、`call_reg`、`ret` + 前向偏移回填。
3. **双调用约定序言/尾声**：同时实现 System V AMD64 与 **Microsoft x64**（32-byte shadow space + **额外保存/恢复 `XMM6..XMM15` 与 `RDI`/`RSI`**）。

## 三、相对参考路径

- `./crate/rejs_jit/src/`
- `./skill/rust.md`
- `../git/v8/src/codegen/x64/register-x64.h`（`Register`：`rax..r15` 编码与 `rsp`/`rbp` 常量）
- `../git/v8/src/codegen/x64/constants-x64.h`（`Condition` 条件码（含奇偶/溢出）与比例因子枚举）
- `../git/v8/src/codegen/x64/sse-instr.h`（SSE 指令 opcode 表）
- `../git/v8/src/codegen/x64/assembler-x64.h`（`Assembler` 接口：REX/ModRM/SIB 封装与跳转/比较/浮点指令）
- `../git/v8/src/codegen/x64/assembler-x64.cc`（编码实现：REX 前缀与 ModRM/SIB 的 rbp/r13/rsp/r12 特例）
- `../git/v8/src/codegen/x64/assembler-x64-inl.h`（字节/立即数写入内联）
- `../git/v8/src/codegen/x64/macro-assembler-x64.cc`（`MacroAssembler`：Smi 运算溢出检查与 `idiv` 的 0 / `INT_MIN / -1` 防护）
- `../git/v8/src/builtins/x64/builtins-x64.cc`（x64 上的内建序言/尾声：JS 入口跳板与 Win64 非易失寄存器保存）
- `../git/v8/src/execution/x64/frame-constants-x64.h`（x64 JS 帧布局：参数槽与调用者帧指针偏移）
- `../git/v8/src/codegen/x64/interface-descriptors-x64-inl.h`（System V 与 Win64 下各内置的参数寄存器差异）
- `../git/v8/src/diagnostics/disassembler.cc`（x64 反汇编器：对照机器码字节的测试预言机）
- `../git/hermes/lib/VM/JIT/`

## 四、验收标准与执行命令

1. 单元测试逐条比对编码字节序：`RBP`/`R13` 与 `RSP`/`R12` 寻址特例、`R8..R15` REX 扩展、`XMM6..XMM15` Win64 序言/尾声、以及 `ucomisd` `NaN` `Jp` 无序条件分支。
2. `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
