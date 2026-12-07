# 051 集成最小化 wasmtime、惰性 Engine、借用安全 Store 与 WasmExternTable

目标包: `rejs_wasm`
目标文件: `crate/rejs_wasm/{Cargo.toml,clippy.toml}`, `crate/rejs_wasm/src/{lib.rs,error.rs,engine.rs,store.rs,extern_ref.rs}`
前置依赖: `008`, `039`

## 一、背景与动机

针对 `compat_matrix.nt` 中三大浏览器最新基准（Wasm 2.0/3.0、WasmGC、Exception Handling、Memory64、Relaxed SIMD、Tail Calls、Extended Const、Branch Hinting）以及原规划暴露出的四项硬缺陷：① 仅开 `cranelift,runtime,std` 无法编译 `ExternRef`/`WasmGC`/`Exceptions`/`SharedMemory`；② 启动即初始化 `wasmtime::Engine` 会把未用 Wasm 场景冷启动拖慢数毫秒；③ `WasmHostData(*mut Vm)` 在调用与导入回调间叠加 `&mut Vm` 触发别名 UB；④ 须严格定义 `WasmExternTable` 槽位回收与析构销毁次序。

## 二、核心设计与规范要求

1. **正确最小化的 `wasmtime` Cargo 特性（`Cargo.toml`, `clippy.toml`）**：
   - 使用 **`cargo add -p rejs_wasm wasmtime --no-default-features --features cranelift,runtime,std,gc,gc-drc,threads`**（不带版本号，取最新稳定版）。2026-12-07 核实：最新稳定版 `51.0.1` 与预发布 `52.0.0-rc.1` 都含 `cranelift`/`runtime`/`std`/`gc`/`gc-drc`/`threads`/`winch`/`async` 特性，最低 rustc 1.97；开工时以实际解析到的版本为准，特性清单用 `cargo info wasmtime` 复核。
   - 声明子包可选特性（名称与门面转发严格同名，见 `001r1`）：`wasm-winch = ["wasmtime/winch"]` 与 `wasm-jspi = ["wasmtime/async"]`（`winch = ["dep:wasmtime-winch", "std"]`，`async` 只拉入 `wasmtime-fiber` 而不含 `tokio`；`cargo tree` 严禁引入 `tokio`、`wasmtime-wasi`、`component-model`、`coredump`！）。
   - 根 `Cargo.toml` 启用了 `panic = "immediate-abort"`，必须验证 `cargo build --release -p rejs_wasm` 编译全绿；`clippy.toml` 保留极简同步豁免与全部 6 条 `std` 哈希禁用。
2. **惰性 `OnceCell` `Engine` 与全 3 浏览器 Wasm 配置（`engine.rs`）**：
   - `wasmtime::Engine` 通过单线程 `OnceCell` **严格惰性构造**（仅在脚本首次访问/编译 `WebAssembly` 时实例化，常规 JS 冷启动 `< 50 µs` 零税！）。
   - 开启全量 3 浏览器标志：`wasm_simd`、`wasm_relaxed_simd`、`wasm_multi_value`、`wasm_reference_types`、`wasm_bulk_memory`、`wasm_tail_call`、`wasm_extended_const`、`wasm_gc`、`wasm_function_references`、`wasm_exceptions`、`wasm_memory64`、`wasm_multi_memory`、`wasm_threads`、`wasm_branch_hinting`（均为 `wasmtime::Config` 上已核实的同名方法），配置 4 GiB 护栏内存与 epoch 中断绑定，支持 `Cranelift` / `Winch` / `.cwasm` AOT。
3. **无别名 UB `WasmStore` 与紧凑 `WasmExternTable`（`store.rs`, `extern_ref.rs`）**：
   - **`WasmStore` 拆分借用生命周期**：进入 `Func::call` 前释放外层涵盖 `Vm` 的 `&mut Vm`，通过独立指针持有 `Box<WasmStore>`，使 Wasm 回调 JS 导入函数重建 `&mut Vm` 时完全遵守 Stacked/Tree Borrows 无别名重叠 UB！
   - **`WasmExternTable`**：`null` 直接映射 `Option<ExternRef>::None`；**非堆立即数（`i32`/`f64`/`bool`/`undefined`）直接位编码进 `ExternRef` payload，零根表占槽！** 仅含 `GcPtr` 值进入受 GC 追踪根表，并在 payload `Drop` 中回收 `slot_id`；Major Full GC 前触发 `wasm_store.gc(...)` 避免跨图滞留；`Realm` 销毁强制**先 drop `WasmStore` 再清理 `WasmExternTable`**。
4. **Wasm 错误家族（`error.rs`）**：`WebAssembly.CompileError`、`LinkError`、`RuntimeError`（外加可选 `SuspendError`），继承 `Error.prototype` 并支持 `.stack` 与 `Error.isError`。

## 三、相对参考路径

- `./crate/rejs_wasm/src/`
- `./skill/rust.md`
- `./issue/compat_matrix.nt`
- `../git/v8/src/wasm/wasm-engine.cc`（`WasmEngine`：共享引擎、存储/模块登记与惰性创建）
- `../git/v8/src/wasm/wasm-engine.h`（引擎对外接口：同步/异步编译与实例化）
- `../git/v8/src/wasm/wasm-js.cc`（`WebAssembly` 命名空间的完整 JS API）
- `../git/v8/src/wasm/wasm-js.h`（JS API 安装入口与回调声明）
- `../git/v8/src/wasm/c-api.h`（Wasm C API：引擎/存储/实例的宿主边界）
- `../git/v8/src/wasm/c-api.cc`（C API 实现：生命周期与错误传递）
- `../git/v8/src/wasm/wasm-features.cc`（`WasmEnabledFeatures`：各提案开关的启用判定）
- `../git/v8/src/wasm/wasm-features.h`（特性位定义清单）
- `../git/v8/src/wasm/wasm-limits.h`（内存页数等护栏常量）
- `../git/v8/src/wasm/wasm-objects.h`（Wasm 包装对象布局）
- `../git/v8/src/wasm/wasm-objects.cc`（各 Wasm 包装对象的内部槽操作）
- `../git/v8/src/wasm/module-compiler.cc`（编译流水线：同步/分层编译与缓存）
- `../git/v8/src/wasm/wasm-result.cc`（`CompileError`/`LinkError`/`RuntimeError` 的构造）
- `../git/v8/src/builtins/wasm.tq`（`WebAssembly.*Error` 构造器与原型链）

## 四、验收标准与执行命令

1. 验证 `cargo check -p rejs_wasm`、`--features wasm-winch`、`--features wasm-jspi` 与 **`cargo build --release -p rejs_wasm`** 均成功，且 `cargo tree -p rejs_wasm` 零 `tokio`/`wasmtime-wasi`。
2. 单元测试覆盖：未碰 Wasm 零 `Engine` 初始化开销、50 轮 Minor GC 下 `WasmExternTable` 立即数零占槽 + `GcPtr` 正常重定位 + `Drop` 槽复用 + Wasm 回调导入 JS 再调回 Wasm 无 UB。
3. `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
