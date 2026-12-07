# 工期 06：三+一段式正则引擎与扩展内建库

手写零依赖三段式正则引擎 `rejs_regex`（Brimstone 双重预过滤 + Lazy DFA 存在性/拒识 + 最左优先 PikeVM/`ClearCapture` + `/v`），并按 `HandleScope` 根纪律补齐 `RegExp`（`FastProtoGuard` + `RegExp.escape`）、`Map`/`Set`/`Weak*`、`TypedArray` + `Atomics`（含 `notify` 与抗 UAF 可调视图）、`BigInt`（复用 `rejs_object` 算术核）/`Date`（`tz-system` 无重复 TZDB）与 `Proxy`/`Reflect`（复用 `rejs_vm` MOP 核）。

- 波次：`029` 第 2 波（前置 `01`, `065`）；`030`..`034` 第 4 波（与 [05_builtin_core](../05_builtin_core/README.md) 并行）
- 涉及包：`rejs_regex`、`rejs_builtin`
- 前置工期：[01_workspace_core](../01_workspace_core/README.md)（`029`）、[04_vm_ic](../04_vm_ic/README.md)（`030`..`034`）
- 下游解锁：[07_async_module](../07_async_module/README.md)、[077_regex_jit_irregexp](../15_regex_jit_v8_parity/077_regex_jit_irregexp.md)

## 任务清单

- [029_regex_engine.md](029_regex_engine.md) 实现手写 ES2025 正则引擎（SIMD 双预过滤 + Lazy DFA(`test`) + 最左优先 PikeVM(`exec`) + `/v`）（包：`rejs_regex`；前置 `004`, `005`, `065`）
- [030_builtin_regexp_bind.md](030_builtin_regexp_bind.md) 实现 `RegExp`、`RegExp.escape`、`FastProtoGuard` 与每 Realm 编译缓存（包：`rejs_builtin`；前置 `020`, `025`, `029`）
- [031_builtin_collection.md](031_builtin_collection.md) 实现 `Map`/`Set`（7 集合运算 + `getOrInsert*`）与含非注册 `Symbol` 的 `Weak*` 集合（包：`rejs_builtin`；前置 `008`, `020`, `023`）
- [032_builtin_typed_array.md](032_builtin_typed_array.md) 实现可调 `ArrayBuffer`（防 UAF）、`DataView`、12 种 `TypedArray`、Base64/Hex 与 `Atomics`（包：`rejs_builtin`；前置 `011`, `024`）
- [033_builtin_bigint_date.md](033_builtin_bigint_date.md) 实现 `BigInt`（绑定 `rejs_object` 算术核）与无重复 TZDB `Date` 解析（包：`rejs_builtin`；前置 `004`, `020`）
- [034_builtin_proxy_reflect.md](034_builtin_proxy_reflect.md) 实现 `Proxy` 与 `Reflect` 薄 JS 绑定（委托 `rejs_vm` MOP 核）（包：`rejs_builtin`；前置 `020`, `023`）

## 出口验收

1. `rejs_regex` 恶意 ReDoS 模式呈 `O(N)` 线性完成且 `/a|ab/`、`/a+?/` 严格恪守 ECMAScript 最左优先语义；可调缓冲 `TypedArray` 零 UAF；`Date` 零多余内嵌 TZDB。
2. `./sh/clippy.sh` 与 `./test.sh` 全绿通过。

## 导航

- [上一工期：05](../05_builtin_core/README.md) | [返回工期总览](../README.md) | [下一工期：07](../07_async_module/README.md)
