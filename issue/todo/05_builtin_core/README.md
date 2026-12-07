# 工期 05：核心内建对象与 SIMD 标准库

在寄存器 VM 与 4-Way PIC 之上，按模块正交并发实现 ES2026 核心内建对象：`Object`/`Function`/`Symbol`、`Array`（含稳定 TimSort）、`String`（SIMD 快路径）、`Number`/`Math`/`Boolean`/`Error`/URI、SIMD 单遍 `JSON` 以及高速 Realm 引导注册器。

- 波次：第 4 波（与 [06_builtin_ext](../06_builtin_ext/README.md) 的 `030`..`034` 并行）
- 涉及包：`rejs_builtin`
- 前置工期：[04_vm_ic](../04_vm_ic/README.md)
- 下游解锁：[07_async_module](../07_async_module/README.md)

## 任务清单

- [023_builtin_object_func_sym.md](023_builtin_object_func_sym.md) 实现 `Object`、`Function`、`Symbol`（含 `Object.groupBy` 与 `Symbol.dispose`/`asyncDispose`）（包：`rejs_builtin`；前置 `020`, `022`）
- [024_builtin_array_timsort.md](024_builtin_array_timsort.md) 实现 `Array` 全套方法、Elements Kind 快路径与手写稳定 TimSort（包：`rejs_builtin`；前置 `011`, `020`）
- [025_builtin_string_simd.md](025_builtin_string_simd.md) 实现 `String` 全套方法、`isWellFormed` 与 SIMD 快路径（包：`rejs_builtin`；前置 `009`, `020`）
- [026_builtin_number_math_bool.md](026_builtin_number_math_bool.md) 实现 `Number`、`Math`（含 `f16round`/`sumPrecise`）、`Boolean`、`Error`（含 `Error.isError`/`SuppressedError`）与 URI 编解码（包：`rejs_builtin`；前置 `004`, `021`）
- [027_builtin_json_simd.md](027_builtin_json_simd.md) 实现手写 SIMD 单遍 `JSON.parse` 与 `zmij`/`itoa` 高速 `JSON.stringify`（包：`rejs_builtin`；前置 `010`, `024`, `025`）
- [028_builtin_realm_init.md](028_builtin_realm_init.md) 实现 Realm 原型快速引导、`globalThis`、`console` 钩子与可选扩展注册入口（包：`rejs_builtin`；前置 `023`..`027`）

## 出口验收

1. 新建上下文初始化延迟 < 50 µs；`JSON.parse` / `JSON.stringify` 与数组排序基准超越 QuickJS。
2. `./sh/clippy.sh` 与 `./test.sh` 全绿通过。

## 导航

- [上一工期：04](../04_vm_ic/README.md) | [返回工期总览](../README.md) | [下一工期：06](../06_builtin_ext/README.md)
