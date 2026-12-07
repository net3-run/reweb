# 019 实现基础运算控制流指令、运行时 Quickening 与闭包语义

目标包: `rejs_vm`
目标文件: `crate/rejs_vm/src/{op_arith.rs,op_call.rs,quicken.rs,closure.rs}`
前置依赖: `018`

## 一、背景与动机

在无 JIT 的解释器路径中，通用算术（`+` 可能为 `i32`、`f64`、字符串拼接或调用 `valueOf`）与通用数组索引每次都做全量类型分派是最大开销。本单实现完整的算术、位运算、比较、控制流、闭包捕获与函数调用指令，并引入 **就地字节码 Quickening**，首次运行观察到单态类型后将通用指令原位替换为特化指令（如 `Add` -> `AddI32` / `AddF64` / `AddStr`），失配时极快回退通用慢路径。

## 二、核心设计与规范要求

1. **运算与类型转换指令（`op_arith.rs`）**：
   - 实现全部 ECMA-262 算术（`+`, `-`, `*`, `/`, `%`, `**`）、位运算（`&`, `|`, `^`, `~`, `<<`, `>>`, `>>>`）、比较（`<`, `<=`, `>`, `>=`, `==`, `===`, `!=`, `!==`）、逻辑、`typeof`、`instanceof`、`in`、`ToPropertyKey`、`ToPrimitive`（`[Symbol.toPrimitive]` -> `valueOf`/`toString`）。
   - 整数运算优先保持 `Value::I32`（带溢出检查：`checked_add`/`checked_mul` 溢出时平滑转 `f64`，绝不丢精度）。
2. **就地字节码 Quickening 状态机（`quicken.rs`）**：
   - 在可写可变的运行时字节码副本（`RuntimeCode::opcodes`）上执行原子级单线程原位重写（并保留 `quicken_guard` 计数防乒乓抖动，连续切换 2 次退回通用多态指令）：
     - `Add` -> `AddI32` / `AddF64` / `AddStr`
     - `Sub`/`Mul`/`Lt`/`Le`/`Gt`/`Ge` -> 对应 `I32`/`F64` 专版
     - `LtJmpFalse` -> `LtI32JmpFalse` / `LtF64JmpFalse`
     - `GetByVal` / `PutByVal` -> `GetElemPackedI32` / `GetElemPackedF64` / `GetElemTypedArray`
3. **函数调用、构造函数与闭包（`op_call.rs` & `closure.rs`）**：
   - `JsEnv` 闭包环境链：按编译器静态分配的 `(depth, slot)` 直接跳链索引取值，O(depth) 无哈希查询。
   - 区分普通调用、`Construct`（`new` 创建对象、`new.target`、派生类 `super()` 返回检查）、`BoundFunction` 展平解包、尾调用或快速帧复用、以及 `...spread` 可变参数展开。
   - 实现 `for..in`（原型链可枚举键去重快照迭代器）与 `for..of`（`Symbol.iterator` 协议）。

## 三、相对参考路径

- `./crate/rejs_vm/src/`
- `./skill/rust.md`
- `../git/hermes/lib/VM/Interpreter.cpp`
- `../git/hermes/lib/VM/Interpreter-slowpaths.cpp`

## 四、验收标准与执行命令

1. 单元测试验证：`i32` 溢出边界（`0x7fff_ffff + 1 === 2147483648`）、`Add` 在先整数后浮点再到字符串类型切换下的 Quickening 与正确回退（无错误缓存）、深层闭包嵌套修改同一变量、派生类 `super()` 与 `new.target`。
2. 运行 `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
