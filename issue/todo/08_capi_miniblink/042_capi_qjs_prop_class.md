# 042 实现 QuickJS Atom、Property、Prototype、Class 与 CFunction 兼容层

目标包: `rejs_capi`
目标文件: `crate/rejs_capi/src/qjs/{atom.rs,prop.rs,class.rs,func.rs}`
前置依赖: `041`

## 一、背景与动机

Blink DOM 绑定（`MiniV8Api.cpp` 与 `MiniV8Impl.cpp`）大量通过 `JSAtom`、自定义 `JSClassID`、`JS_SetPropertyFunctionList` 批量安装原型方法与访问器、以及带 `userdata` 和 `is_constructor` 标志的 `JSCFunction` 将上千个 WebIDL 接口暴露给 JS。本单完整实现这组 C 绑定接口并消除每次调用的额外句柄表查询。

## 二、核心设计与规范要求

1. **Atom 与 Well-Known Symbol（`atom.rs`）**：
   - `JS_NewAtom`/`JS_NewAtomLen`/`JS_NewAtomUInt32`/`JS_DupAtom`/`JS_FreeAtom`/`JS_FreeAtomRT`/`JS_AtomToValue`/`JS_AtomToString`/`JS_AtomToCString`/`JS_FreeAtomCString`/`JS_ValueToAtom`。
   - `miniblink132` 扩展：`JS_NewAtomOrSymbol`、`JS_NewAtomWithSymbol`、`JS_NewSymbolByStr`、`JS_SymbolGetIterator`/`JS_SymbolToStringTag`/`JS_SymbolUnscopables` 及对应 `*Atom` 辅助符号与 `JS_ATOM_toString` 常量。
2. **属性、原型与枚举（`prop.rs`）**：
   - `JS_NewObject`/`NewObjectProto`/`NewObjectClass`/`NewObjectProtoClass`/`NewArray`/`NewMap`。
   - `JS_GetProperty`/`GetPropertyStr`/`GetPropertyUint32`/`GetPropertyInternal`/`SetProperty`/`SetPropertyStr`/`SetPropertyUint32`/`SetPropertyInt64`/`SetPropertyInternal`/`HasProperty`/`DeleteProperty`/`DeletePropertyStr`/`DefineProperty`/`DefinePropertyValue`/`DefinePropertyValueStr`/`DefinePropertyValueUint32`/`DefinePropertyGetSet`/`GetOwnProperty`/`GetOwnPropertyNames`/`FreePropEnum`/`GetPrototype`/`SetPrototype`/`GetPrototypeFree`/`IsExtensible`/`PreventExtensions`/`IsInstanceOf`。
   - 批量注册与函数表：`JS_SetPropertyFunctionList`（覆盖 `JS_DEF_CFUNC`/`CGETSET`/`PROP_*`/`OBJECT`/`ALIAS`）。
3. **Class 与 Opaque 指针（`class.rs`）**：
   - `JS_NewClassID`、`JS_NewClass`、`JS_IsRegisteredClass`、`JS_SetClassProto`/`JS_GetClassProto`、`JS_SetOpaque`/`JS_GetOpaque`/`JS_GetOpaque2`、`JS_SetConstructor`/`JS_SetConstructorBit`、`JS_SetIsHTMLDDA`、`JS_GetConstructorName`。
4. **C 函数与调用桥接（`func.rs`）**：
   - `JS_NewCFunction`、`JS_NewCFunction2`（完整兼容 `miniblink132` 扩展参数 `void* userdata` 与扩展签名 `(ctx, this_val, argc, argv, userdata, is_constructor)`）。
   - `JS_Call`、`JS_Invoke`、`JS_CallConstructor`、`JS_CallConstructor2`：在栈上固定小数组 `[JSValue; 16]` 直接传递参数（零堆分配），对超过 16 参数回退小缓冲区，并由 `RootScope` 保护调用期临时堆引用。

## 三、相对参考路径

- `./crate/rejs_capi/src/`
- `./skill/rust.md`
- `../git/miniblink132/quickjs/quickjs.h`
- `../git/miniblink132/quickjs/MiniV8Api.cpp`
- `../git/miniblink132/quickjs/MiniV8Impl.cpp`

## 四、验收标准与执行命令

1. 单元测试验证：`JS_SetPropertyFunctionList` 批量注册类原型 getter/setter/方法、`JS_NewCFunction2` 携带 `userdata` 且区分 `new Foo()` 与 `Foo()` 的 `is_constructor` 参数、`JS_GetOwnPropertyNames` 与 `JS_FreePropEnum` 无泄漏。
2. 运行 `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
