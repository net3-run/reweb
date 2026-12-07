# 036 实现核心 Promise + 环缓冲 JobQueue 与 DisposableStack

目标包: `rejs_vm`, `rejs_builtin`
目标文件: `crate/rejs_vm/src/{job.rs,promise_core.rs}`, `crate/rejs_builtin/src/{promise.rs,disposable.rs}`
前置依赖: `028`, `031`, `032`, `035`

## 一、背景与动机

由于 `rejs_vm` 的 `async`/`await`（`037`）与 ESM TLA / `import()`（`038`）都必须在 `rejs_vm` 内部直接创建、决议并链式挂接 `Promise`，若将 `Promise` 状态机留在上层 `rejs_builtin` 会造成严重循环依赖。本单将基于 `rejs_object::JsPromise` 的**核心 `Promise` 状态机与微任务环缓冲 `JobQueue` 统一下沉进 `rejs_vm`**，上层 `rejs_builtin` 仅保留 JS API 绑定与 `DisposableStack` 构造器；并在此完成 `FinalizationRegistry` 与 `Atomics.waitAsync` 异步 Promise 的全链路联调。

## 二、核心设计与规范要求

1. **零 `dyn` 微任务队列与 `promise_core`（`rejs_vm/src/{job.rs,promise_core.rs}`）**：
   - `VecDeque<PendingJob>`（记 `realm`、`func`、`arg_li`，GC 全扫强根）。
   - 提供通用函数指针回调 **`JobHook { before_job, after_job, opaque }` 与 `drain_job_queue(hook)`**（禁用复数 `run_pending_jobs`；彻底剥离 QuickJS `JS_ExecutePendingJob`/`JSRunJobPendingCb` 命名；作业边界自动触发 `Heap::clear_kept_objects()` 清空 `WeakRef` `KeepDuringJob`！）。
   - 支持未处理拒绝追踪 `HostPromiseRejectionTracker`；核心状态机使用单数集合命名 **`fulfill_reaction_li`**、**`reject_reaction_li`**，实现 `promise_new`/`promise_resolve`/`promise_reject`/`perform_promise_then`。
2. **`Promise` A+ JS API（`rejs_builtin/src/promise.rs`）**：
   - 薄绑定委托 `rejs_vm::promise_core`：`then`/`catch`/`finally`、`resolve`/`reject`/`all`/`allSettled`/`race`/`any`/`withResolvers`/`Promise.try`，遵循 `HandleScope` 根保护；并接通 `031` `FinalizationRegistry` 清理任务与 `032` `Atomics.waitAsync` 异步 `{ async: true, value: promise }` 联调！
3. **`DisposableStack` 与 `AsyncDisposableStack`（`rejs_builtin/src/disposable.rs`）**：
   - 完整实现 `use`/`adopt`/`defer`/`dispose`/`disposeAsync`/`move`/`disposed`/`[Symbol.dispose]`/`[Symbol.asyncDispose]`，LIFO 逆序销毁并将多重异常封装为 `SuppressedError`。

## 三、相对参考路径

- `./crate/rejs_vm/src/`
- `./crate/rejs_builtin/src/`
- `./skill/rust.md`
- `../git/v8/src/execution/microtask-queue.cc`（`MicrotaskQueue`：环形缓冲 `ring_buffer_`、`capacity_` 伸缩与 `RunMicrotasks`）
- `../git/v8/src/execution/microtask-queue.h`（微任务队列接口与作用域深度策略）
- `../git/v8/src/objects/microtask.h`（`Microtask` 与各微任务种类）
- `../git/v8/src/objects/promise.h`（`PromiseReaction`/`PromiseFulfillReactionJobTask`/`PromiseRejectReactionJobTask`/`PromiseResolveThenableJobTask`）
- `../git/v8/src/objects/js-promise.h`（`JSPromise`：状态位、`reactions_or_result`、`has_handler`）
- `../git/v8/src/objects/js-promise.tq`（Promise 对象字段声明）
- `../git/v8/src/builtins/promise-abstract-operations.tq`（`PerformPromiseThen`/`PromiseResolve`/`FulfillPromise`/`RejectPromise`）
- `../git/v8/src/builtins/promise-reaction-job.tq`（Promise 反应作业的执行包装）
- `../git/v8/src/builtins/promise-jobs.tq`（`NewPromiseResolveThenableJob` 等作业构造）
- `../git/v8/src/builtins/promise-constructor.tq`（`Promise` 构造器与执行器异常处理）
- `../git/v8/src/builtins/promise-then.tq`（`then`/`catch`/`finally`）
- `../git/v8/src/builtins/promise-all.tq`（`Promise.all`/`allSettled`）
- `../git/v8/src/builtins/promise-any.tq`（`Promise.any`）
- `../git/v8/src/builtins/promise-race.tq`（`Promise.race`）
- `../git/v8/src/builtins/promise-withresolvers.tq`（`Promise.withResolvers`）
- `../git/v8/src/builtins/promise-try.tq`（`Promise.try`）
- `../git/v8/src/runtime/runtime-promise.cc`（未处理拒绝追踪的运行时入口）
- `../git/v8/src/objects/js-disposable-stack.h`（`JSDisposableStackBase`：栈数组、长度、错误状态）
- `../git/v8/src/objects/js-disposable-stack.cc`（`DisposeResources`/`NextDisposeAsyncIteration`：LIFO 释放与 `SuppressedError` 合并）
- `../git/v8/src/builtins/builtins-disposable-stack.cc`（`DisposableStack` 构造器与方法）
- `../git/v8/src/builtins/builtins-async-disposable-stack.cc`（`AsyncDisposableStack`）
- `../git/v8/src/heap/finalization-registry-cleanup-task.cc`（FinalizationRegistry 清理任务入队）
- `../git/v8/include/v8-microtask-queue.h`（宿主接口：`MicrotasksScope`/`PerformMicrotaskCheckpoint`）
- `../git/brimstone/src/js/runtime/{promise_object.rs,tasks.rs}`

## 四、验收标准与执行命令

1. 单元测试验证：`Promise` FIFO 微任务序、`KeepDuringJob` 在 `drain_job_queue` 期间保留并在清队后释放 `WeakRef`、`FinalizationRegistry` 清理任务触发、`Atomics.waitAsync` 异步 Promise 唤醒、`Promise.try`/`any` 与 `DisposableStack` LIFO + `SuppressedError`。
2. 运行 `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
