# 043 实现 C ABI 7 钩子 DOM 拦截器、两阶段弱析构与协同宿主 GC 追踪

目标包: `rejs_capi`
目标文件: `crate/rejs_capi/src/{interceptor.rs,host_gc.rs}`
前置依赖: `041`, `042`

## 一、背景与动机

在 Blink/Chromium 宿主绑定中，`HTMLCollection`/`NodeList` 需要数组索引拦截器，`Window`/`Storage`/`DOMStringMap` 需要具名属性读写删枚举全拦截，`DomNode` <-> JS Wrapper 需要双向防重入联合垃圾回收（`SCAN -> FREE` 两阶段弱释放 + `trace_epoch` 破除 C++ `RefPtr`/Oilpan 与 JS 强引用环）。本单通过 `010` 扩展的 7 钩子 `ExoticInterceptor` 与 `008` 的 `HostTracer` 原生协议在 `include/rejs.h` 完整交付上述能力。

## 二、核心设计与规范要求

1. **完整 7 钩子 DOM 拦截器（`interceptor.rs`）**：
   - 定义 `#[repr(C)] pub struct RejsInterceptor`（带 `struct_size`）：
     - `indexed_get(ctx, obj, idx, userdata, &mut out) -> RejsInterceptResult`
     - `indexed_set(ctx, obj, idx, val, userdata) -> RejsInterceptResult`
     - `name_get(ctx, obj, atom, receiver, userdata, &mut out) -> RejsInterceptResult`
     - `name_set(ctx, obj, atom, val, receiver, userdata) -> RejsInterceptResult`
     - `name_query(ctx, obj, atom, userdata, &mut out_attr) -> RejsInterceptResult`（实现 `in` / `hasOwnProperty` / `getOwnPropertyDescriptor`）
     - `name_delete(ctx, obj, atom, userdata) -> RejsInterceptResult`
     - `name_own_keys(ctx, obj, userdata, &mut out_vec) -> RejsInterceptResult`（实现 `Object.keys` / `for..in`）
   - 拦截器返回值三态枚举 `RejsInterceptResult { NOT_HANDLED = 0, HANDLED = 1, EXCEPTION = -1 }`；挂载至对象经 `rejs_obj_set_interceptor(ctx, obj, &def, userdata)`，确保无拦截器普通对象 0 开销且禁止被写入 VM PIC。
2. **宿主 `userdata`、两阶段弱清理与协同 GC 图追踪（`host_gc.rs`）**：
   - 支持 **`JsObj` 与 `JsStr` 双载体**挂载宿主指针：`rejs_val_set_userdata`、`rejs_val_set_userdata_cloned`、`rejs_val_get_userdata`。
   - **两阶段弱析构**：注册 `RejsWeakCb(step: RejsWeakStep, val, userdata)`——死亡批先统一触发 **`REJS_WEAK_SCAN`**（宿主解绑 C++ 包装表指针并禁用内部重入 JS），再统一触发 **`REJS_WEAK_FREE`**（真正释放 C++ `RefPtr`/内存）。
   - **协同宿主 GC 图追踪（打破双向环）**：`rejs_rt_set_gc_hooks(rt, prologue_cb, epilogue_cb, trace_host_cb, opaque)`，在 `rejs_gc` 标记与 Remark 期间触发宿主 `trace_host_cb`；提供 **`rejs_gc_mark_val`**、**`rejs_gc_mark_persist`**、**`rejs_gc_epoch`** 与 **`rejs_val_trace_epoch_get`/`set`** 防止 C++/JS 环死递归。

## 三、相对参考路径

- `./crate/rejs_capi/src/`
- `./crate/rejs_capi/include/rejs.h`
- `./skill/rust.md`
- `../git/v8/include/v8-template.h`（`NamedPropertyHandlerConfiguration`/`IndexedPropertyHandlerConfiguration`：7 钩子拦截器声明）
- `../git/v8/src/objects/api-callbacks.h`（`InterceptorInfo`：各钩子指针与掩码）
- `../git/v8/src/objects/js-interceptor-map.h`（携带拦截器与回调数据的 Map 包装）
- `../git/v8/src/objects/lookup.cc`（`LookupIterator` 的 `INTERCEPTOR` 状态：MOP 路径中的拦截器分派）
- `../git/v8/src/objects/js-objects.cc`（经拦截器的属性读写与 receiver 处理）
- `../git/v8/src/objects/keys.cc`（拦截器键收集：`ownKeys` 钩子与描述符联动）
- `../git/v8/src/builtins/builtins-api.cc`（API 回调调用帧）
- `../git/v8/src/builtins/builtins-handler-gen.cc`（经 IC 命中 API getter 的路径）
- `../git/v8/src/handles/global-handles.cc`（`InvokeFirstPassWeakCallbacks`/`InvokeSecondPassPhantomCallbacks`：两阶段弱清理批次）
- `../git/v8/include/v8-weak-callback-info.h`（`WeakCallbackInfo` 与弱回调类型）
- `../git/v8/include/v8-embedder-heap.h`（`EmbedderHeapTracer`：宿主堆追踪协议）
- `../git/v8/src/heap/cppgc-js/unified-heap-marking-visitor.cc`（跨 JS/C++ 堆的联合标记）
- `../git/v8/src/heap/cppgc-js/cross-heap-remembered-set.h`（跨堆记忆集）
- `../git/v8/src/heap/gc-callbacks.h`（GC 前后回调类型）
- `../git/v8/src/heap/gc-tracer.cc`（GC 各阶段的回调触发点）
- `../git/v8/src/api/api.cc`（GC 前后回调注册与对象弱化 `SetWeak`）
- `../git/v8/test/unittests/api/api-interceptors-unittest.cc`（拦截器各钩子的行为测试样例）
- `../git/v8/test/unittests/heap/weak-references-unittest.cc`（弱引用与两阶段回调的行为测试样例）
- `../git/miniblink132/quickjs/MiniV8Impl.cpp`

## 四、验收标准与执行命令

1. 单元测试验证：7 钩子 `RejsInterceptor` 完整实现模拟 `Storage`（含 `delete storage.k` 与 `Object.keys(storage)`）与 `NodeList`（含 `list[0]`/`list[0] = ...`）；C++ 风格交叉持有 `userdata` 与 `trace_epoch` 的节点环通过 `REJS_WEAK_SCAN -> REJS_WEAK_FREE` 完整归零析构且无 UAF。
2. 运行 `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
