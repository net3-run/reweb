# 036 实现环缓冲 JobQueue、Promise A+ 与 DisposableStack

目标包: `rejs_vm`, `rejs_builtin`
目标文件: `crate/rejs_vm/src/job.rs`, `crate/rejs_builtin/src/promise.rs`
前置依赖: `028`, `035`

## 一、背景与动机

`Promise` 与微任务调度直接连接 Blink 事件循环（`miniblink132` 专用的 `JS_ExecutePendingJob` 带 `JSRunJobPendingCb` 钩子）和前端异步控制流。同时，三大浏览器均已支持的 `Promise.try()`、`Promise.withResolvers()` 与显式资源管理对象 `DisposableStack` / `AsyncDisposableStack` 也在本单统一落地。

## 二、核心设计与规范要求

1. **零分配环缓冲微任务队列（`job.rs`）**：
   - 使用 `VecDeque<PendingJob>` 管理待执行微任务（记录 `realm: RealmId`、`func: Value`、`arg_li: SmallArgStorage`），GC 自动扫描队列内强引用。
   - 暴露 `run_pending_jobs(pre_post_cb)`，在每个任务前后按需触发宿主钩子（精确支持 `miniblink132` 的 `is_pre_call` 回调语义以配合 Chromium V8 MicrotaskScope）。
   - 支持未处理拒绝追踪器 `HostPromiseRejectionTracker(realm, promise, reason, is_handled)`，微任务队列清空后若仍有无 `catch` 句柄的 Rejected Promise 则上报宿主。
2. **完整 `Promise` A+（`promise.rs`）**：
   - 内部状态机：`Pending { fulfill_reactions, reject_reactions }`、`Fulfilled(Value)`、`Rejected { reason, is_handled }`；单次决议幂等保证与 `thenable` 安全解包（防无限递归与 getter 仅读一次）。
   - 原型方法：`then`、`catch`、`finally`。
   - 静态方法：`resolve`、`reject`、`all`、`allSettled`、`race`、`any`（抛 `AggregateError`）、**`withResolvers()`** 与 ES2025 **`Promise.try(fn, ...args)`**。
3. **显式资源管理栈对象（可并入 `promise.rs` 或拆独立小函数）**：
   - `DisposableStack`（`use`/`adopt`/`defer`/`dispose`/`move`/`disposed`/`[Symbol.dispose]`）与 `AsyncDisposableStack`（`use`/`adopt`/`defer`/`disposeAsync`/`move`/`disposed`/`[Symbol.asyncDispose]`），按 LIFO 逆序释放并在多重抛错时链式封装为 `SuppressedError`。

## 三、相对参考路径

- `./crate/rejs_vm/src/`
- `./crate/rejs_builtin/src/`
- `./skill/rust.md`
- `../git/quickjs/quickjs.c`
- `../git/miniblink132/quickjs/quickjs.h`

## 四、验收标准与执行命令

1. 单元测试验证：`Promise` 微任务 FIFO 序、嵌套 `thenable` 解包、`Promise.try` 同步抛错自动转为 Rejected、`Promise.any([])` 抛 `AggregateError`、未捕获拒绝再补 `.catch()` 时触发 `is_handled = true`、`DisposableStack` LIFO 释放与 `SuppressedError` 链。
2. 运行 `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
