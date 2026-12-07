# 工期 10：WebAssembly 运行时与全 3 浏览器标准 JS API（`rejs_wasm`）

基于 Rust 生态执行与冷编译综合最快的 `wasmtime`（锁定 `^51`：`cranelift,runtime,std,gc,gc-drc,threads` + 可选 `wasm-winch` / `wasm-jspi`），以 **惰性 `OnceCell` 零冷启动税** 实现独立可选包 `rejs_wasm`，完整覆盖三浏览器支持的 Wasm 2.0/3.0、`ResourceLimiter` 防增长 UAF、`WasmGC`、`Exception Handling`（`Tag`/`Exception`/`JSTag`）、`Memory64`、`toResizableBuffer`/`toFixedLengthBuffer`、`JS String Builtins` 与可选 `JSPI`（Wave 6 仅交付 `rejs_wasm` 本包，`rejs_capi`/`rejs` 装配于 `044`/`059` 无冲突汇合）。

- 波次：第 6 波（与 [08_capi_miniblink](../08_capi_miniblink/README.md) `040`..`043`、[09_jit_baseline](../09_jit_baseline/README.md)、[11_temporal_intl](../11_temporal_intl/README.md) 并行）
- 涉及包：`rejs_wasm`
- 前置工期：[07_async_module](../07_async_module/README.md)
- 下游解锁：[044_capi_eval_job_mod_ext](../08_capi_miniblink/044_capi_eval_job_mod_ext.md)、[12_bench_compat](../12_bench_compat/README.md)

## 任务清单

- [051_wasm_engine_store.md](051_wasm_engine_store.md) 集成最小化 `wasmtime`（`gc`/`threads`/惰性 `OnceCell`）、借用安全 `WasmStore` 与 `WasmExternTable`（包：`rejs_wasm`；前置 `008`, `039`）
- [052_wasm_mem_table_global.md](052_wasm_mem_table_global.md) 实现 `ResourceLimiter` 内存增长拦截、Memory64、`toResizableBuffer`、`Table`/`Global` 与 `Tag`/`Exception`（包：`rejs_wasm`；前置 `011`, `051`）
- [053_wasm_module_instance_trampoline.md](053_wasm_module_instance_trampoline.md) 实现 `Module`/`customSections`、`Instance`、JS String Builtins 与 Top-16 `TypedFunc`（包：`rejs_wasm`；前置 `052`）
- [054_wasm_async_streaming_bind.md](054_wasm_async_streaming_bind.md) 实现异步/零-`dyn` 流式加载、可选 JSPI 与 `install_wasm`（不改 `rejs_capi`/`rejs`）（包：`rejs_wasm`；前置 `036`, `053`）

## 出口验收

1. 纯计算 Wasm 吞吐接近原生且未访问 `WebAssembly` 时冷启动 0 毫秒惩罚；Wasm 内部 `memory.grow` 100% 精确触发 `ArrayBuffer` 分离/更新无 UAF。
2. `cargo build --release -p rejs_wasm`（含 `panic = "immediate-abort"`）与 `--no-default-features`（零 `wasmtime`）均全绿通过。

## 导航

- [上一工期：09](../09_jit_baseline/README.md) | [返回工期总览](../README.md) | [下一工期：11](../11_temporal_intl/README.md)
