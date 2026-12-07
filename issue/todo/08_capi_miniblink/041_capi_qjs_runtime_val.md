# 041 实现 QuickJS Runtime/Context/Value/String 兼容层与 rejs_qjs_compat.h

目标包: `rejs_capi`
目标文件: `crate/rejs_capi/src/qjs/{mod.rs,runtime.rs,val.rs,str.rs}`, `crate/rejs_capi/include/rejs_qjs_compat.h`
前置依赖: `040`

## 一、背景与动机

`miniblink132` 与现有 QuickJS 生态通过头文件类型别名、标签宏及大量 `JS_New*`/`JS_Is*`/`JS_To*` C 函数直接操纵引擎。本单在 `rejs_qjs_compat.h` 中精确复刻 ABI 兼容的类型与宏（64-bit `JSValue` 结构、`JS_TAG_*`、`JS_PROP_*`、`JS_CFUNC_*`），并在 `qjs/{runtime,val,str}.rs` 实现 Runtime、Context、基础值构造/判定/转换以及 `miniblink132` 扩展字符串接口。

## 二、核心设计与规范要求

1. **头文件宏与内联 ABI（`include/rejs_qjs_compat.h`）**：
   - 定义与 `../git/miniblink132/quickjs/quickjs.h` 源码级兼容的 `JSRuntime`、`JSContext`、`JSObject`、`JSGCObjectHeader`、`JSValue`、`JSValueConst`、`JSClassID`、`JSAtom`、`JS_BOOL`、`JS_NULL`、`JS_UNDEFINED`、`JS_FALSE`、`JS_TRUE`、`JS_EXCEPTION`、`JS_VALUE_GET_TAG`、`JS_VALUE_GET_INT`、`JS_VALUE_GET_FLOAT64`、`JS_VALUE_IS_EQ`、`JS_TAG_IS_FLOAT64`。
   - 定义全部 `JS_PROP_*`、`JS_GPN_*`、`JS_EVAL_*`、`JS_DEF_*`、`JS_CFUNC_*` 与 `JS_CFUNC_DEF`/`JS_CGETSET_DEF`/`JS_PROP_*_DEF` 宏（含 C++ 安全的聚合初始化写法）。
2. **Runtime 与 Context 管理（`runtime.rs`）**：
   - `JS_NewRuntime`、`JS_NewRuntime2(const JSMallocFunctions* mf, void* opaque)`（支持 `js_malloc_array_buffer` / `js_free_array_buffer` 回调钩子）、`JS_FreeRuntime`、`JS_SetMemoryLimit`、`JS_SetGCThreshold`、`JS_SetMaxStackSize`、`JS_UpdateStackTop`、`JS_RunGC`、`JS_IsLiveObject`。
   - `JS_NewContext`（按启用特性默认装配 `rejs_builtin` + `rejs_wasm`/`rejs_temporal`/`rejs_intl`）、`JS_NewContextRaw`、`JS_AddIntrinsic*`、`JS_FreeContext`、`JS_DupContext`、`JS_GetRuntime`、`JS_GetContextOpaque`/`JS_SetContextOpaque`、`JS_GetGlobalObject`、`JS_DetachGlobalObject`、`JS_SetIsEmptyContext`、`JS_SetTestCtx`/`JS_MarkCtxIsEmptyCtx`。
3. **值构造、类型判定与引用计数（`val.rs`）**：
   - `JS_NewBool`/`NewInt32`/`NewInt64`/`NewUint32`/`NewFloat64`/`NewBigInt64`/`NewBigUint64`。
   - `JS_IsNumber`/`IsInteger`/`IsBool`/`IsNull`/`IsUndefined`/`IsException`/`IsError`/`IsString`/`IsSymbol`/`IsObject`/`IsArray`/`IsFunction`/`IsProxy`/`IsMap`/`IsSet`/`IsWeakMap`/`IsWeakSet`/`IsMapIterator`/`IsSetIterator`/`IsRegExp`/`IsPromise`/`IsArrayBuffer`/`IsArrayBufferView`/`IsSharedArrayBuffer`/`IsTypedArray`/`IsAsyncFunction`/`IsBytecodeFunction`/`IsPromisePending`/`IsValueEq`。
   - `JS_ToBool`/`ToInt32`/`ToUint32`/`ToInt64`/`ToFloat64`/`ToString`、`JS_DupValue`/`JS_FreeValue`/`JS_FreeValueRT`/`JS_GetRefCount`/`JS_GetObjId`。
4. **字符串与 `miniblink132` 零拷贝扩展（`str.rs`）**：
   - `JS_NewString`、`JS_NewStringLen`、`JS_ToCString`/`JS_ToCStringLen`/`JS_ToCStringLen2`/`JS_FreeCString`。
   - 完整实现 `miniblink132` 专属 API：`JS_ExternalString(ctx, utf8data, utf16data, len)`（零拷贝挂入 `JsStr::External`）、`JS_GetStringData(val)`、`JS_GetStringSize(val)`、`JS_ContainsOnlyOneByte(val)`。

## 三、相对参考路径

- `./crate/rejs_capi/src/`
- `./skill/rust.md`
- `../git/miniblink132/quickjs/quickjs.h`
- `../git/miniblink132/quickjs/quickjs.c`
- `../git/miniblink132/quickjs/MiniV8Api.cpp`

## 四、验收标准与执行命令

1. Rust + C 单元测试校验：`JS_ExternalString` 对 Latin1/UTF-16 零拷贝读取、`JS_GetStringSize`/`ContainsOnlyOneByte` 准确匹配、`JS_DetachGlobalObject` 后上下文安全析构、所有 `JS_Is*` 谓词覆盖。
2. 运行 `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
