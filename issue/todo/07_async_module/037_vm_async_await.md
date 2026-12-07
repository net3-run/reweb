# 037 实现 async/await、异步生成器与 using/await using 作用域展开

目标包: `rejs_bc`, `rejs_vm`
目标文件: `crate/rejs_bc/src/async_lower.rs`, `crate/rejs_vm/src/async_fn.rs`
前置依赖: `035`, `036`

## 一、背景与动机

`async`/`await`、异步生成器 `async function*`、`for await..of` 以及 ES2026 `using` / `await using` 本质上共享同一个“状态机挂起 + 微任务恢复 + 异常安全析构”内核。本单在字节码编译层统一降维生成挂起点与隐藏 `try-finally` 清理处理器，然后在 VM 中用紧凑调度驱动执行。

## 二、核心设计与规范要求

1. **编译器降维（`async_lower.rs`）**：
   - `async function` 编译为带初始 `AsyncPromise` 的特殊可暂停字节码块，`await expr` 降维为 `Await(val_reg)` 挂起点指令，遇到非 `Promise` 值先用 `PromiseResolve` 包装并在 `JobQueue` 恢复。
   - `using x = expr` / `await using x = expr` 降维为在所属块作用域入口初始化局部 `DisposableStack`（或轻量槽位记录），并在块的正常出口与异常表 `finally` 处理器中插入 LIFO 释放指令（`await using` 插入隐式 `Await`），保证 `return` / `break` / `throw` 均触发确定性清理且异常串联为 `SuppressedError`。
2. **异步生成器与 `for await..of`（`async_fn.rs`）**：
   - `JsAsyncGenerator` 内部维护有序 `request_queue: VecDeque<AsyncGenRequest>`，序列化多个并发 `.next()` / `.return()` / `.throw()` 请求并逐个唤醒内部状态机。
   - `for await..of` 协议：优先取 `[Symbol.asyncIterator]`，缺省回退同步 `[Symbol.iterator]` + `AsyncFromSyncIterator` 适配器逐项 `await`，异常中断自动 `await iter.return()`。

## 三、相对参考路径

- `./crate/rejs_bc/src/`
- `./crate/rejs_vm/src/`
- `./skill/rust.md`
- `../git/quickjs/quickjs.c`
- `../git/hermes/lib/BCGen/Lowering.cpp`

## 四、验收标准与执行命令

1. 单元测试覆盖：连续 `await` 拒绝传播与 `try-catch` 捕获、`async function*` 与 `for await..of` 并发 `.next()` 队列、`using` 在函数 `return`/`throw` 与块级 `break` 中按逆序触发 `[Symbol.dispose]`、`await using` 异步释放顺序与 `SuppressedError` 验证。
2. 运行 `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
