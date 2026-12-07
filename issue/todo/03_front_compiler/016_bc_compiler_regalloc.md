# 016 实现字节码编译、线性扫描寄存器分配、指令融合与反汇编

目标包: `rejs_bc`
目标文件: `crate/rejs_bc/src/{compile.rs,regalloc.rs,opt.rs,emit.rs,disasm.rs}`
前置依赖: `015`

## 一、背景与动机

优秀的寄存器字节码编译器是超越 QuickJS 栈式解释器的核心引擎。参照 Hermes `RegAlloc.cpp` 与 `Lowering.cpp`，本单实现从 Arena AST 到寄存器字节码的直接编译（支持 Destination-Driven Code Generation 减少中间 `Mov`）、线性扫描寄存器分配与活跃区间复用、常量折叠、跳转优化及 Peephole 超级指令融合，同时内置人类可读的反汇编器（`--dump-bytecode`）。

## 二、核心设计与规范要求

1. **表达式目标寄存器导向编译（`compile.rs`）**：
   - 编译函数签名 `compile_expr(&mut self, id: ExprId, dst: Option<VirtReg>) -> VirtReg`：赋值给局部变量或写回寄存器时直接把目标寄存器传入子表达式，从源头消除冗余 `Mov`。
   - 调用指令按连续寄存器窗口分配（`fn_reg`, `this_reg`, `arg0..argN`），方便 VM 零拷贝切片传参。
   - 正确生成 `try/catch/finally` 控制流、生成器 `yield` 暂停点 PC 映射、`for..of` 异常中止时自动插入迭代器 `.return()` 清理处理器。
2. **线性扫描寄存器分配与复制合并（`regalloc.rs`）**：
   - 先用虚拟寄存器 `VirtReg(u32)` 生成清晰字节码与活跃区间 `[start_inst, end_inst]`（处理循环回边延长变量生命周期）。
   - 执行按起始位置排序的线性扫描分配将 `VirtReg` 映射到最小化物理寄存器 `Reg(u16)`，优先复用已死亡临时寄存器并合并平凡 `Mov(dst, src)`，将绝大多数函数总寄存器数压在 **256 个以内**（单字节索引）。
3. **编译期优化与指令融合（`opt.rs` & `emit.rs`）**：
   - 纯常量折叠（如 `1 + 2 * 3`、字符串字面量拼接、死分支 `if (false)` / `while (false)` 消除）。
   - 基本块 fall-through 排序与短/长跳转回填（优先 1 字节相对偏移 `Jmp8`/`JmpFalse8`，越界升级 `Jmp32`）。
   - Peephole 超级指令融合：识别高频相邻模式并合并为单条超级指令——例如 `LoadI32 + Add -> AddI32Imm`、`Lt + JmpFalse -> LtJmpFalse`、`Inc/Dec`、`GetById + Call -> CallMethod`。
4. **反汇编器（`disasm.rs`）**：
   - 输出带行号、常量、Atom 文本、PIC 槽位与跳转目标标签的可读文本，便于基准分析与 CLI `--dump-bytecode` 调试。

## 三、相对参考路径

- `./crate/rejs_bc/src/`
- `./skill/rust.md`
- `../git/hermes/lib/BCGen/RegAlloc.cpp`
- `../git/hermes/lib/BCGen/Lowering.cpp`
- `../git/quickjs/quickjs.c`

## 四、验收标准与执行命令

1. 单元测试校验循环内嵌套闭包、复杂 `try-finally`（含 `return`/`break` 跳转穿透 `finally`）、超过 300 个活跃临时变量自动走宽指令不崩溃、以及指令融合前后语义等价。
2. 反汇编输出验证简单算术循环无冗余 `Mov`、常量表达式已被编译期折叠。
3. 运行 `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
