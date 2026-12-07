# 042 实现 C ABI 对象操作、宿主类内联字段与统一 RejsCallInfo 接口

目标包: `rejs_capi`
目标文件: `crate/rejs_capi/src/{obj.rs,class.rs,func.rs}`
前置依赖: `040`

## 一、背景与动机

Blink WebIDL 生成的数千个 DOM 接口类需要：批量定义原型与静态属性描述表、高效存取对象对齐内部字段指针（等价 V8 `SetAlignedPointerInInternalField`）、可配置的跨宿主构造器/普通函数闭包（带 `this`/`new.target`/`is_constructor` 与自定义 `userdata`），以及零堆分配的小参数栈帧快速互调。

## 二、核心设计与规范要求

1. **对象操作、浅克隆、按需稳定 ID 与属性读写（`obj.rs`）**：
   - 对象管理：`rejs_obj_new`/`new_proto`、`rejs_obj_clone_shallow`（快速克隆）、`rejs_obj_id`（惰性旁表分配稳定 `u64` ID，绝不增加普通 `JsObj` 体积）、`rejs_obj_get_proto`/`set_proto`、`rejs_obj_is_extensible`/`prevent_extensions`、`rejs_val_instanceof`。
   - 属性标志位与读写（含 `REJS_PROP_WRITABLE`/`ENUMERABLE`/`CONFIGURABLE`/`FORCE_WRITABLE` 强写只读自有属性/`SKIP_INTERCEPTOR` 跳过拦截器防递归）：`rejs_obj_get`/`get_atom`/`get_idx`、`set`/`set_atom`/`set_idx`、`has`/`del`、`define_data`、`define_accessor`、`or_prop_flags`、`own_keys`、以及批量 **`rejs_obj_define_prop_list(ctx, obj, prop_li, count)`**。
2. **宿主类模板与内联字段槽（`class.rs`）**：
   - `RejsClassDef { struct_size, name, internal_field_count: u8, is_html_dda: bool, finalizer: Option<RejsClassFinalizeFn> }` -> `rejs_class_register(rt, &def, &out_class_id)`。
   - `rejs_obj_new_class(ctx, class_id, proto)`、`rejs_obj_class_id(val)`、`rejs_obj_get_internal_ptr(val, idx)`、`rejs_obj_set_internal_ptr(val, idx, ptr)` 与 `get/set_internal_val`（对齐 Blink `V8Object` 内部字段模型）。
3. **原生函数、构造器与零分配 `rejs_call`（`func.rs`）**：
   - 统一回调签名：`typedef RejsVal (*RejsNativeFn)(RejsCtx* ctx, const RejsCallInfo* info);`
     - `RejsCallInfo { this_val, new_target, argv, argc, userdata, is_constructor, _reserved }`：一次包含全部 Blink 与 WebIDL 调用所需上下文，避免多套 `CFuncMagic`/`ConstructorMagic` 变体膨胀。
   - 导出 `rejs_fn_new(ctx, fn_ptr, name, length, kind, userdata, finalizer)`、`rejs_fn_del_constructor(fn_val)`（精确控制不可 `new` 调用的函数）、`rejs_fn_name`/`rejs_obj_ctor_name`。
   - 调用接口：`rejs_call`、`rejs_call_ctor`、`rejs_invoke(ctx, obj, atom, argc, argv, &out)` —— `argc <= 16` 使用栈上 `[Value; 16]` 传参零堆分配，且遵循 `RejsHandleScope` 栈式返回保护。

## 三、相对参考路径

- `./crate/rejs_capi/src/`
- `./crate/rejs_capi/include/rejs.h`
- `./skill/rust.md`
- `../git/v8/include/v8-object.h`（`Object` 的 `Get/Set/Has/Delete/DefineProperty` 与内部字段读写 API）
- `../git/v8/include/v8-template.h`（`ObjectTemplate`/`FunctionTemplate`：`SetInternalFieldCount`/`SetHandler`/`MarkAsUndetectable`/`RemovePrototype`）
- `../git/v8/include/v8-function.h`（`Function` API：`NewInstance`/`CallAsConstructor`/`SetName`）
- `../git/v8/include/v8-function-callback.h`（`FunctionCallbackInfo`：`This()`/`Holder()`/`Args`/`Data()`/`IsConstructCall()`/`NewTarget()` = 对照 `RejsCallInfo`）
- `../git/v8/src/objects/embedder-data-slot.h`（内部字段槽的原始值/对齐指针编码与 GC 可见性）
- `../git/v8/src/objects/templates.h`（`FunctionTemplateInfo`/`ObjectTemplateInfo` 内部槽）
- `../git/v8/src/objects/templates.cc`（模板到函数/对象实例的物化）
- `../git/v8/src/objects/api-callbacks.h`（`FunctionTemplateInfo` 回调与数据槽）
- `../git/v8/src/builtins/builtins-api.cc`（API 回调调用帧：普通调用/构造调用/函数调用）
- `../git/v8/src/objects/property-descriptor.cc`（`ToPropertyDescriptor`/`FromPropertyDescriptor`：属性描述符互转）
- `../git/v8/src/objects/js-objects.cc`（`DefineOwnPropertyIgnoreAttributes`/`SetOwnPropertyIgnoreAttributes` 的行为位）
- `../git/v8/src/objects/keys.cc`（`KeyAccumulator`：属性名枚举顺序与过滤器标志）
- `../git/v8/src/objects/js-function.cc`（`JSFunction` 名称读取与原型获取）
- `../git/miniblink132/quickjs/MiniV8Api.h`

## 四、验收标准与执行命令

1. 单元测试验证：`rejs_obj_define_prop_list` 批量挂载、只读属性 `FORCE_WRITABLE` 与 `SKIP_INTERCEPTOR`、`rejs_class_register` 内部字段槽存取与 `is_html_dda` (`document.all`)、`RejsCallInfo` `is_constructor`/`new_target` 区分与 `del_constructor` 拒绝 `new`。
2. 运行 `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
