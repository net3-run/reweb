# 019 实现运算/BigInt 指令、COW Quickening、Construct 与寄存器 JsEnv

目标包: `rejs_vm`
目标文件: `crate/rejs_vm/src/{op_arith.rs,op_call.rs,quicken.rs,closure.rs}`
前置依赖: `018`

## 一、背景与动机

在无 JIT 模式（面向 iOS 赛道的 `--no-default-features`）与 Tier-1 冷启动预热期，解释器对多态算术与函数调用的执行效率决定了是否能击败 `hermes-v1` 与 V8 Ignition。针对旧设计中“在只读 `mmap` `.rjsb` 上就地改写字节码会直接 SIGSEGV”以及“单 `env` 指针在异常展开偏移”两大 P0 缺陷，本单改用 **惰性 COW Quickening + 两态锁存** 与 **寄存器持有 `JsEnv`**，并直连 `rejs_object::JsBigInt` 完成完整大整数运算。

## 二、核心设计与规范要求

1. **完整算术、BigInt 与类型转换指令（`op_arith.rs`）**：
   - 实现全部 ECMA-262 算术（`+`, `-`, `*`, `/`, `%`, `**`）、位运算、比较、`typeof`、`instanceof`、`in`、`ToPropertyKey`、`ToPrimitive`；遇到 `SmallBigInt`/`HeapBigInt` 直接调用 `rejs_object::bigint` 核完成算术与比较（无需等到 `rejs_builtin`），并规范生成 `-0.0`、`NaN`（`canonicalize_f64`）与 `i32` 溢出平滑升级 `f64`。
2. **安全零 SIGSEGV 的惰性 COW Quickening（`quicken.rs`）**：
   - `RuntimeCode` 区分 **`CodeStorage::Borrowed(NonNull<u8>, u32)`（冷函数直接零拷贝执行只读 `.rjsb`）** 与 **`CodeStorage::Owned(Box<[u8]>)`**（字节码字段用 `op_li`，禁复数 `opcodes`）。
   - 仅当函数调用/循环热度达到 `QUICKEN_THRESHOLD`（如 8 次）时，单次拷贝字节码进入 `Owned` 并惰性分配 Feedback 向量，随后方可就地重写指令。
   - **防乒乓两态锁存状态机**：`Add -> AddI32/AddF64/AddStr -> AddPoly`（落入 `AddPoly` 后永不再特化，无需额外旁表计数器，对已特化 `AddI32` 零分支开销）；同理覆盖 `Sub`/`Mul`/`Lt`/`Le`/`Gt`/`Ge`、`LtI32JmpFalse` 与 `GetElemPackedI32`/`GetElemPackedF64`/`GetElemTypedArray`。
3. **函数调用、实参规范、四态 `Construct` 与寄存器 `JsEnv`（`op_call.rs`, `closure.rs`）**：
   - 实参规范化：`argc < param_count` 时强制以 `Value::undefined()` 填充剩余形参槽防止旧栈脏数据误被 GC 扫描；`argc > param_count` 在非重叠寄存器窗口保留多余实参供 `...rest`/`arguments` 使用；非严格函数同步完成 `this` 强制装箱（`null`/`undefined` -> 被调者 Realm `globalThis`）。
   - 完整四态 **`Construct`**：① 普通构造器按 `newTarget.prototype` 建 `this` 并处理返回对象覆盖；② 派生类构造器 `this` 初值 `Value::empty()`（TDZ）、二次 `super()` 抛 `ReferenceError`、非对象非 `undefined` 返回值抛 `TypeError`；③ 非构造器可调用对象抛 `TypeError`；④ `Reflect.construct` 透传独立 `newTarget`。
   - 执行寄存器持有 `JsEnv` 指令（`CreateEnv`/`LoadEnv`/`StoreEnv`/`GetOuterEnv`）与 `for (let)` 每迭代环境克隆，O(1) 访问内层闭合变量且异常跳转零错位；实现 `for..in` 与 `for..of`。

## 三、相对参考路径

- `./crate/rejs_vm/src/`
- `./skill/rust.md`
- `../git/v8/src/ic/binary-op-assembler.cc`（`BinaryOpAssembler`：Smi 快路径 -> Number -> String/BigInt 与 `BinaryOperationFeedback` 更新）
- `../git/v8/src/ic/unary-op-assembler.cc`（一元运算的类型分派与反馈）
- `../git/v8/src/interpreter/interpreter-generator.cc`（各算术/位运算/比较字节码的精确语义）
- `../git/v8/src/objects/feedback-vector.h`（`BinaryOperationFeedback`/`CompareOperationFeedback`：单调上移状态）
- `../git/v8/src/builtins/builtins-call-gen.cc`（`Generate_Call`：可调用性检查、绑定函数与 Proxy 分派）
- `../git/v8/src/builtins/builtins-constructor-gen.cc`（`Generate_Construct`：基类/派生类构造与 `this` 未初始化检查）
- `../git/v8/src/builtins/x64/builtins-x64.cc`（`Generate_JSEntryTrampoline`/`Generate_JSConstructStubGeneric`：实参补齐 `undefined` 与压帧）
- `../git/v8/src/objects/arguments.h`（实参对象布局：对照参数窗口与 `arguments`）
- `../git/v8/src/objects/bigint.cc`（`BigInt` 规范算术入口：VM 指令直接调用）
- `../git/v8/src/execution/arguments.h`（`Arguments`：argc/argv 切片视图）
- `../git/hermes/lib/VM/Interpreter.cpp`
- `../git/hermes/lib/VM/Interpreter-slowpaths.cpp`

## 四、验收标准与执行命令

1. 单元测试验证：只读 `.rjsb` 冷函数零拷贝执行不拷贝内存、过阈值后 COW 转 `Owned` 并验证无 SIGSEGV、两态锁存 `Add -> AddI32 -> AddPoly` 不再抖动、`argc < param_count` 下 GC 不崩、`Construct` 四态语义、BigInt 运算与派生类 `super()` TDZ。
2. 运行 `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
