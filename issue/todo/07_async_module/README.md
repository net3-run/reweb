# 工期 07：生成器、Promise 微任务、ESM 模块与 rejs 门面 CLI

实现无栈生成器与 ES2025/2026 `Iterator` 全套助手（含 `[Symbol.dispose]`/`includes`/`join`/`zip`/`zipKeyed`）、下沉至 `rejs_vm` 的环缓冲 `JobQueue` + `Promise` 核与 `DisposableStack`、`async`/`await`/`Array.fromAsync`/`using` 精准展开、ES Module（`with { type: "json" | "text" }`、瞬态错误不缓存、零环 JSON 回调），并汇合装配 `rejs` Rust 门面与 `rejs`/`rejsc` CLI（含 `--no-jit` / `--no-opt-jit` 与 `snapshot` 集成）。

- 波次：第 5 波（关键路径汇总点）
- 涉及包：`rejs_bc`、`rejs_vm`、`rejs_builtin`、`rejs`
- 前置工期：[04_vm_ic](../04_vm_ic/README.md)、[05_builtin_core](../05_builtin_core/README.md)、[06_builtin_ext](../06_builtin_ext/README.md)、[066_parse_preparse_lazy](../13_macro_snapshot/066_parse_preparse_lazy.md)、[068_snapshot_realm_prebuild](../13_macro_snapshot/068_snapshot_realm_prebuild.md)
- 下游解锁：[08_capi_miniblink](../08_capi_miniblink/README.md)、[09_jit_baseline](../09_jit_baseline/README.md)、[10_wasm_runtime](../10_wasm_runtime/README.md)、[11_temporal_intl](../11_temporal_intl/README.md)

## 任务清单

- [035_vm_generator.md](035_vm_generator.md) 实现无栈 `JsGenerator` 与 ES2025/2026 `Iterator` 全套助手（包：`rejs_vm`, `rejs_builtin`；前置 `019`, `021`, `024`）
- [036_builtin_promise_job.md](036_builtin_promise_job.md) 实现核心 `Promise` + 环缓冲 `JobQueue` 与 `DisposableStack`（包：`rejs_vm`, `rejs_builtin`；前置 `028`, `031`, `032`, `035`）
- [037_vm_async_await.md](037_vm_async_await.md) 实现 `async`/`await`、异步生成器、`Array.fromAsync` 与 `using`/`await using`（包：`rejs_bc`, `rejs_vm`, `rejs_builtin`；前置 `035`, `036`）
- [038_vm_esm_loader.md](038_vm_esm_loader.md) 实现 ES Module、实时绑定、TLA 与 Import Attributes（`json`/`text`）（包：`rejs_bc`, `rejs_vm`；前置 `037`）
- [039_rejs_facade_cli.md](039_rejs_facade_cli.md) 实现 `rejs` Rust 门面、极简 CLI 与 `rejsc` 预编译器（包：`rejs`；前置 `028`, `030`..`034`, `038`, `066`, `068`）

## 出口验收

1. 完整支持异步微任务、`FinalizationRegistry` 清理与 `Atomics.waitAsync`、循环 ESM 导入、TLA、`rejsc` 编译 `.rjsb` 与 `rejs` 全特性/无 JIT（`--no-default-features --features snapshot`）双重构建。
2. `./sh/clippy.sh` 与 `./test.sh` 全绿通过。

## 导航

- [上一工期：06](../06_builtin_ext/README.md) | [返回工期总览](../README.md) | [下一工期：08](../08_capi_miniblink/README.md)
