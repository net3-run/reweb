# 049 实现 1:1 Sparkplug 基线 JIT、CacheIR 原生桩与内联分配/写屏障

目标包: `rejs_jit`
目标文件: `crate/rejs_jit/src/{compile.rs,ic_stub.rs,deopt.rs}`
前置依赖: `047`, `048`, `067`

## 一、背景与动机

Tier-2 Sparkplug 级基线 JIT 以单遍线性扫描 1:1 把 `rejs_bc` 编译为原生机器码（彻底消除字节码循环分派开销），同时接入 `067` 的统一 **`FeedbackVector` / `CacheIR`**、**3 指令内联新生代 Bump 分配**、**4 指令卡片表写屏障**与**调用/回边热度计数（晋升 Tier-3 `rejs_opt`）**。同时本单锁死 Moving-GC 安全点不变式与 Zero-SMC 数据驱动桩，杜绝一切 JIT 悬垂指针、类型伪造与自修改代码风险。

## 二、核心设计与规范要求

1. **Moving-GC 基线安全点不变式（零复杂栈图即可 100% 声音）**：
   - **禁止跨任意慢路径调用或安全点在物理通用寄存器/原生栈溢出槽持有存活 `GcPtr`/`Value`**：全部存活 JS 值始终驻留 `[REG_BASE + r * 8]`（`reg_buf[0..sp]` 由 GC 自动扫描并原地回写转发指针！）。
   - 跨慢路径或安全点前以单条存储同步当前字节码 `frame.pc`；`const_pool` 内堆常量统一驻留非移动老生代/`ReadOnlySpace`；`pic_read`/`pic_write` 使用不可重分配 `Box<[...]>`。
   - **JIT -> JIT 直接调用**必须同样压入 `CallFrame`、检查 `max_stack_size`、推进 `vm.sp` 并更新 `REG_BASE`（保证 `Error.stack` 与 GC 全覆盖）。
2. **1:1 机器码发射与精确语义守卫（`compile.rs`）**：
   - `AddI32`/`SubI32`/`MulI32`/`DivI32`/`NegI32`：检查两数 `I32` + 硬件 `b.vs`/`jo` 溢出检测；**显式守护 `MulI32` `0 * (-x)` 与 `NegI32(0)` 必须转出 `-0.0`、`x86 idiv` 守护 `b == 0` 与 `i32::MIN / -1` 防硬件 SIGFPE `#DE`**。
   - `PackedF64`/`Float64Array` 读取写入 `Value` 前必须调用 **`canonicalize_f64`**（拦截 `0xFFF8_...` 碰撞标签！）。
   - `PackedI32`/`PackedF64`/`TypedArray`：用无符号比较 `(idx as u32) < len` 一次拦截负下标与越界，并校验 **`!buffer.is_detached()`** 及可调整大小动态长度；顺便在基线内更新 `FeedbackVector` 观测与热点计数器（为 `069` `rejs_opt` 喂入类型与内联数据）。
   - **内联 3 指令 Bump-Pointer `NewObj` 快分配** + **4 指令卡片写屏障**（向可能老生代对象槽写非原始值时内联置脏卡，仅当 `is_large` 或增量标记活跃时进入慢路径）。
3. **数据驱动零自修改 `CacheIR` 原生 PIC 桩与去优化（`ic_stub.rs`, `deopt.rs`）**：
   - **严禁运行期自修改机器码（Zero Code Patching）**！所有属性读写桩通过数据驱动检查 `(entry.shape_id == obj.shape_id && entry.kind == OwnInline)`（支持 `ProtoInline` 时校验 `ValidityCell.valid`）直接读/写 `[obj + inline_offset]`，写桩同时发射内联卡片写屏障。
   - 任何类型改变、未命中或不可缓存 `Shape` 进入统一 Side-Exit 慢路径，依赖 `[REG_BASE + r * 8]` 内存一致性在 `O(1)` 还原回解释器无缝继续（含异常展开与 `try/catch`）。

## 三、相对参考路径

- `./crate/rejs_jit/src/`
- `./skill/rust.md`
- `../git/v8/src/baseline/baseline-compiler.cc`（`BaselineCompiler::Visit*`：逐字节码 1:1 翻译为机器码的驱动与访求值）
- `../git/v8/src/baseline/baseline-compiler.h`（`BaselineCompiler` 类：寄存器/累加器状态机与汇编接口）
- `../git/v8/src/baseline/baseline.cc`（`Compile`：序言、逐字节码预访问/访问与 tiering）
- `../git/v8/src/baseline/baseline-assembler.h`（与体系结构无关的基线汇编接口）
- `../git/v8/src/baseline/baseline-assembler-inl.h`（寄存器读写/压栈/调用内联）
- `../git/v8/src/baseline/x64/baseline-compiler-x64-inl.h`（x64 上各访求值的机器码发射）
- `../git/v8/src/baseline/arm64/baseline-compiler-arm64-inl.h`（arm64 上各访求值的机器码发射）
- `../git/v8/src/baseline/x64/baseline-assembler-x64-inl.h`（x64 基线汇编器：序言、栈检查与调用）
- `../git/v8/src/baseline/arm64/baseline-assembler-arm64-inl.h`（arm64 基线汇编器）
- `../git/v8/src/execution/frames.h`（基线帧固定槽：字节码数组/偏移/反馈向量）
- `../git/v8/src/ic/handler-configuration.h`（数据驱动 IC 处理器：基线复用的内联槽读写与守卫）
- `../git/v8/src/heap/heap-write-barrier-inl.h`（内联写屏障快路径：对照 4 指令卡片写屏障）
- `../git/v8/src/heap/marking-barrier-inl.h`（标记屏障内联部分）
- `../git/v8/src/heap/main-allocator-inl.h`（内联 Bump 分配快路径：对照 3 指令分配）
- `../git/v8/src/codegen/x64/macro-assembler-x64.cc`（Smi 乘除的 `-0.0` 与溢出精确处理）
- `../git/v8/src/codegen/arm64/macro-assembler-arm64.cc`（arm64 的对应算术辅助）
- `../git/v8/src/execution/tiering-manager.cc`（基线编译触发预算与调用/回边计数）
- `../git/firefox/js/src/jit/{BaselineCodeGen.cpp,BaselineCacheIRCompiler.cpp}`
- `../git/hermes/lib/VM/JIT/`

## 四、验收标准与执行命令

1. 在宿主原生架构（Apple Silicon ARM64 或 x86_64）端到端编译执行：嵌套循环、`MulI32(-1, 0) -> -0.0`、`i32::MIN / -1` 不崩、`PackedF64` 读取非规范 `NaN` 正确规范化、`CacheIR` `OwnOverflow`/`ProtoAccessor` 槽不误走 `OwnInline`、`NewObj` 触发 Minor GC 后安全点零悬垂、以及各种 Side-Exit 去优化。
2. `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
