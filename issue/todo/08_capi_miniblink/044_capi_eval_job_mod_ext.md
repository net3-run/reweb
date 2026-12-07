# 044 实现 C ABI 求值/快照/微任务/ESM 与可选特性扩展接口

目标包: `rejs_capi`
目标文件: `crate/rejs_capi/src/{eval.rs,job.rs,module.rs,ext.rs}`, `crate/rejs_capi/include/rejs.h`
前置依赖: `041`, `042`, `043`, `054`, `056`, `058`

## 一、背景与动机

真实浏览器或桌面框架需要通过 `rejs_capi` 执行脚本、持久化 `.rjsb` 字节码快照、接入平台微任务泵、定制 ESM 加载策略，并按编译开关选择性使用 `wasm`/`temporal`/`intl`/`jit`/`opt-jit`/`snapshot`。由本单统一收口所有 L5 可选包的 C ABI 扩展，彻底消除 Wave-6 多卡并发写入 `rejs_capi` 的冲突。

## 二、核心设计与规范要求

1. **求值、`.rjsb` 快照与异常栈（`eval.rs`）**：
   - `rejs_eval` / `rejs_eval_with_this`（支持 `REJS_EVAL_SCRIPT` / `REJS_EVAL_MODULE` / `REJS_EVAL_STRICT`）、`rejs_compile`、`rejs_bc_encode`、`rejs_bc_decode`、`rejs_bc_eval`、`rejs_bc_eval_with_args`、`rejs_detect_module`。
   - `rejs_json_parse` / `rejs_json_stringify`；`rejs_throw` / `rejs_throw_error` / `rejs_has_exception` / `rejs_take_exception` / `rejs_err_stack`。
2. **Promise、微任务前后钩子泵与 ESM 加载器（`job.rs`, `module.rs`）**：
   - `rejs_promise_new_resolver`、`rejs_promise_state`、`rejs_rt_set_rejection_hook`、`rejs_enqueue_microtask`、`rejs_drain_microtask(rt, job_hook, cb_data)`（成对触发 **`REJS_JOB_PRE`/`REJS_JOB_POST`** 对齐 Chromium MicrotaskScope 平衡检查）。
   - `rejs_rt_set_module_loader(rt, resolve_cb, load_cb, meta_cb, opaque)`（支持 `with { type: "json" | "text" }` 属性传递）、`rejs_mod_new_native`/`add_export`/`set_export`/`eval`。
3. **条件特性 C ABI 扩展（`ext.rs` & `include/rejs.h` `#ifdef REJS_FEATURE_*`）**：
   - `#[cfg(feature = "wasm")]` (`REJS_FEATURE_WASM`)：`rejs_wasm_set_streaming_hook`、`rejs_wasm_mem_view` 零拷贝访问、`rejs_wasm_enable_jspi`。
   - `#[cfg(feature = "temporal")]` (`REJS_FEATURE_TEMPORAL`)：`rejs_temporal_set_tz_hook`。
   - `#[cfg(feature = "intl")]` (`REJS_FEATURE_INTL`)：`rejs_intl_load_data_blob`、`rejs_intl_set_default_locale`。
   - `#[cfg(feature = "jit")]` / `opt-jit` (`REJS_FEATURE_JIT`/`REJS_FEATURE_OPT_JIT`)：`rejs_jit_set_config`（动态开关与阈值调整）。

## 三、相对参考路径

- `./crate/rejs_capi/src/`
- `./crate/rejs_capi/include/rejs.h`
- `./skill/rust.md`
- `../git/v8/include/v8-script.h`（`ScriptCompiler`：编译入口/`CachedData`/`Source` 与 `v8::Module` API、动态导入与 `import.meta` 宿主回调）
- `../git/v8/src/snapshot/code-serializer.cc`（`CodeSerializer::Serialize`/`SerializedCodeData::FromCachedData`：缓存数据的编码与解码校验）
- `../git/v8/src/codegen/compilation-cache.cc`（编译缓存：源码到脚本的查重与失效）
- `../git/v8/include/v8-exception.h`（`TryCatch`：`HasCaught`/`Exception`/`StackTrace`/`Reset` = 对照 `rejs_take_exception`/`rejs_err_stack`）
- `../git/v8/src/execution/messages.cc`（未捕获异常的行号/列号/脚本名等信息）
- `../git/v8/include/v8-message.h`（`Message` API：行号/源码行/栈）
- `../git/v8/include/v8-json.h`（`JSON::Parse`/`Stringify` 的 C++ 内建 API）
- `../git/v8/src/execution/microtask-queue.cc`（微任务作用域深度计数与运行策略）
- `../git/v8/include/v8-microtask-queue.h`（`MicrotasksScope` 构造/析构 = 对照 `REJS_JOB_PRE`/`POST` 成对钩子）
- `../git/v8/include/v8-promise.h`（`Promise::Resolver`：创建/决议/拒绝）
- `../git/v8/include/v8-callbacks.h`（`WasmStreamingCallback` 与 Promise 拒绝回调）
- `../git/v8/src/d8/d8.cc`（d8 宿主侧模块解析/加载/动态导入实现）
- `../git/v8/include/v8-wasm.h`（`WasmStreaming`：分块接收/完成/中止 = 对照流式加载钩子）
- `../git/v8/src/wasm/c-api.cc`（Wasm 的 C API：引擎/存储/实例的 C 边界）
- `../git/v8/src/api/api.cc`（`Isolate::SetWasmStreamingCallback` 等可选能力回调注册）
- `../git/miniblink132/quickjs/MiniV8Impl.cpp`

## 四、验收标准与执行命令

1. 分别验证 `cargo check -p rejs_capi --no-default-features`、`--no-default-features --features snapshot`、`--all-features` 全绿无告警。
2. 单元测试覆盖：`.rjsb` 往返求值、`REJS_JOB_PRE`/`REJS_JOB_POST` 严格成对、ESM `NativeModule` + `import.meta`、`REJS_FEATURE_*` 条件符号切换（含未启用某特性时返回 `REJS_ERR_UNSUPPORTED_FEATURE`）。
3. 运行 `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
