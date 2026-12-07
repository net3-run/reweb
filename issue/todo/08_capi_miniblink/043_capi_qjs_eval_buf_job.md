# 043 实现 Eval/Bytecode/JSON/TypedArray/Promise/JobQueue 兼容层

目标包: `rejs_capi`
目标文件: `crate/rejs_capi/src/qjs/{eval.rs,buf.rs,job.rs,module.rs}`
前置依赖: `042`

## 一、背景与动机

补齐 `miniblink132` 与 QuickJS 宿主在脚本执行、字节码序列化、零拷贝二进制视图、异步任务泵与异常处理方面所需的全套标准 C API，使 `QjsFastMake.cpp` 及浏览器脚本调度无需修改业务调用方式即可平滑运行在 `rejs` 之上。

## 二、核心设计与规范要求

1. **脚本执行、字节码与异常（`eval.rs`）**：
   - `JS_Eval`、`JS_EvalThis`、`JS_EvalFunction`、`JS_EvalFunctionWithArgs`（`miniblink132` 扩展：带 `this` 与实参执行编译后的字节码函数）、`JS_DetectModule`。
   - `JS_WriteObject` / `JS_ReadObject`（封装 `.rjsb` 零拷贝格式，兼容 `JS_WRITE_OBJ_BYTECODE` / `JS_READ_OBJ_BYTECODE` 标志）。
   - `JS_ParseJSON` / `JS_ParseJSON2` / `JS_JSONStringify`（直连 SIMD JSON）。
   - `JS_Throw` / `JS_GetException` / `JS_ThrowTypeError`（及 `RangeError`/`ReferenceError`/`SyntaxError`/`InternalError`）/ `JS_PrintStack`。
2. **ArrayBuffer 与 TypedArray（`buf.rs`）**：
   - `JS_NewArrayBuffer`（自定义 `free_func` 与 `is_shared`）、`JS_NewArrayBufferCopy`、`JS_DetachArrayBuffer`、`JS_GetArrayBuffer`、`JS_SetSharedArrayBufferFunctions`。
   - `JS_NewTypedArray`（对接枚举 `_JS_TYPED_ARRAY`：`JS_UINT8C_TYPED_ARRAY`..`JS_FLOAT64_TYPED_ARRAY`）、`JS_GetTypedArrayBuffer`、`JS_IsWhatTypedArray`（`miniblink132` 扩展：一步返回枚举类型，避免连环 `instanceof`）。
3. **Promise、微任务队列与中断（`job.rs`）**：
   - `JS_NewPromiseCapability`、`JS_IsPromisePending`、`JS_SetHostPromiseRejectionTracker`、`JS_EnqueueJob`、`JS_IsJobPending`。
   - `JS_ExecutePendingJob(rt, pctx, cb, cb_data)`（精准支持 `miniblink132` 扩展的 `JSRunJobPendingCb(ctx, is_pre_call, cb_data)` 前后钩子）。
   - `JS_SetInterruptHandler`、`JS_SetCanBlock`。
4. **C 模块与 ESM Loader（`module.rs`）**：
   - `JS_SetModuleLoaderFunc`、`JS_NewCModule`、`JS_AddModuleExport`、`JS_AddModuleExportList`、`JS_SetModuleExport`、`JS_SetModuleExportList`、`JS_GetImportMeta`、`JS_GetModuleName`。

## 三、相对参考路径

- `./crate/rejs_capi/src/`
- `./skill/rust.md`
- `../git/miniblink132/quickjs/quickjs.h`
- `../git/miniblink132/quickjs/quickjs.c`
- `../git/miniblink132/fastmake/QjsFastMake.cpp`

## 四、验收标准与执行命令

1. 单元测试验证：`JS_Eval` `COMPILE_ONLY` -> `JS_WriteObject` -> `JS_ReadObject` -> `JS_EvalFunctionWithArgs` 全链路；`JS_NewArrayBuffer` 外部缓冲在 `JS_DetachArrayBuffer` 与 GC 后精准触发一次 `free_func`；`JS_ExecutePendingJob` 的 `is_pre_call` 成对平衡回调。
2. 运行 `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
