# 049 实现 1:1 基线 JIT 编译、内联 PIC 桩与精确去优化

目标包: `rejs_jit`
目标文件: `crate/rejs_jit/src/{compile.rs,ic_stub.rs,deopt.rs}`
前置依赖: `020`, `047`, `048`

## 一、背景与动机

基线 JIT 的秘诀在于“不建立重型 SSA 优化图”，而是直接以单遍线性扫描 1:1 把 `rejs_bc` 字节码翻译为本地机器码：消除解释器分派开销（每条指令节省 5-15 个周期间接分支开销），并对热点 `i32` 算术、`f64` 运算、密集数组访存与 4-Way PIC 属性槽展开为内联机器码快路径，任何未命中或类型变化则通过统一的 **Side-Exit Deopt** 精确还原现场回退到解释器。

## 二、核心设计与规范要求

1. **1:1 字节码编译管线（`compile.rs`）**：
   - 遍历 `FunctionCode` 指令流，同时维护并行数组 `bc_to_native: Vec<(u32, u32)>`（用于跳转回填与精确去优化 PC 映射）。
   - 优先为已发生过 Quickening 的指令发射紧致机器码：
     - `AddI32` / `SubI32` / `MulI32`：检查两操作数 `Tag::I32` -> 原生 32-bit 运算 + 溢出检查 -> 重新打上 `Tag::I32` 写回；任一检查失败跳转到慢路径桩或 Deopt 出口。
     - `AddF64` / `SubF64` / `MulF64` / `DivF64`：直接走硬件 FP/SSE2 指令。
     - `LtI32JmpFalse` 等融合分支：直接一条比较 + 条件跳到对应本地机器码偏移。
     - `GetElemPackedI32` / `GetElemPackedF64` / `TypedArray`：检查对象指针标签 + `CellKind` + `ElementsKind` + 越界比较 -> 直接从数据切片裸指针读取并装盒，循环内不走 Rust 分发函数！
   - 函数调用 `Call`：对小型纯 JIT 目标可直接原生跳转，否则经统一 ABI 跳板进入 VM。
2. **内联 4-Way PIC 机器码桩（`ic_stub.rs`）**：
   - 在 `GetById` / `PutById` 站点内联比对 `ReadPicEntry[0..2].shape_id`（命中直接 `[obj + inline_offset]` 加载/写入槽位），完全未命中才调用慢路径更新 PIC 缓存。
3. **精确 Side-Exit 去优化与安全点（`deopt.rs`）**：
   - 生成紧凑只读 `DeoptTable`：每个慢路径/异常出口仅保存 `pc` 与寄存器脏位图；退出到解释器时，由于基线 JIT 始终保持 `regs[r]` 内存一致性（或只把少量临时结果同步写回），恢复成本为 O(1)，可从任意字节码位置无缝继续执行（包含中途触发 `try/catch` 或 GC）。
   - 循环回边发射低开销计数器递减安全点检查（仅在计数归零时调用 `jit_safepoint` 处理中断与 GC）。

## 三、相对参考路径

- `./crate/rejs_jit/src/`
- `./skill/rust.md`
- `../git/hermes/lib/VM/JIT/`

## 四、验收标准与执行命令

1. 在宿主原生架构（Apple Silicon AArch64 或 x86_64）端到端编译执行含嵌套循环、数组累加、`i32` 溢出退化为 `f64`、对象属性 4-态切换与异常抛出的函数，验证全部 Deopt 与异常展开完全正确。
2. `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
