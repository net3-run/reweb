# 054 实现异步 compile/instantiate、流式钩子与 rejs/rejs_capi 挂载

目标包: `rejs_wasm`, `rejs`, `rejs_capi`
目标文件: `crate/rejs_wasm/src/{async_api.rs,install.rs}`, `crate/rejs_wasm/tests/wasm_js_api.rs`
前置依赖: `036`, `053`

## 一、背景与动机

现代 Web 应用绝大多数通过 `await WebAssembly.instantiate(bytes, imports)` 或 `await WebAssembly.instantiateStreaming(fetch(...), imports)` 加载模块。本单将异步与流式 API 接入 `rejs_vm` 的微任务 `JobQueue`，并暴露统一入口 `install_wasm(&mut Vm, realm)` 在 `rejs` 与 `rejs_capi` 的 `wasm` 特性下自动挂载到全局 `WebAssembly` 对象。

## 二、核心设计与规范要求

1. **异步与流式 API（`async_api.rs`）**：
   - `WebAssembly.compile(bufferSource)` -> 返回 `Promise<WebAssembly.Module>`（经 `JobQueue` 异步决断，校验失败以 `CompileError` reject 而非同步 throw）。
   - `WebAssembly.instantiate(bufferSource | module, importObject?)` -> 按入参类型返回 `Promise<{ module, instance }>` 或 `Promise<Instance>`（连接错误以 `LinkError` reject）。
   - `WebAssembly.compileStreaming(source)` 与 `WebAssembly.instantiateStreaming(source, importObject?)`：在 `Realm` 上提供可插拔宿主字节流提取回调 `WasmStreamHook`（支持 `miniblink132` 宿主把 `Response` 对象解包为字节切片；无流式宿主回调时若传入 Promise-like `{ arrayBuffer() }` 亦可自动兼容消费，否则按规范以 `TypeError` reject）。
2. **统一安装入口与特性门控（`install.rs`）**：
   - 提供 `pub fn install_wasm(vm: &mut Vm, realm: RealmId)`：创建并冻结标准 `WebAssembly` 命名空间对象（`[Symbol.toStringTag] = "WebAssembly"`）、挂载全部静态方法与构造器及三个错误类到全局对象。
   - 在 `rejs`（`Engine`/`Context`）和 `rejs_capi`（`JS_NewContext`）中受 `#[cfg(feature = "wasm")]` 自动触发挂载；当关闭 `wasm` 特性时，全局不存在 `WebAssembly` 且二进制完全剔除 `rejs_wasm` 与 `wasmtime`。
3. **集成测试套件（`tests/wasm_js_api.rs`）**：
   - 覆盖真实手写 `.wasm` 字节码模块测试：SIMD128 / 递归 / 内存共享 / `table` 间接调用 / `global` `i64` / `multi-value` / `async instantiate` / `externref` 穿透 GC / 异常穿透，及连续创建销毁多个 `Realm` 零资源泄漏校验。

## 三、相对参考路径

- `./crate/rejs_wasm/src/`
- `./rejs/src/`
- `./crate/rejs_capi/src/`
- `./skill/rust.md`

## 四、验收标准与执行命令

1. 运行 `cargo test -p rejs_wasm` 与 `cargo test -p rejs`（开启与关闭 `--no-default-features`）全绿通过。
2. `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
