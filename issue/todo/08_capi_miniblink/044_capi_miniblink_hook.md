# 044 实现 miniblink132（weolar）全套专属扩展钩子与拦截器

目标包: `rejs_capi`
目标文件: `crate/rejs_capi/src/qjs/miniblink.rs`
前置依赖: `043`

## 一、背景与动机

我们在 `../git/miniblink132/quickjs/{MiniV8Api.cpp,MiniV8Impl.cpp,quickjs.c}` 中审计出 `weolar` 为模拟 V8 `Isolate`/`HandleScope`/`ObjectTemplate`/`IndexedPropertyHandler`/`NamedPropertyHandler` 与 Blink Oilpan/RefPtr 联合 GC 而添加的一组核心扩展函数。任何标准 QuickJS 二进制都缺这批接口；本单将其全部精准对接至 `rejs_gc`、`rejs_object` 与 `CapiHandleTable`。

## 二、核心设计与规范要求

1. **对象/字符串 `userdata` 与两阶段弱回收（直连 `008` 与 `040`）**：
   - 实现 `JS_SetUserdata(ctx, obj, weak_func, opaque)`（同时支持 `JS_TAG_OBJECT` 与 `JS_TAG_STRING`）、`JS_SetUserdataFromClone`、`JS_GetUserdata`、`JS_GetUserdataByGCObjectHeader`。
   - 精确触发 `JS_USER_DATA_WEAK_SCAN` -> `JS_USER_DATA_WEAK_FREE` 两阶段协议，确保 `MiniV8Impl.cpp` 中的 `V8Object`/`V8Data`/`V8Function` 析构安全不重入。
2. **联合 GC 遍历与防环计数**：
   - 实现 `JS_MarkUserdataObj`、`JS_MarkUserdataObjByGP`（在 `rejs_gc` 外部 trace 期间转发调用宿主 `JS_MarkFunc`）、`JS_MarkTraceCountValue`、`JS_GetTraceCountValue`（映射 `V8Head` 的防重入计数 `m_count`）。
3. **Blink DOM 索引与命名属性拦截器（直连 `010`）**：
   - 实现 `JS_SetIndexedOrNamePropertyFunction(ctx, obj, type, func, userdata)`，覆盖全部 4 种回调类型：
     - `JS_CFUNC_indexer`（如 `HTMLCollection[0]` / `NodeList[i]`）
     - `JS_CFUNC_name_property_get`（如 `Storage.foo` / `window.frames`）
     - `JS_CFUNC_name_property_set`
     - `JS_CFUNC_name_property_query`（`in` 与 `hasOwnProperty` 查询拦截）
   - 确保拦截器在 `rejs_vm` 的属性读写与 `Array`/`Object` 操作中正确触发，且普通无拦截器对象 `has_interceptor == false` 零开销。
4. **属性强制操作、克隆与测试辅助钩子**：
   - `JS_CloneValue`（浅克隆对象数据属性与原型，保持可挂载独立 `userdata`）。
   - `JS_GetPropertyImpl`（支持控制 `throw_ref_error` 与 `call_hook` 是否触发拦截器）。
   - `JS_SetPropertyInternal2` 与 `JS_SetPropertyFocus`（`force_ignore_writable` 覆写只读属性 / `ignore_hook` 跳过拦截器）。
   - `JS_OrOpPropertyFlags`（按位或直接更新自有属性标志）、`JS_DelConstructor`、`JS_SetTestVal`/`JS_SetTestValFromClone`/`JS_GetTestVal`/`JS_MaskTestValue`。

## 三、相对参考路径

- `./crate/rejs_capi/src/`
- `./skill/rust.md`
- `../git/miniblink132/quickjs/quickjs.h`
- `../git/miniblink132/quickjs/quickjs.c`
- `../git/miniblink132/quickjs/MiniV8Api.cpp`
- `../git/miniblink132/quickjs/MiniV8Impl.cpp`

## 四、验收标准与执行命令

1. 单元测试覆盖：C++ 双向环模拟（`V8Object` 持有 `JSValue` 且 `JSObject` 挂载 `userdata`）触发 `JS_RunGC` 后经过 `SCAN` + `FREE` 完整释放且 `GetRefCount` 归零；4 种 `JS_SetIndexedOrNamePropertyFunction` 拦截器正确拦截 `obj[3]` / `obj.customProp` / `'customProp' in obj`；`JS_SetPropertyFocus` 突破 `writable: false` 生效；`JS_CloneValue` 独立副本互不干扰。
2. 运行 `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
