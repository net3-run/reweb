# 051 集成最小化 wasmtime 引擎、AOT 缓存与 WasmExternTable GC 桥

目标包: `rejs_wasm`
目标文件: `crate/rejs_wasm/{Cargo.toml,clippy.toml}`, `crate/rejs_wasm/src/{lib.rs,error.rs,engine.rs,store.rs,extern_ref.rs}`
前置依赖: `008`, `039`

## 一、背景与动机

主流三大浏览器均完整支持 WebAssembly 2.0/3.0（`simd128`、多返回值、引用类型、`tail-call`、共享内存）。在 Rust 生态中，Bytecode Alliance 官方的 `wasmtime` 凭借 `Cranelift` 优化 JIT（1.4x–1.8x 原生 C 速度）与 4 GiB 虚拟内存护栏页（消除每条读写边界检查）稳居执行性能榜首，且其可选 `Winch` 单遍编译器带来 15x–20x 冷编译加速。本单以最小化特性裁剪集成 `wasmtime`，避免拉入 WASI / Component Model / tokio / DWARF 体积膨胀。

## 二、核心设计与规范要求

1. **最小化 `wasmtime` 依赖配置（`Cargo.toml` & `clippy.toml`）**：
   - 使用 `cargo add -p rejs_wasm wasmtime --no-default-features --features cranelift,runtime,std`，并定义透传可选特征 `wasm-winch = ["wasmtime/winch"]`。严禁开启 `component-model`、`wasi`、`async`、`debug-builtins` 或 `coredump`。
   - `crate/rejs_wasm/clippy.toml` 豁免同步原语（封装 `wasmtime` 内部线程模型），但仍强制保留 6 条 `std` HashMap/Set 禁用规则。
2. **Engine 配置与 AOT `.cwasm` 缓存（`engine.rs`）**：
   - 配置 `wasmtime::Config`：开启 `wasm_simd(true)`、`wasm_multi_value(true)`、`wasm_reference_types(true)`、`wasm_tail_call(true)`、`wasm_threads(true)`（按需）、`memory_reservation(4 GiB)` 与护栏页（确保 x86_64/AArch64 零显式边界检查指令）；启用 epoch interruption 绑定 `Vm` 中断器。
   - 支持可切换编译策略：`Strategy::Cranelift`（默认最高运行时速度）与 `Strategy::Winch`（`#[cfg(feature = "wasm-winch")]` 极速冷启动），并暴露 `.cwasm` 预编译序列化/零拷贝加载接口。
3. **Per-Realm `WasmStore` 与移动 GC 安全的 `WasmExternTable`（`store.rs`, `extern_ref.rs`）**：
   - `WasmStore` 持有单线程 `wasmtime::Store<WasmHostData>` 挂载在目标 `Realm` 上；`WasmHostData` 直接包含当前 `Vm` 指针供导入函数零锁回调。
   - `WasmExternTable`：在 JS 与 Wasm 间传递 `externref` 时，将任意 JS `Value` 存放在受 `rejs_gc` 强扫描更新的句柄槽位中（复用 `Root` 槽位策略），并向 Wasm 暴露稳定 `u32` ID（封装为 `wasmtime::ExternRef`），确保 Minor GC 移动对象后不悬垂且 Wasm 丢弃 `externref` 后及时释放 JS 引用。
4. **Wasm 错误体系（`error.rs`）**：
   - 创建并注册 `WebAssembly.CompileError`、`WebAssembly.LinkError`、`WebAssembly.RuntimeError`（均继承自 `Error.prototype` 并带懒构造 `.stack`）。

## 三、相对参考路径

- `./crate/rejs_wasm/src/`
- `./skill/rust.md`
- `./issue/index.md`

## 四、验收标准与执行命令

1. 验证 `cargo check -p rejs_wasm` 与 `cargo check -p rejs_wasm --features wasm-winch` 均编译通过，检查 `cargo tree -p rejs_wasm` 不包含 `tokio`、`wasmtime-wasi`、`wasmtime-component-macro`。
2. 单元测试覆盖：`WasmExternTable` 经历 50 次 Minor GC 后 JS 对象引用仍完整存活且释放后可正常回收；3 种 `WebAssembly.*Error` 原型链与 `Error.isError` 检查通过。
3. 运行 `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
