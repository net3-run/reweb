# 工期 08：C ABI 封装与 miniblink132 QuickJS 原位替换

构建同时导出原生极简 C ABI（`include/rejs.h`）与完整 QuickJS + `miniblink132` 扩展兼容层（`include/rejs_qjs_compat.h`）的 `rejs_capi`（`cdylib` + `staticlib`），通过 `CapiHandleTable` 无缝桥接移动式分代 GC 与引用计数 C 句柄模型，并通过真实 C++ 链接与符号等价核查确保可直接替换 `../git/miniblink132/quickjs/`。

- 波次：第 6 波（与 [09_jit_baseline](../09_jit_baseline/README.md)、[10_wasm_runtime](../10_wasm_runtime/README.md)、[11_temporal_intl](../11_temporal_intl/README.md) 并行）
- 涉及包：`rejs_capi`
- 前置工期：[07_async_module](../07_async_module/README.md)
- 下游解锁：[12_bench_compat](../12_bench_compat/README.md)

## 任务清单

- [040_capi_handle_core.md](040_capi_handle_core.md) 实现 `CapiHandleTable` 移动 GC 句柄桥与原生版本化 `rejs.h`（包：`rejs_capi`；前置 `008`, `039`）
- [041_capi_qjs_runtime_val.md](041_capi_qjs_runtime_val.md) 实现 QuickJS Runtime/Context/Value/String 兼容层与 `rejs_qjs_compat.h`（包：`rejs_capi`；前置 `040`）
- [042_capi_qjs_prop_class.md](042_capi_qjs_prop_class.md) 实现 QuickJS Atom/Property/Prototype/Class/CFunction 兼容层（包：`rejs_capi`；前置 `041`）
- [043_capi_qjs_eval_buf_job.md](043_capi_qjs_eval_buf_job.md) 实现 Eval/Bytecode/JSON/TypedArray/Promise/JobQueue/Module/Stack 兼容层（包：`rejs_capi`；前置 `042`）
- [044_capi_miniblink_hook.md](044_capi_miniblink_hook.md) 实现 `miniblink132`（`weolar`）全套专属扩展钩子与拦截器（包：`rejs_capi`；前置 `043`）
- [045_capi_miniblink_verify.md](045_capi_miniblink_verify.md) C++ 宿主实机编译链接、`nm` 符号表 100% 对齐校验与 ASan 零泄漏验证（包：`rejs_capi`；前置 `044`）

## 出口验收

1. `../git/miniblink132/quickjs/{MiniV8Api.cpp,MiniV8Impl.cpp}` 与 `../git/miniblink132/fastmake/QjsFastMake.cpp` 引用的全部约 170 个 `JS_*` 符号在 `librejs_capi.a` 中 100% 导出且 ABI 签名一致。
2. C++ 测试桩在开启 AddressSanitizer 下通过 DOM 拦截器、两阶段弱回收、`ExternalString`、`TypedArray` 与微任务回调全部校验；`./sh/clippy.sh` 与 `./test.sh` 全绿通过。

## 导航

- [上一工期：07](../07_async_module/README.md) | [返回工期总览](../README.md) | [下一工期：09](../09_jit_baseline/README.md)
