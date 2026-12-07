# 037 实现 async/await、异步生成器、Array.fromAsync 与 using/await using

目标包: `rejs_bc`, `rejs_vm`, `rejs_builtin`
目标文件: `crate/rejs_bc/src/async_lower.rs`, `crate/rejs_vm/src/async_fn.rs`, `crate/rejs_builtin/src/array_async.rs`
前置依赖: `035`, `036`

## 一、背景与动机

`async`/`await`、异步生成器 `async function*`、`for await..of`、`Array.fromAsync` 以及 ES2026 `using`/`await using` 共同依托 `rejs_vm` 的挂起帧与 `promise_core`。本单对接 `015` 预留的 `Dispose*` 指令，补全 `AsyncIterator.prototype[Symbol.asyncDispose]` 与从 `024` 迁入的 `Array.fromAsync`。

## 二、核心设计与规范要求

1. **编译器降维（`async_lower.rs`）**：
   - `async function` 编译为返回 `JsPromise` 的可暂停代码，`await` 发射 `Await` 指令走 `rejs_vm::promise_core`。
   - **`using` / `await using` 规范精确降维**（使用 `015` 预留指令号）：
     - `using x = null/undefined` 为合法无操作；
     - **`await using x = null/undefined` 离开块时按规范必须仍执行一次 `await undefined`（让出 1 个微任务 tick）！**
     - 块正常退出、`return`/`break`/异常抛错均逆序释放已绑定资源，释放抛 `E2` 叠加体异常 `E1` 链式构造 **`SuppressedError(E2, E1)`**。
2. **异步生成器与 `for await..of`（`async_fn.rs`）**：
   - 序列化请求队列 `request_queue`；**实现 `AsyncIterator.prototype[Symbol.asyncDispose]()`**（调用 `.return()` 并返回 Promise，支撑 `await using ait = asyncGen()`！）。
   - `for await..of` 支持 `AsyncIterator` 与 `AsyncFromSyncIterator` 适配器及中断 `await iter.return()`。
3. **`Array.fromAsync(asyncItems, mapfn, thisArg)`（`array_async.rs`）**：
   - 按规范异步迭代源（含异常中止时触发同步/异步 `IteratorClose`）、映射与 `HandleScope` 根保护构建结果数组并兑现 `Promise`。

## 三、相对参考路径

- `./crate/rejs_bc/src/`
- `./crate/rejs_vm/src/`
- `./crate/rejs_builtin/src/`
- `./skill/rust.md`
- `../git/v8/src/builtins/builtins-async-gen.cc`（`JSAsyncGeneratorObject`：请求队列与状态机）
- `../git/v8/src/builtins/builtins-async-gen.h`（异步生成器内部类与辅助函数声明）
- `../git/v8/src/builtins/builtins-async-generator-gen.cc`（`AsyncGeneratorAwait`/`AsyncGeneratorPrototypeNext`：请求出队与状态推进）
- `../git/v8/src/builtins/builtins-async-function-gen.cc`（`AsyncFunctionEnter`/`AsyncFunctionAwait`/`AsyncFunctionReject`：`async`/`await` 的运行时桥）
- `../git/v8/src/builtins/builtins-async-iterator-gen.cc`（`AsyncFromSyncIterator` 适配器的 CSA 实现）
- `../git/v8/src/builtins/builtins-async-module.cc`（TLA 模块求值包装）
- `../git/v8/src/interpreter/bytecode-generator.cc`（`async function`/`for await`/`await using` 降维：`BuildAwait`/`BuildDisposeScope`/挂起点）
- `../git/v8/src/objects/js-generator.h`（`JSAsyncGeneratorObject` 字段）
- `../git/v8/src/objects/js-disposable-stack.cc`（`await using` 对 `null`/`undefined` 仍让出一个微任务的处理）
- `../git/v8/src/builtins/array-from-async.tq`（`Array.fromAsync`：同步/异步可迭代与 `IteratorClose`）
- `../git/v8/src/runtime/runtime-generator.cc`（异步生成器的运行时辅助）
- `../git/brimstone/src/js/runtime/async_generator_object.rs`

## 四、验收标准与执行命令

1. 单元测试覆盖：`await using x = null` 精确产生 1 个微任务 tick、`await using ait = asyncGen()` 中途 `return` 自动关闭、`using` 多层 `SuppressedError` 嵌套顺序、以及 `Array.fromAsync` 同步/异步可迭代与异常关闭。
2. 运行 `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
