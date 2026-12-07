# 工期 06：手写三段式正则引擎与扩展内建库

手写零依赖三段式正则引擎 `rejs_regex`（SIMD 预过滤 + 线性 Lazy DFA + PikeVM/回溯），并补齐 `RegExp`（含 `/v` 与 `RegExp.escape`）、`Map`/`Set`（含 ES2025 集合方法与 `getOrInsert`）、`Weak*`、全部 12 种 `TypedArray`（含 `Float16Array` 与 SIMD Base64/Hex）、`BigInt`/`Date` 及 `Proxy`/`Reflect`。

- 波次：`029` 第 2 波（前置 `01`）；`030`..`034` 第 4 波（与 [05_builtin_core](../05_builtin_core/README.md) 并行）
- 涉及包：`rejs_regex`、`rejs_builtin`
- 前置工期：[01_workspace_core](../01_workspace_core/README.md)（`029`）、[04_vm_ic](../04_vm_ic/README.md)（`030`..`034`）
- 下游解锁：[07_async_module](../07_async_module/README.md)

## 任务清单

- [029_regex_engine.md](029_regex_engine.md) 实现手写三段式 ES2025 正则引擎（SIMD 预过滤 + 线性 Lazy DFA + PikeVM）（包：`rejs_regex`；前置 `004`, `005`）
- [030_builtin_regexp_bind.md](030_builtin_regexp_bind.md) 实现 `RegExp`、`RegExp.escape` 与每 Realm 编译缓存（包：`rejs_builtin`；前置 `020`, `025`, `029`）
- [031_builtin_collection.md](031_builtin_collection.md) 实现 `Map`（含 `groupBy`/`getOrInsert`）、`Set`（含 7 个集合运算）与 `Weak*` 集合（包：`rejs_builtin`；前置 `008`, `020`）
- [032_builtin_typed_array.md](032_builtin_typed_array.md) 实现 `ArrayBuffer` 扩容迁移、`DataView`、12 种 `TypedArray`、`Uint8Array` Base64/Hex 与 `Atomics`（包：`rejs_builtin`；前置 `011`, `024`）
- [033_builtin_bigint_date.md](033_builtin_bigint_date.md) 实现 `SmallBigInt`/多精度 `BigInt` 与 `Date` ISO-8601/RFC-2822 解析（包：`rejs_builtin`；前置 `004`, `020`）
- [034_builtin_proxy_reflect.md](034_builtin_proxy_reflect.md) 实现全部 13 个 `Proxy` 陷阱与 `Reflect` 静态方法（包：`rejs_builtin`；前置 `023`）

## 出口验收

1. `rejs_regex` 恶意回溯型 ReDoS 模式在不含反向引用与环视时呈 `O(N)` 线性完成；12 种 `TypedArray` 与 `Uint8Array` Base64/Hex 通过往返压测。
2. `./sh/clippy.sh` 与 `./test.sh` 全绿通过。

## 导航

- [上一工期：05](../05_builtin_core/README.md) | [返回工期总览](../README.md) | [下一工期：07](../07_async_module/README.md)
