# 工期 08：纯原生现代 C ABI（include/rejs.h）与 Blink/Tauri 宿主集成

彻底抛弃历史遗留的 QuickJS `JS_DupValue`/`JS_FreeValue` 引用计数兼容层，在 `rejs_capi` 中从零打造**单一、现代、面向移动分代 GC 与裁剪版 Chromium/Blink 及 Tauri 宿主**的 `include/rejs.h` 原生 C ABI（`cdylib` + `staticlib` + `rlib`）。

- 波次：第 6 波（`040`..`043` 与 [09_jit_baseline](../09_jit_baseline/README.md)、[10_wasm_runtime](../10_wasm_runtime/README.md)、[11_temporal_intl](../11_temporal_intl/README.md) 并行；`044` 汇总可选扩展，`045` 全栈实机联调与 ASan 压测）
- 涉及包：`rejs_capi`
- 前置工期：[07_async_module](../07_async_module/README.md)（`044` 另待 `054`, `056`, `058`；`045` 待 `050`, `076`）
- 下游解锁：[12_bench_compat](../12_bench_compat/README.md)

## 任务清单

- [040_capi_core_handle.md](040_capi_core_handle.md) 实现 ABI 契约、O(1) `RejsHandleScope`、`PersistTable`、`RejsRt` 与 `RejsCtx`（包：`rejs_capi`；前置 `039`）
- [041_capi_val_str_buf.md](041_capi_val_str_buf.md) 实现 `RejsVal`、零拷贝外部字符串、`ArrayBuffer` 与 12 种 `TypedArray` C API（包：`rejs_capi`；前置 `040`）
- [042_capi_obj_class_func.md](042_capi_obj_class_func.md) 实现对象/属性/宿主类内联字段与统一 `RejsCallInfo` 函数 C API（包：`rejs_capi`；前置 `040`）
- [043_capi_dom_gc_hook.md](043_capi_dom_gc_hook.md) 实现 7 钩子 Blink DOM 拦截器、`SCAN->FREE` 两阶段弱析构与协同宿主 GC 追踪（包：`rejs_capi`；前置 `041`, `042`）
- [044_capi_eval_job_mod_ext.md](044_capi_eval_job_mod_ext.md) 实现求值/`.rjsb`/微任务前后钩子/ESM 与 `#ifdef REJS_FEATURE_*` 可选扩展（包：`rejs_capi`；前置 `041`, `042`, `043`, `054`, `056`, `058`）
- [045_capi_verify_stress.md](045_capi_verify_stress.md) 实现 C99 严格校验、导出表全量比对、C++20 Blink 模拟宿主演练与 ASan/UBSan 压测（包：`rejs_capi`；前置 `044`, `050`, `076`）

## 出口验收

1. `include/rejs.h` 导出的全部 `REJS_API` 符号与 `librejs_capi.a` 导出表 100% 双向一致；完全不含 `qjs-compat` 与 `JS_*` 历史符号。
2. C++20 模拟 Blink DOM 宿主在 `-fsanitize=address,undefined` 与高强度 Minor/Major GC 交替运行下零悬垂、零泄漏、零未定义行为；`./sh/clippy.sh` 与 `./test.sh` 全绿通过。

## 导航

- [上一工期：07](../07_async_module/README.md) | [返回工期总览](../README.md) | [下一工期：09](../09_jit_baseline/README.md)
