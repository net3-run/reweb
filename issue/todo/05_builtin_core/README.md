# 工期 05：核心内建对象与 SIMD 标准库

在寄存器 VM 与 `ValidityCell` 4-Way PIC 之上，遵循 **移动式 GC `HandleScope` 根保护纪律**，按模块正交并发实现 ES2026 核心内建对象：`Object`/`Function`/`Symbol`、`Array`（UTF-16 字典序稳定 TimSort）、`String`（SIMD + `toLocale*` + `isWellFormed`）、`Number`/`Math`（`xsum` + `f16round`）/`Error`（`Error.isError` + `SuppressedError`）/URI、直构流式 SIMD `JSON`（含 `rawJSON` 与 `context.source`）以及 `BuiltinHookTable` Realm 引导注册器。

- 波次：第 4 波（与 [06_builtin_ext](../06_builtin_ext/README.md) 的 `030`..`034` 并行）
- 涉及包：`rejs_builtin`
- 前置工期：[04_vm_ic](../04_vm_ic/README.md)
- 下游解锁：[07_async_module](../07_async_module/README.md)、[068_snapshot_realm_prebuild](../13_macro_snapshot/068_snapshot_realm_prebuild.md)

## 任务清单

- [023_builtin_object_func_sym.md](023_builtin_object_func_sym.md) 实现 `Object`、`Function`、`Symbol`（含 `Object.groupBy` 与 `Symbol.dispose`/`asyncDispose`）（包：`rejs_builtin`；前置 `020`, `022`）
- [024_builtin_array_timsort.md](024_builtin_array_timsort.md) 实现 `Array` 全套方法、`ElemKind` 快路径与 UTF-16 字典序稳定 TimSort（包：`rejs_builtin`；前置 `011`, `020`）
- [025_builtin_string_simd.md](025_builtin_string_simd.md) 实现 `String` 全套方法（含 `toLocale*`/`trimLeft|Right`/`isWellFormed`）与 SIMD 快路径（包：`rejs_builtin`；前置 `009`, `020`）
- [026_builtin_number_math_bool.md](026_builtin_number_math_bool.md) 实现 `Number`（2..36 进制）、`Math`（`xsum`/`f16round`/`fastrand`）、`Boolean`、`Error` 与 URI（包：`rejs_builtin`；前置 `004`, `020`, `021`）
- [027_builtin_json_simd.md](027_builtin_json_simd.md) 实现直构流式 SIMD `JSON`（含 ES2025 `rawJSON`/`isRawJSON`/`context.source`）（包：`rejs_builtin`；前置 `010`, `024`, `025`）
- [028_builtin_realm_init.md](028_builtin_realm_init.md) 实现 Realm 原型快速引导、`BuiltinHookTable` 与零-`dyn` `ConsoleSink`（包：`rejs_builtin`；前置 `023`..`027`）

## 出口验收

1. 全部重入 `vm.call` / 分配路径严格遵守 `HandleScope` 根保护并在 `gc-stress` 压测全绿；`JSON.parse`/`stringify` 单遍直构吞吐稳超 V8。
2. `./sh/clippy.sh` 与 `./test.sh` 全绿通过。

## 导航

- [上一工期：04](../04_vm_ic/README.md) | [返回工期总览](../README.md) | [下一工期：06](../06_builtin_ext/README.md)
