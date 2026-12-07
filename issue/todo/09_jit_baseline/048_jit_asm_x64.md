# 048 实现零依赖手写 x86_64 原生汇编编码器

目标包: `rejs_jit`
目标文件: `crate/rejs_jit/src/asm/x64.rs`
前置依赖: `046`

## 一、背景与动机

为保障 Windows（`miniblink132` 桌面主力平台）与 Linux x86_64 服务器同样享有 Tier 2 基线 JIT 加速，需手写轻量零依赖 x86_64 指令编码器，覆盖通用整数 ALU、SSE2 双精度标量浮点、REX/ModRM/SIB 寻址以及短/长相对分支回填。

## 二、核心设计与规范要求

1. 定义 `X64Reg(u8)`（`Rax..R15`）、`XmmReg(u8)`（`Xmm0..Xmm15`）、条件码 `Cc` 与 `LabelId(u32)`。
2. 统一提取 `emit_rex`、`emit_modrm_disp`、`emit_modrm_sib` 辅助方法（零重复位拼装逻辑），实现基线 JIT 所需指令：
   - 移动与 64-bit 常量：`mov_rr`、`mov_ri64`、`mov_rm`（`[base + disp32]` 访问 `regs[idx * 8]`）、`mov_mr`、`movzx`/`movsx`、`push`/`pop`、`lea`。
   - ALU（32/64-bit）：`add`/`sub`/`imul`/`cdq_idiv`/`and`/`or`/`xor`/`shl`/`shr`/`sar`/`cmp`/`test`/`jo`（利用 x86 硬件 `OF` 溢出标志零开销检测 `i32` 加减乘溢出！）。
   - SSE2 标量 `f64`：`movq_to_xmm`/`movq_from_xmm`、`cvtsi2sd`/`cvttsd2si`、`addsd`/`subsd`/`mulsd`/`divsd`/`ucomisd`。
   - 控制流：`jmp_rel32`、`jcc_rel32`、`call_reg`、`ret`，支持前向 `Label` 偏移回填（`patch_rel32`）。
3. 注意调用约定适配：同时支持 System V AMD64（Linux/macOS）与 Microsoft x64（Windows 32-byte shadow space 与不同参数寄存器）的极简序言/尾声宏切换。

## 三、相对参考路径

- `./crate/rejs_jit/src/`
- `./skill/rust.md`
- `../git/hermes/lib/VM/JIT/`

## 四、验收标准与执行命令

1. 单元测试逐条比对生成字节码与标准 x86_64 编码（涵盖高位寄存器 `R8..R15` REX.B/R 扩展、负偏移 ModRM、`jo` 溢出分支与 `ucomisd`）。
2. `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
