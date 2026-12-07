# 021 实现零成本异常表二分展开、Abrupt Completion 与 V8 懒栈追踪

目标包: `rejs_vm`
目标文件: `crate/rejs_vm/src/{except.rs,stack.rs}`
前置依赖: `019`

## 一、背景与动机

`try/catch/finally` 在未抛出异常时必须做到 **绝对零运行时指令开销**；而抛出异常时需精确逐帧展开、自动执行跨 `finally` 与 `for..of` 迭代器的 `.return()` 清理，并构造 V8 风格的 `Error.prototype.stack`（`at func (file:line:col)`）。由于大量内部校验抛出的异常未必被脚本读取 `.stack`，采用 Hermes/V8 式 **懒格式化**：抛出瞬间仅拷贝极轻量的 `(CodeBlockId, pc)` 帧切片，只有当读取 `.stack` 或调用 `JS_PrintStack` 时才通过 `LineTable` 解码文本。

## 二、核心设计与规范要求

1. **零成本异常处理表展开（`except.rs`）**：
   - 异常发生（`Throw` 指令或宿主返回 `Err`）时，`Vm` 设置 `pending_exception` 并启动二分查找当前 `CallFrame` 的 `exception_table`（按范围最内层嵌套排序，复杂度 `O(log K)`）。
   - 若命中 `catch`/`finally` 处理器：跳转到 `handler_pc` 并将异常值写入指定 `catch_reg`，继续当前帧执行；若当前帧无匹配处理器，弹出栈帧并将控制权退回上一帧（同时释放本帧栈槽与打开的迭代清理器）直到顶层或宿主边界。
   - **Native-JS-Native 跨界保护**：JS 调 Rust 宿主再调 JS 时，确保异常能穿透多层原生边界返回而绝不破坏调用栈指针 `sp`/`bp`。
2. **懒构造 V8 栈追踪（`stack.rs`）**：
   - 定义紧凑 `CapturedFrame { code_id: u32, pc: u32, is_native: bool, native_name: Option<AtomId> }`（限制最大采集深度如 64 帧，可在构造 `Error` 时以微秒级采集）。
   - 提供 `Error.captureStackTrace(target, constructorOpt)` 支持。
   - 当访问 `err.stack`（访问器属性）或执行 `format_stack()` 时，惰性查询各帧 `LineTable` 解码 `line:col` 并拼接标准 V8 栈字符串格式。

## 三、相对参考路径

- `./crate/rejs_vm/src/`
- `./skill/rust.md`
- `../git/hermes/lib/VM/JSError.cpp`
- `../git/quickjs/quickjs.c`

## 四、验收标准与执行命令

1. 单元测试覆盖：多层嵌套 `try/catch/finally`（`finally` 中再 `throw` 覆盖原异常、`finally` 中 `return` 拦截异常）、`for..of` 中途 `throw`/`break` 触发迭代器 `.return()`、JS->Native->JS 异常穿透与栈帧回卷完整性、V8 `.stack` 行号列号精确匹配源码。
2. 运行 `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
