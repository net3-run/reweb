# 015 设计 Wide16 寄存器字节码 ISA、寄存器 JsEnv 与静态作用域分析器

目标包: `rejs_bc`
目标文件: `crate/rejs_bc/src/{lib.rs,opcode.rs,chunk.rs,scope.rs}`
前置依赖: `003`, `014`

## 一、背景与动机

针对传统字节码设计与初版规划中的四项缺陷——“长/宽变体混用导致 Quickening 解码歧义”、“仅凭单 `frame.env` 难以在 `try/catch`/`break`/`for(let)` 回退时维持正确闭包深度”、“后代直接 `eval` 漏追祖先自由变量逃逸”以及“嵌套 `try` 区间无法直接二分查找”，本单参考 `../git/hermes` 与 `../git/brimstone` 进行彻底固化。

## 二、核心设计与规范要求

1. **统一单字节 `Wide16`（`0xFE`）前缀 ISA 与 `FeedbackSlot`（`opcode.rs`）**：
   - 全指令统一 `u8` opcode + 8-bit 寄存器/常量/`pic_idx` 操作数（高密 I-Cache！），唯一长指令为跳转 `Jmp8`/`Jmp32`；遇到超 255 索引时发射 **单字节 `Wide16 (0xFE)` 前缀**（后续寄存器/常量/`pic_idx` 操作数统一宽为 `u16`），确保 Quickening 与 JIT 解码绝对无歧义。
   - 预留两态锁存 Quickening 指令区（`Add -> AddI32/AddF64/AddStr -> AddPoly`）以及显式资源管理指令（**`DisposeStack`、`AddDisposable`、`DisposeSync`、`DisposeAsync`**）与 **`EndFinally`** 完成态指令。
   - **寄存器持有 `JsEnv` 指令**：`CreateEnv(dst_reg, size)`、`LoadEnv(dst, env_reg, slot)`、`StoreEnv(env_reg, slot, val)`、`GetOuterEnv(dst, depth)`——不仅让最内层读写 O(1)，更保证 `try/catch`/`break`/`yield` 跨块跳转后外层 `env_reg` 零错乱；命名使用 **`CallVararg`**（禁复数 `CallVarargs`）。
   - 编译期同步在 **`FeedbackLayout`** 为每条 `GetById`/`PutById`/`GetByVal`/`PutByVal`/`Call`/`Construct`/`Add..Gt`/`NewArr` 静态分配 `feedback_slot: u16` 供 Tier-1/2/3 复用。
2. **`FunctionCode` 与扁平不相交 `exception_table`（`chunk.rs`）**：
   - `bytecode: Vec<u8>`、`const_pool: Vec<ConstEntry>`、`atom_li: Vec<AtomId>`、`feedback_layout: FeedbackLayout`、**`exception_table: Vec<ExceptionRange>`（编译期将嵌套 `try` 切分为互不重叠 `[start, end) -> handler_idx + parent_idx`，真正支持 O(log K) 二分查找）**、`source_map`、`reg_count: u16`、`env_size: u16`、`flag: FuncFlag`（单数命名）。
3. **静态作用域与自底向上 `eval` 逃逸分析（`scope.rs`）**：
   - 单遍解析 `Local(reg)` / `Env { depth, slot }` / `Global` / `Dynamic`。
   - **自底向上 `contains_direct_eval` 传播**：若任意后代作用域或内层闭包存在直接 `eval`（或 `with`），向上传播强制所有祖先作用域变量逃逸进具名 `JsEnv`；同时处理 `var` 提升、TDZ、`for (let)` 每迭代 `CreatePerIterationEnvironment` 独立绑定。

## 三、相对参考路径

- `./crate/rejs_bc/src/`
- `./skill/rust.md`
- `../git/v8/src/interpreter/bytecodes.h`（`BYTECODE_LIST` 宏 DSL：操作数类型/规模与 `kWide`/`kExtraWide` 前缀）
- `../git/v8/src/interpreter/bytecodes.cc`（`Bytecodes::Size`/`IsBytecodeWithScalableOperands`：指令长度与宽化规则）
- `../git/v8/src/interpreter/bytecode-operands.h`（操作数类型枚举：`Reg`/`RegList`/`Idx`/`UImm`/`Imm`/`RuntimeId`）
- `../git/v8/src/interpreter/bytecode-register.h`（`Register`：负索引固定寄存器（闭包/上下文/字节码数组/参数））
- `../git/v8/src/interpreter/handler-table-builder.h`（`HandlerTableBuilder`：try/catch/finally 区间）
- `../git/v8/src/codegen/handler-table.h`（`HandlerTable::LookupHandlerIndexForRange`：按区间二分查找处理器）
- `../git/v8/src/codegen/handler-table.cc`（区间表编码与查找实现）
- `../git/v8/src/objects/feedback-vector.h`（`FeedbackSlotKind`/`FeedbackMetadata`：对照 `FeedbackLayout` 静态槽位规划）
- `../git/v8/src/objects/bytecode-array.h`（`BytecodeArray`：常量池、处理器表、帧大小、参数个数、源码位置表）
- `../git/v8/src/ast/scopes.cc`（`Scope::AllocateVariables`：`VariableLocation` 解析）
- `../git/v8/src/ast/scopes.h`（`Scope` 的 eval/with 调用标记：对照自底向上逃逸传播）
- `../git/v8/src/objects/scope-info.h`（`ScopeInfo`：上下文槽位数与扩展标记等静态作用域信息）
- `../git/v8/src/objects/contexts.h`（`Context` 槽位：previous/extension 与脚本上下文常量槽）
- `../git/brimstone/src/js/runtime/bytecode/{instruction.rs,width.rs}`
- `../git/brimstone/src/js/parser/analyze.rs`
- `../git/hermes/include/hermes/BCGen/HBC/BytecodeList.def`

## 四、验收标准与执行命令

1. 单元测试覆盖：`Wide16` 超 256 寄存器编码与反解码、寄存器 `JsEnv` 在 `try/catch`/`break` 后深度不偏移、**后代直接 `eval` 向上强制祖先逃逸**、多层嵌套 `try-finally` 切分为不相交区间表二分查找精度、`for (let)` 每轮独立环境与 TDZ。
2. 运行 `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
