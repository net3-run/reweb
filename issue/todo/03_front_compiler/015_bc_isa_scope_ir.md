# 015 设计寄存器字节码 ISA 与静态作用域绑定分析器

目标包: `rejs_bc`
目标文件: `crate/rejs_bc/src/{lib.rs,opcode.rs,chunk.rs,scope.rs}`
前置依赖: `003`, `014`

## 一、背景与动机

QuickJS 的栈式字节码存在大量冗余 `dup`/`swap`/`rot` 栈操作指令；Hermes 采用寄存器字节码大幅减少指令分派次数，同时在编译期完成词法作用域深度计算（`Environment` 索引直接取槽，跳过运行时链上名字查找）。`rejs_bc` 在继承 Hermes 优势的基础上，增加显式 Quickening 槽与 PIC 缓存槽索引，以及为后续基线 JIT 准备的清晰寄存器布局。

## 二、核心设计与规范要求

1. **寄存器字节码 ISA（`opcode.rs`）**：
   - 主体采用定长/紧凑格式（推荐 `u8` opcode + 8-bit 寄存器操作数，配合 `Wide` 前缀或长指令变体突破 256 寄存器/常量上限，如 Hermes `Jmp`/`JmpLong`、`GetById`/`GetByIdLong`）：
   - 指令分类（约 140 条基础指令 + 预留 35 条运行时 Quickening 槽位）：
     - 常量与移动：`LoadUndefined`、`LoadNull`、`LoadBool`、`LoadI32`（8-bit 与 32-bit）、`LoadConst`、`Mov`、`NewObj`、`NewArr`、`NewArrLit`
     - 局部变量与闭包环境：`LoadUpvalue(depth, slot)`、`StoreUpvalue(depth, slot)`、`NewEnv(size)`、`CheckTdz`
     - 全局与属性访问（显式携带 16-bit `pic_idx`）：`GetById(dst, obj, atom_idx, pic_idx)`、`PutById(obj, atom_idx, val, pic_idx)`、`GetByVal`、`PutByVal`、`GetGlobal(dst, atom_idx, pic_idx)`、`PutGlobal`、`DelById`/`DelByVal`、`GetPrivate`/`PutPrivate`
     - 算术/位运算/比较（多态基线 + Quickening 槽位）：`Add`（`AddI32` / `AddF64` / `AddStr`）、`Sub`/`Mul`/`Div`/`Mod`/`Exp`、`BitAnd/Or/Xor/Shl/Shr/UShr`、`Eq`/`StrictEq`/`Lt`/`Le`/`Gt`/`Ge`、`Typeof`/`Instanceof`/`In`
     - 控制流与超级指令：`Jmp`、`JmpTrue`、`JmpFalse`、`JmpNullish`、融合指令（`LtI32JmpFalse`、`AddI32Imm`、`IncReg`、`GetByIdCall`）
     - 函数调用与对象/类：`Call(dst, fn_reg, base_arg_reg, argc)`、`CallMethod`、`Construct`、`CallVarargs`、`Return`、`Throw`、`NewClosure`、`DefineMethod`、`DefineClass`、`CreateGenerator`、`Yield`/`Await`、`GetIterator`/`IterNext`、`ImportDyn`
2. **代码块元数据 `FunctionCode`（`chunk.rs`）**：
   - 包含 `bytecode: Vec<u8>`、`const_pool: Vec<ConstEntry>`、`atom_li: Vec<AtomId>`、`exception_table: Vec<ExceptionRange>`（`(try_start, try_end, handler_pc, catch_reg, is_finally)` 按区间排序用于二分查找）、`source_map: LineTable`（VLQ 压缩 PC->行号列号）、`reg_count: u16`、`env_size: u16`、`pic_read_count: u16`、`pic_write_count: u16`、`flags: FuncFlag`（`strict`/`arrow`/`async`/`generator`/`has_eval`/`need_arguments`）。
3. **静态作用域与变量绑定解析器（`scope.rs`）**：
   - 在字节码生成前完成单遍作用域遍历：
     - 解析变量归属：`VarSlot::Local(reg)`（未逃逸局部变量，完全驻留栈帧寄存器）、`VarSlot::Env { depth: u16, slot: u16 }`（被内层函数捕获的变量放入闭包环境对象，按静态深度直达）、`VarSlot::Global(AtomId)`、`VarSlot::Dynamic`（仅当祖先作用域包含直接 `eval` 或 `with` 时才开启作用域链慢路径）。
     - 处理 `var` 函数级提升、`let`/`const`/`class` 块级作用域与 TDZ 标志、循环 `for (let i = 0; ...)` 每迭代独立 `Env` 绑定、以及 `this`/`arguments`/`new.target` 捕获。

## 三、相对参考路径

- `./crate/rejs_bc/src/`
- `./skill/rust.md`
- `../git/hermes/include/hermes/BCGen/HBC/BytecodeList.def`
- `../git/hermes/doc/Design.md`
- `../git/quickjs/quickjs-opcode.h`

## 四、验收标准与执行命令

1. 单元测试覆盖：`var` 提升 vs `let` TDZ 判定、多层嵌套闭包跨 `Env` 深度解析、`for (let i ...)` 每次迭代独立捕获槽位、直接 `eval` 触发父作用域变量逃逸降级而未用 `eval` 时零逃逸。
2. 运行 `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
