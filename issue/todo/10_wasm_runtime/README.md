# 工期 10：WebAssembly 运行时与零拷贝 JS API（`rejs_wasm`）

基于 Rust 生态执行与冷编译综合最快的 `wasmtime`（`default-features = false` 仅开启 `cranelift` / `runtime` / `std`，可选 `wasm-winch` 单遍基线编译器），实现独立可选包 `rejs_wasm`（特性 `wasm` 默认开启），做到 4 GiB 护栏线性内存零拷贝共享 `ArrayBuffer`、Top-16 `TypedFunc` 零分配跳板、移动式 GC 安全 `externref` 桥以及完整异步/流式 WebAssembly JS API。

- 波次：第 6 波（与 [08_capi_miniblink](../08_capi_miniblink/README.md)、[09_jit_baseline](../09_jit_baseline/README.md)、[11_temporal_intl](../11_temporal_intl/README.md) 并行）
- 涉及包：`rejs_wasm`、`rejs`、`rejs_capi`
- 前置工期：[07_async_module](../07_async_module/README.md)
- 下游解锁：[12_bench_compat](../12_bench_compat/README.md)

## 任务清单

- [051_wasm_engine_store.md](051_wasm_engine_store.md) 集成最小化 `wasmtime` 引擎、AOT 缓存、`WasmExternTable` 与 Wasm 错误家族（包：`rejs_wasm`；前置 `008`, `039`）
- [052_wasm_mem_table_global.md](052_wasm_mem_table_global.md) 实现零拷贝 `Memory.buffer`（`ArrayBuffer` / `SharedArrayBuffer`）、`Table` 与 `Global`（包：`rejs_wasm`；前置 `011`, `051`）
- [053_wasm_module_instance_trampoline.md](053_wasm_module_instance_trampoline.md) 实现 `validate`/`Module`/`Instance` 与 Top-16 零分配 `TypedFunc` 跳板（包：`rejs_wasm`；前置 `052`）
- [054_wasm_async_streaming_bind.md](054_wasm_async_streaming_bind.md) 实现异步 `compile`/`instantiate`、流式加载钩子及 `rejs`/`rejs_capi` 挂载（包：`rejs_wasm`, `rejs`, `rejs_capi`；前置 `036`, `053`）

## 出口验收

1. 纯计算 Wasm 内核吞吐达到近原生（Cranelift 优化 JIT 水平），`Memory.buffer` 零拷贝直读写与 `grow()` 分离语义完全正确。
2. 关闭 `--no-default-features` 时 `rejs` 与 `rejs_capi` 零 `wasmtime` 依赖与编译负担；`./sh/clippy.sh` 与 `./test.sh` 全绿通过。

## 导航

- [上一工期：09](../09_jit_baseline/README.md) | [返回工期总览](../README.md) | [下一工期：11](../11_temporal_intl/README.md)
