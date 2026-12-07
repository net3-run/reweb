# 016 实现字节码编译、线性扫描寄存器分配、指令融合与反汇编

目标包: `rejs_bc`
目标文件: `crate/rejs_bc/src/{compile.rs,regalloc.rs,opt.rs,emit.rs,disasm.rs}`
前置依赖: `015`

## 一、背景与动机

优秀的寄存器字节码编译器是超越 QuickJS 栈式解释器并在 Tier-1 抗衡甚至反超 Hermes-v1 与 V8 Ignition 的核心。本单实现基于目标寄存器传递（Destination-Driven）的代码生成、精确处理循环回边与 `finally` 完成态寄存器的编译降维、线性扫描寄存器分配与复制合并、以及 Peephole 超级指令融合与可读反汇编器。

## 二、核心设计与规范要求

1. **目标导向编译器与精确控制流降维（`compile.rs`）**：
   - `compile_expr(&mut self, id: ExprId, dst: Option<VirtReg>) -> VirtReg` 消除中间 `Mov`，并强制调用实参占连续寄存器窗口方便零拷贝切片传递。
   - **`try/catch/finally` Completion Register 降维**：为 `try-finally` 分配隐藏完成态寄存器对 `(comp_kind_reg, comp_val_reg)`，所有穿过 `finally` 边界的 `return`/`break`/`continue`/异常均写入完成态后跳入 `finally` 块，末尾由 `EndFinally` 按完成态继续外抛、跳转或返回，完美处理多层嵌套穿透与 `finally` 内覆写完成态。
   - 生成 **`using` / `await using` 同步与异步释放块**、`for (let)` 每迭代 `CreatePerIterationEnvironment` 克隆指令、`for..of` 异常与跳转清理路径、`yield` 暂停偏移映射，以及与 `014` 对齐的编译递归深度护栏。
2. **线性扫描寄存器分配与复制合并（`regalloc.rs`）**：
   - 基于虚拟寄存器活跃区间 `[start_inst, end_inst]`（精确延长循环回边与被异常处理器覆盖区间内的变量生命期），执行线性扫描分配并合并平凡 `Mov`，常规函数控制在 256 寄存器内，超限自动无痛发射 `Wide16`（`0xFE`）。
3. **编译期优化与 Peephole 超级指令融合（`opt.rs`, `emit.rs`）**：
   - 常量折叠、死分支消除、基本块 fall-through 排序、`Jmp8`/`Jmp32` 回填；Peephole 融合 `AddI32Imm`、`LtI32JmpFalse`、`IncReg`/`DecReg`、`CallMethod`。
4. **反汇编器（`disasm.rs`）**：输出带行号、`Wide16`、常量、Atom、Feedback 槽与跳转标签的可读输出（供 `--dump-bytecode` 使用）。

## 三、相对参考路径

- `./crate/rejs_bc/src/`
- `./skill/rust.md`
- `../git/v8/src/interpreter/bytecode-generator.cc`（语句/表达式降维总成：`VisitTryFinallyStatement` 完成态、`BuildSuspendPoint`、`for (let)` 每迭代环境、`using` 释放块）
- `../git/v8/src/interpreter/bytecode-generator.h`（`BytecodeGenerator` 类结构与控制流构建器成员）
- `../git/v8/src/interpreter/control-flow-builders.h`（`BlockBuilder`/`LoopBuilder`/`TryCatchBuilder`/`TryFinallyBuilder`：break/continue/return 穿透）
- `../git/v8/src/interpreter/control-flow-builders.cc`（`TryFinallyBuilder` 完成态分派）
- `../git/v8/src/interpreter/bytecode-register-allocator.h`（`BytecodeRegisterAllocator`：寄存器窗口的顺序分配与释放）
- `../git/v8/src/interpreter/bytecode-register-optimizer.cc`（`BytecodeRegisterOptimizer`：消除多余 `Mov`、寄存器复用）
- `../git/v8/src/interpreter/bytecode-register-optimizer.h`（寄存器优化器接口）
- `../git/v8/src/interpreter/bytecode-array-builder.h`（`BytecodeArrayBuilder`：指令发射、操作数规模选择与跳转回填）
- `../git/v8/src/interpreter/bytecode-decoder.cc`（指令解码：对照反汇编器 `disasm.rs`）
- `../git/v8/src/interpreter/bytecode-array-iterator.cc`（顺序遍历指令与操作数读取）
- `../git/v8/src/interpreter/bytecode-source-info.h`（字节码偏移到源码位置的映射表）
- `../git/brimstone/src/js/runtime/bytecode/{generator.rs,register_allocator.rs}`
- `../git/hermes/lib/BCGen/RegAlloc.cpp`

## 四、验收标准与执行命令

1. 单元测试校验：`try { return 1; } finally { ... }`、`finally` 内再次 `return`/`throw` 覆盖、`break` 穿透多层 `finally`、`using`/`await using` 降维、300+ 活跃变量走 `Wide16` 无崩溃、指令融合前后语义全等。
2. 反汇编输出验证简单算术循环无冗余 `Mov` 与常量折叠命中。
3. 运行 `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
