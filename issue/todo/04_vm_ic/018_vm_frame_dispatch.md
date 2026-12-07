# 018 实现 VM 连续寄存器栈帧、Realm 与尾调用/Switch 双模分派器

目标包: `rejs_vm`
目标文件: `crate/rejs_vm/src/{lib.rs,vm.rs,frame.rs,realm.rs,dispatch.rs}`
前置依赖: `008`, `011`, `017`

## 一、背景与动机

在 C/C++ 中 QuickJS 与 Hermes 都依赖 `computed goto` 获得高分派吞吐，而传统 Rust `loop { match opcode }` 存在单一间接跳转表导致 CPU 分支预测器失准的问题。利用工作区已固定的 Nightly 工具链（`rustc 1.102-nightly`），`rejs_vm` 在 `#[cfg(feature = "tail-call")]` 下提供基于 `explicit_tail_calls`（`become`）的 256 项独立 Handler 尾调用线程化分派器（每条指令尾部直接间接跳向下一条指令，指令级分支预测器各自分离且零循环调度开销），同时保留优化版 `loop { match }` 作为可对比回退路径。

## 二、核心设计与规范要求

1. **连续寄存器栈（`RegStack`）与 `CallFrame`**：
   - `Vm` 持有连续预分配寄存器数组 `reg_buf: Vec<Value>`（不可搬迁或 GC 自动遍历 `0..sp` 作为强根）与紧凑调用栈 `frame_li: Vec<CallFrame>`。
   - `CallFrame` 布局紧凑（<= 48 字节）：`code: CodeBlockPtr`、`pc: usize`（当前指令指针）、`bp: u32`（基址寄存器偏移）、`arg_count: u16`、`ret_reg: u16`、`this_val: Value`、`callee: Value`、`env: Option<GcPtr<JsEnv>>`。
   - 维护可配置字节/帧上限 `set_max_stack_size(bytes)`，超限返回 `RangeError: Maximum call stack size exceeded`，绝不原生爆栈。
2. **`Vm` 与多 `Realm`（`Context`）支持**：
   - 一个 `Vm`（对应 QuickJS `JSRuntime`）管理统一 `Heap`、`AtomTable`、`ShapeTable`、字节码包注册表、共享 `JobQueue` 与中断处理器 `InterruptHandler`。
   - 一个 `Realm`（对应 `JSContext` / `miniblink132` 多 Frame 环境）独占 `global_obj`、`global_env` 与内建原型表（`object_proto`、`array_proto`、`func_proto`、`promise_proto`、`error_proto` 等以固定数组索引 O(1) 访问），支持 `detach_global()` 与空上下文标记。
3. **双模分派器（`dispatch.rs`）**：
   - 热路径参数显式传入寄存器/局部缓存（`vm`、`pc_ptr`、`bp_ptr`），避免每次读取全局或间接解引用 `CallFrame`。
   - **模式 A（默认可配置 `tail-call` 特性）**：`static DISPATCH_TABLE: [OpHandler; 256]`，每条指令函数签名统一 `(vm: &mut Vm, frame_base: *mut Value, pc: *const u8) -> DispatchRet`，尾部使用 `become DISPATCH_TABLE[*next_pc as usize](vm, frame_base, next_pc)`。
   - **模式 B（`!tail-call` 回退）**：精简扁平 `loop { match *pc { ... } }`，分支内配合 `get_unchecked`（在模块校验过 `.rjsb` 边界的前提下减少冗余边界检查）。
4. **中断检测与安全点**：
   - 仅在函数入口与向后跳转（循环回边）按计数器步长（如每 64 次回边）检查 `interrupt_pending` 与 GC 阈值，零热路径原子轮询损耗。

## 三、相对参考路径

- `./crate/rejs_vm/src/`
- `./skill/rust.md`
- `../git/hermes/lib/VM/Interpreter.cpp`
- `../git/quickjs/quickjs.c`

## 四、验收标准与执行命令

1. 分别验证 `default` 与 `--features tail-call`（如 Rust Nightly 支持 `explicit_tail_calls`）两种分派路径编译通过且运行行为完全一致。
2. 单元测试覆盖：1000 层合法递归、超限深度栈溢出准确抛 `RangeError`、中断回调在死循环中及时中止执行、`Multi-Realm` 原型隔离。
3. 运行 `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
