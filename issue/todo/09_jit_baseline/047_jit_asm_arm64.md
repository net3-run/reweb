# 047 实现零依赖手写 AArch64 原生汇编编码器

目标包: `rejs_jit`
目标文件: `crate/rejs_jit/src/asm/arm64.rs`
前置依赖: `046`

## 一、背景与动机

Apple Silicon（macOS ARM64）与移动端/Linux ARM64 是 `rejs` 的核心目标平台。手写紧凑的 32-bit 定长 AArch64 指令编码器仅需数百行强类型 Rust 代码，编译开销趋近于零，并能为 NaN-boxing 位掩码检测、`i32` 溢出跳转（`adds`/`b.vs`）和双精度浮点生成最精简的机器指令。

## 二、核心设计与规范要求

1. 定义强类型寄存器枚举 `ArmReg(u8)`（`X0..X30`/`SP`/`XZR`）与浮点寄存器 `ArmFReg(u8)`（`D0..D31`）、条件码 `Cond`（`Eq`/`Ne`/`Lt`/`Le`/`Gt`/`Ge`/`Vs`/`Vc`/`Hi`/`Ls`）及标签 `LabelId(u32)`。
2. 实现基线 JIT 所需全部精简编码指令（严格查 ARMv8-A 手册位域，编译期 `const` 辅助掩码校验寄存器范围）：
   - 数据移动与宽立即数构造：`mov_reg`、`movz`/`movk`（16-bit 分段加载 64-bit NaN-box 标签常量或绝对慢路径地址）、`adr`。
   - 整数与位运算（32/64-bit）：`add`/`adds`/`sub`/`subs`/`mul`/`sdiv`/`and`/`ands`/`orr`/`eor`/`lsl`/`lsr`/`asr`/`ubfx`/`bfi`/`sxtw`/`cmp`/`tst`。
   - 内存访存：`ldr`/`str`（带立即数偏移 `regs[idx * 8]`）、`ldp`/`stp`（栈帧保存与恢复，严格保证 16 字节栈对齐）、`ldrb`/`strb`。
   - IEEE-754 双精度浮点：`fmov_to_f64`/`fmov_from_f64`、`scvtf`、`fcvtzs`、`fadd`/`fsub`/`fmul`/`fdiv`/`fcmp`。
   - 控制流与回填：`b`、`b_cond`、`cbz`/`cbnz`、`tbz`/`tbnz`（单条指令检测 64-bit 标签特定 bit！）、`blr`、`ret`；维护 `Label` 前向引用表并在 `bind_label` 时精确回填 14/19/26-bit PC 相对偏移。
3. 编写逐指令二进制编码与反汇编/权威机器码字对齐测试，防止任何一条编码位偏移错误。

## 三、相对参考路径

- `./crate/rejs_jit/src/`
- `./skill/rust.md`
- `../git/hermes/lib/VM/JIT/`

## 四、验收标准与执行命令

1. 单元测试逐条比对常用指令的 32-bit `u32` 机器码与标准 AArch64 汇编器十六进制编码一致；在 Apple Silicon 本机生成一段含循环累加、`tbz` 分支与函数调用的小机器码直接调用验证结果。
2. `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
