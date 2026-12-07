# 054 实现异步/流式加载、可选 JSPI 与 install_wasm（零 W6 冲突）

目标包: `rejs_wasm`
目标文件: `crate/rejs_wasm/src/{async_api.rs,jspi.rs,install.rs}`, `crate/rejs_wasm/tests/wasm_js_api.rs`
前置依赖: `036`, `053`

## 一、背景与动机

现代 Web 应用与 Wasm 评测以 `compile`/`instantiate`/`instantiateStreaming` 为主流入口，三大浏览器亦最新支持 **JSPI（`WebAssembly.Suspending` / `WebAssembly.promising`）**。为彻底避免 Wave-6 与 `044`/`056`/`058` 并行开发时的 Git 合并冲突，**本单严格仅交付 `crate/rejs_wasm` 本包（导出 `install_wasm`）**，不直接修改 `rejs_capi` 或 `rejs`（分别由 `044` 与 `059` 无冲突汇合装配）。

## 二、核心设计与规范要求

1. **异步与零-`dyn` 流式 API（`async_api.rs`，禁用复数 `bytes`/`imports`，改用 `wasm_buf`/`import_obj`）**：
   - `WebAssembly.compile(wasm_buf)`、`WebAssembly.instantiate(source, import_obj?)` 接入 `036` `JobQueue` 异步决断，错误以 `CompileError`/`LinkError` reject。
   - `compileStreaming` / `instantiateStreaming`（兼容可选 `{ builtins, importedStringConstants }` 选项）：在 `Realm` 提供**零-`dyn` 静态函数指针表 `WasmStreamHook`** 供宿主解包 `Response`，无宿主回调时支持自动消费 `{ arrayBuffer() }`。
2. **可选 JSPI（`jspi.rs`，受 `#[cfg(feature = "wasm-jspi")]` 门控）**：
   - 基于 `wasmtime` `async` 纤程（无 `tokio`）实现 `new WebAssembly.Suspending(fn)` 与 `WebAssembly.promising(wasmFn)`，让同步 Wasm 导出通过挂起纤程 `await` JS `Promise`，并在非法嵌套同步跨界挂起时抛 `WebAssembly.SuspendError`。
3. **统一安装入口与集成测试（`install.rs`, `tests/wasm_js_api.rs`）**：
   - 提供 `pub fn install_wasm(vm: &mut Vm, realm: RealmId)`：创建并挂载 `WebAssembly` 命名空间与全部构造器/错误类（严禁直接修改 `rejs_capi`/`rejs`，彻底消除 `JS_NewContext`/`miniblink132` 历史命名）。
   - `tests/wasm_js_api.rs` 覆盖真 Wasm 二进制：SIMD128 / Relaxed SIMD / WasmGC 结构体 / Exception Handling `Tag` / Memory64 / `toResizableBuffer` / `JS String Builtins` / `JSPI`（`#[cfg(feature = "wasm-jspi")]`）/ `externref` 穿透 GC 与连续销毁多 `Realm` 配额无泄漏。

## 三、相对参考路径

- `./crate/rejs_wasm/src/`
- `./crate/rejs_wasm/tests/`
- `./skill/rust.md`
- `./issue/compat_matrix.nt`
- `../git/v8/src/wasm/streaming-decoder.cc`（流式解码：分块接收/增量解码/编译的流水线）
- `../git/v8/src/wasm/wasm-js.cc`（`WebAssembly.compile`/`instantiate`/`compileStreaming`/`instantiateStreaming`/`Suspending`/`promising`）
- `../git/v8/src/wasm/wasm-engine.cc`（异步编译作业的调度与结果决议）
- `../git/v8/src/wasm/stacks.cc`（栈切换：JSPI 的主栈/次栈保存恢复）
- `../git/v8/src/wasm/stacks.h`（栈切换相关类型与接口）
- `../git/v8/src/builtins/builtins-wasm-gen.cc`（JSPI 挂起/恢复/拒绝的内建生成）
- `../git/v8/src/runtime/runtime-wasm.cc`（JSPI 相关运行时入口）
- `../git/v8/include/v8-wasm.h`（`WasmStreaming`：宿主流式加载回调接口 = 对照 `WasmStreamHook`）
- `../git/v8/src/api/api.cc`（`Isolate::SetWasmStreamingCallback`：可选能力回调注册）
- `../git/v8/test/wasm-js/`（WebAssembly JS API 一致性用例库）
- `../git/v8/test/wasm-spec-tests/`（规格测试二进制与驱动脚本）

## 四、验收标准与执行命令

1. 运行 `cargo test -p rejs_wasm`、`cargo test -p rejs_wasm --features wasm-winch` 与 `cargo test -p rejs_wasm --features wasm-jspi` 全绿通过。
2. `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
