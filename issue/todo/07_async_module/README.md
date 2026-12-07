# 工期 07：生成器、Promise 微任务、ESM 模块与 rejs 门面 CLI

实现无栈可暂停生成器与 ES2025 `Iterator` 助手、环缓冲微任务队列与 `Promise`（含 `Promise.try`/`withResolvers`/`DisposableStack`）、`async`/`await` 与显式资源管理 `using`、ES Module（含循环引用、TLA 与 Import Attributes `with { type: 'json' }`），并装配 `rejs` Rust 门面与 `rejs`/`rejsc` CLI。

- 波次：第 5 波（关键路径汇总点）
- 涉及包：`rejs_bc`、`rejs_vm`、`rejs_builtin`、`rejs`
- 前置工期：[04_vm_ic](../04_vm_ic/README.md)、[05_builtin_core](../05_builtin_core/README.md)、[06_builtin_ext](../06_builtin_ext/README.md)
- 下游解锁：[08_capi_miniblink](../08_capi_miniblink/README.md)、[09_jit_baseline](../09_jit_baseline/README.md)、[10_wasm_runtime](../10_wasm_runtime/README.md)、[11_temporal_intl](../11_temporal_intl/README.md)

## 任务清单

- [035_vm_generator.md](035_vm_generator.md) 实现无栈 `JsGenerator` 挂起恢复与 ES2025 `Iterator` 助手方法（包：`rejs_vm`, `rejs_builtin`；前置 `019`, `024`）
- [036_builtin_promise_job.md](036_builtin_promise_job.md) 实现环缓冲 `JobQueue`、`Promise` A+ 与 `DisposableStack`（包：`rejs_vm`, `rejs_builtin`；前置 `028`, `035`）
- [037_vm_async_await.md](037_vm_async_await.md) 实现 `async`/`await`、异步生成器与 `using`/`await using` 作用域展开（包：`rejs_bc`, `rejs_vm`；前置 `035`, `036`）
- [038_vm_esm_loader.md](038_vm_esm_loader.md) 实现 ES Module、实时绑定、TLA 与 Import Attributes（包：`rejs_bc`, `rejs_vm`；前置 `037`）
- [039_rejs_facade_cli.md](039_rejs_facade_cli.md) 实现 `rejs` Rust 极简安全门面、`rejs` REPL 与 `rejsc` 预编译器（包：`rejs`；前置 `028`, `038`）

## 出口验收

1. 完整支持异步微任务调度、循环 ESM 导入、TLA 与 `rejsc` 编译 `.rjsb` 并由 `rejs` 零拷贝运行。
2. `./sh/clippy.sh` 与 `./test.sh` 全绿通过。

## 导航

- [上一工期：06](../06_builtin_ext/README.md) | [返回工期总览](../README.md) | [下一工期：08](../08_capi_miniblink/README.md)
