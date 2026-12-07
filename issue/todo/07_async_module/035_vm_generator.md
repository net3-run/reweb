# 035 实现无栈 JsGenerator 挂起恢复与 ES2025 Iterator 助手

目标包: `rejs_vm`, `rejs_builtin`
目标文件: `crate/rejs_vm/src/generator.rs`, `crate/rejs_builtin/src/iterator.rs`
前置依赖: `019`, `024`

## 一、背景与动机

生成器和异步函数的性能核心在于“挂起/恢复不分配原生 OS 线程栈”。参考 QuickJS 的栈帧保存与 Hermes 生成器对象布局，本单实现堆保存寄存器切片的无栈 `JsGenerator`，并完整实现三大浏览器共同支持的 ES2025 **`Iterator.prototype` 惰性助手方法**与 **`Iterator.concat()`**。

## 二、核心设计与规范要求

1. **无栈挂起恢复机 `JsGenerator`（`generator.rs`）**：
   - 状态枚举：`SuspendedStart`、`SuspendedYield`、`Executing`、`Completed`（可重入检测防递归 `.next()`）。
   - 挂起时将当前 `CallFrame` 的寄存器切片 `reg_li: Vec<Value>`、`saved_pc: u32`、`this_val`、`env` 及活跃 `iter_cleanup_stack` 保存进 GC 托管 `JsGenerator` 节点（GC Trace 全扫描 `reg_li`）。
   - 恢复执行时将 `reg_li` 拷贝回 `Vm` 寄存器栈并从 `saved_pc` 恢复；实现 `.next(val)`、`.return(val)`（按异常/abrupt completion 沿 `finally` 块展开后返回 `{ value, done: true }`）、`.throw(err)` 与 `yield*` 委托转发协议。
2. **ES2025 `Iterator` 全局构造器与原型助手（`iterator.rs`）**：
   - 全部内建迭代器（Array/String/Map/Set/TypedArray/RegExpStringIterator/Generator）均继承自共享 `%Iterator.prototype%`。
   - 静态方法：`Iterator.from(obj)`、`Iterator.concat(...items)`（ES2026/Baseline）。
   - 惰性原型方法：`.map(fn)`、`.filter(fn)`、`.take(limit)`、`.drop(limit)`、`.flatMap(fn)`；及消费方法：`.reduce(fn, init)`、`.toArray()`、`.forEach(fn)`、`.some(fn)`、`.every(fn)`、`.find(fn)`。
   - 异常或提前终止（如 `take(0)` / `find` 命中）时严格按规范调用底层迭代器的 `.return()` 关闭资源。

## 三、相对参考路径

- `./crate/rejs_vm/src/`
- `./crate/rejs_builtin/src/`
- `./skill/rust.md`
- `../git/quickjs/quickjs.c`
- `../git/hermes/lib/VM/JSGenerator.cpp`

## 四、验收标准与执行命令

1. 单元测试验证：`yield*` 嵌套异常穿透 `.throw()`、`.return()` 触发 `try-finally` 清理、生成器递归 `.next()` 抛 `TypeError`、`Iterator.from([1,2,3,4]).filter(...).map(...).take(2).toArray()` 惰性求值且中途触发底层 `.return()`。
2. 运行 `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
