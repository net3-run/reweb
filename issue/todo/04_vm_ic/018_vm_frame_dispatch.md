# 018 实现固定寄存器栈、RealmIntrinsic、零-dyn HookTable 与分派器

目标包: `rejs_vm`
目标文件: `crate/rejs_vm/src/{lib.rs,vm.rs,frame.rs,realm.rs,hook.rs,dispatch.rs}`
前置依赖: `008`, `010`, `011`, `017`, `029`

## 一、背景与动机

`rejs_vm` 是引擎执行核心与分层边界中枢。必须从架构底层解决原规划中的三项高危问题：① 动态扩容 `reg_buf: Vec<Value>` 会令热缓存指针 `REG_BASE` 悬垂；② `CallFrame` 需压缩至 `<= 32` 字节以容纳多 `Realm` 标识并让 GC 只需单段扫描 `reg_buf[0..sp]`；③ Rust Nightly `explicit_tail_calls`（`become`）会无条件触发 `incomplete_features` 告警击穿 `--all-features -D warnings` 门禁，同时 `rejs_vm` 绝不可反向依赖 `rejs_builtin`/`rejs_jit`/`rejs_opt`/`rejs_temporal`/`rejs_intl` 产生循环依赖。

## 二、核心设计与规范要求

1. **不可搬迁固定寄存器栈与 `<= 32B` `CallFrame`（`frame.rs`）**：
   - `Vm` 持有按 `max_stack_size(max_byte)`（禁用复数 `bytes`）一次性分配的固定缓冲 **`reg_buf: Box<[Value]>`**（绝不重分配搬移地址！）。
   - 将 `callee`、`this_val`、`new_target` 统一置于每帧 `reg_buf` 固定负偏移槽（帧前 3 槽），使 **`CallFrame`（`code`, `pc`, `bp`, `arg_count`, `ret_reg`, `realm_id`, `flag`）严格 `<= 32` 字节**，且 Minor GC 仅线性扫描 `reg_buf[0..sp]` 即可无遗漏覆盖全部寄存器、`callee`、`this` 与 `new.target`。
   - 栈溢出检查在**每次函数调用入口**同时校验 `frame_li.len()` 与 `sp + reg_count <= max_reg_count`；配合纯函数递归计数触发同步中断轮询（仅用 `Cell<bool>` 与同步 `InterruptHandler` 回调，单线程包严禁 `AtomicBool`！）。
2. **`Vm`、`RealmIntrinsic` 固定数组与零-`dyn` `HookTable`（`vm.rs`, `realm.rs`, `hook.rs`）**：
   - 一个 `Vm` 管理统一 `Heap`、`AtomTable`、`ShapeTable`、`.rjsb` 模块注册表、共享 `JobQueue`（`036`）、与原生 `rejs_regex` 正则编译器直连（`rejs_vm -> rejs_regex` 无环）以及 `Vm::root_scope()` / `Rooted<Value>` 统一根栈纪律。
   - 一个 `Realm` 维护 `global_obj`、`global_env`、`lexical_env` 与 **`RealmIntrinsic` 枚举固定数组槽位**（涵盖 `Object`/`Array`/`Function`/`Promise`/`Error`/`SuppressedError`/`Generator`/`AsyncGenerator`/`RegExp` 原型与构造器，VM 指令 O(1) 索引直取），支持 `detach_global()` 与 `RealmOpt::empty`。
   - 定义纯函数指针钩子表（**零 `dyn`**）：`BuiltinHookTable`（如 `json_parse_module`）、`JitHookTable`（`046`）、`OptHookTable`（`069`）、`TemporalHookTable`（`056`）、`IntlHookTable`（`058`），彻底切断 L4/L5 环依赖。
3. **分派器策略（`dispatch.rs`）**：
   - 默认与全门禁路径使用**校验器保护的紧致 `loop { match *pc }` 分派器**（利用 `017` 校验过边界后通过 `get_unchecked` 消除范围检查，配合 `#[inline(never)]` 隔离冷慢路径保证热循环指令 cache 命中）。
   - 将试验性 `become` 尾调用**移出 Cargo `[features]`**，以条件编译 **`#[cfg(rejs_tail_call)]`** 隔离（配合根 `Cargo.toml` 的 `unexpected_cfgs` 声明），供专项独立压测脚本对比，绝不污染 `--all-features` 与 Clippy 门禁。

## 三、相对参考路径

- `./crate/rejs_vm/src/`
- `./skill/rust.md`
- `../git/v8/src/execution/frames.h`（`StackFrame` 类型与解释器/基线帧布局常量）
- `../git/v8/src/execution/frames.cc`（`StackFrameIterator` 与按帧类型计算 sp/fp 的规则）
- `../git/v8/src/execution/frame-constants.h`（固定帧槽与寄存器文件基址）
- `../git/v8/src/execution/x64/frame-constants-x64.h`（x64 调用约定下的参数/调用者栈帧常量）
- `../git/v8/src/execution/arm64/frame-constants-arm64.h`（arm64 调用约定下的对应帧常量）
- `../git/v8/src/interpreter/interpreter-generator.cc`（`Generate_InterpreterEntryTrampoline`：帧建立、寄存器初始化与 `Dispatch` 分派）
- `../git/v8/src/interpreter/interpreter.cc`（分派表构建与字节码偏移迭代）
- `../git/v8/src/interpreter/interpreter-assembler.h`（`InterpreterAssembler`：`LoadRegister`/`StoreRegister`/`Jump`/`Dispatch`）
- `../git/v8/src/execution/thread-local-top.h`（`ThreadLocalTop`：处理器链、入口 sp 等线程态）
- `../git/v8/src/execution/isolate-data.h`（`IsolateData`：根表/外部引用表/Builtin 入口表的固定偏移布局）
- `../git/v8/src/execution/stack-guard.cc`（`StackGuard::HandleInterrupts` 与栈溢出检查）
- `../git/v8/src/execution/interrupts-scope.h`（`InterruptsScope`：中断请求与可运行判定）
- `../git/v8/src/api/api.cc`（`Isolate::RequestInterrupt`/`SetStackLimit`/`TerminateExecution` 宿主接口）
- `../git/v8/src/objects/contexts.h`（`NATIVE_CONTEXT_FIELDS` 宏：每 Realm 固定槽位 = 对照 `RealmIntrinsic`）
- `../git/v8/src/init/bootstrapper.cc`（`Genesis`：Realm 创建与内建挂载流程）
- `../git/brimstone/src/js/runtime/bytecode/vm.rs`
- `../git/hermes/lib/VM/Interpreter.cpp`

## 四、验收标准与执行命令

1. 编译期校验 `const { assert!(size_of::<CallFrame>() <= 32) }`。
2. 单元测试覆盖：1000 层深度递归稳定执行、`sp` 或帧数超限精准抛 `RangeError`、无循环纯递归触发中断回调中止、`Multi-Realm` 原型与 `RealmIntrinsic` 隔离、`reg_buf` 首地址经多轮函数调用与 GC 恒定不变。
3. 运行 `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
