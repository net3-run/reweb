# 041 实现 C ABI 值类型、零拷贝外部字符串、ArrayBuffer 与 TypedArray 接口

目标包: `rejs_capi`
目标文件: `crate/rejs_capi/src/{val.rs,atom.rs,str.rs,buf.rs}`
前置依赖: `040`

## 一、背景与动机

Blink 与 Tauri 等宿主在 DOM 属性交换、文本节点构造与 WebGL/Canvas 二进制传输时，要求 C 侧拥有零转换分支的值类型探测、跳过 `UTF-8 <-> UTF-16` 往返转码的外部字符串零拷贝视图、以及 `ArrayBuffer` / 12 种 `TypedArray`（含 `Float16Array`）直接内存访问接口。

## 二、核心设计与规范要求

1. **值构建、单枚举快判与规范转换（`val.rs`）**：
   - 常数构造与原始转换：`rejs_undefined()`、`rejs_null()`、`rejs_bool(b)`、`rejs_i32(n)`、`rejs_f64(d)`、`rejs_bigint_i64(n)`、`rejs_bigint_u64(n)`。
   - **单枚举快判 `rejs_val_kind(val) -> RejsValKind`**（`Undefined`/`Null`/`Bool`/`I32`/`F64`/`Str`/`Symbol`/`BigInt`/`Obj`/`Array`/`Func`/`ArrayBuf`/`TypedArray`/`DataView`/`Map`/`Set`/`Promise`/`Error`/`RegExp`/`Proxy`），配合精确谓词 `rejs_is_array`、`rejs_is_error`、`rejs_is_proxy`、`rejs_is_promise_pending`、`rejs_is_async_fn`、`rejs_is_bytecode_fn` 与 `rejs_same_value` / `rejs_strict_eq`。
   - 转换函数（失败返回异常态与 `RejsStatus`）：`rejs_val_to_bool`/`to_i32`/`to_u32`/`to_i64`/`to_f64`/`to_str`。
2. **`RejsAtom` 与 Well-Known Symbols（`atom.rs`）**：
   - `rejs_atom_from_utf8`/`from_latin1`/`from_u32_idx`、`rejs_atom_to_utf8`、`rejs_symbol_for` 与全部 Well-Known Symbol（`iterator`/`asyncIterator`/`toStringTag`/`dispose`/`asyncDispose` 等）。
3. **零拷贝外部字符串与视图（`str.rs`）**：
   - `rejs_str_new_utf8`、`rejs_str_new_utf16`、`rejs_str_new_external_latin1(ctx, ptr, len, free_cb, opaque, &out)` 与 **`rejs_str_new_external_utf16`**。
   - **零拷贝只读视图**：`rejs_str_view(ctx, scope, val, &out_view: RejsStrView { ptr, char_len, is_latin1 })`（遇 `Rope` 先安全展平，返回指向 Latin1 `[u8]` 或 UTF-16 `[u16]` 切片指针，当前 `HandleScope` 期间保证有效）与 `rejs_str_copy_utf8`。
4. **`ArrayBuffer`、12 种 `TypedArray` 与基础容器（`buf.rs`）**：
   - `ArrayBuffer`：`rejs_ab_new`、`rejs_ab_new_resizable`、`rejs_ab_new_external(ctx, ptr, len, free_cb, opaque, &out)`、`rejs_ab_detach`、`rejs_ab_data(ctx, val, &out_ptr, &out_len)`、`rejs_ab_is_detached`、`rejs_ab_is_shared`。
   - **12 种 `TypedArray`（含 `Float16Array`）**：`rejs_ta_new(ctx, kind, buf, byte_offset, len)`、`rejs_ta_kind(val) -> RejsTypedArrayKind`、`rejs_ta_view(ctx, val, &out_view: RejsTaView { ptr, byte_offset, elem_len, byte_len, kind, is_detached })`（实测精准应对 `Resizable` 缩容越界），以及 `rejs_arr_new`/`rejs_map_new`/`rejs_set_new`。

## 三、相对参考路径

- `./crate/rejs_capi/src/`
- `./crate/rejs_capi/include/rejs.h`
- `./skill/rust.md`
- `../git/v8/include/v8-value.h`（`Value` 的 `Is*` 谓词族与数值转换：对照 `rejs_val_kind` 与 `rejs_val_to_*`）
- `../git/v8/src/api/api.cc`（`Value::ToInt32`/`NumberValue`/`SameValue`/`StrictEquals` 及字符串构造的实现）
- `../git/v8/include/v8-primitive.h`（`String`/`Number`/`BigInt` 基元 API 声明）
- `../git/v8/include/v8-external.h`（外部字符串资源基类：带析构回调的外部串）
- `../git/v8/src/objects/string.cc`（`String::WriteUtf8`/`Utf8Value`：零拷贝视图与转码的边界）
- `../git/v8/src/objects/symbol-table.cc`（`Symbol.for`/`keyFor` 的注册表实现）
- `../git/v8/include/v8-array-buffer.h`（`ArrayBuffer` API：`Detach`/`Data`/`ByteLength`/自定义分配器）
- `../git/v8/include/v8-typed-array.h`（`TypedArray`/`DataView` API：缓冲区/偏移/长度/分离判定/内容拷贝）
- `../git/v8/src/objects/js-array-buffer.cc`（分离缓冲后各视图的失效判定与数据指针）
- `../git/v8/include/v8-container.h`（`v8::Array`/`v8::Map`/`v8::Set` 的创建与读写接口）
- `../git/v8/src/objects/bigint.cc`（`BigInt::FromInt64`/`FromUint64`/`ToWordsArray`）
- `../git/v8/include/v8-maybe.h`（`Maybe`/`MaybeLocal`/`Nothing`：错误通道 = 对照 `RejsStatus` + 出参）
- `../git/miniblink132/quickjs/MiniV8Api.h`

## 四、验收标准与执行命令

1. 单元测试验证：`rejs_str_new_external_latin1` 与 `utf16` `free_cb` 精准回调与 `rejs_str_view` 零拷贝读取、`rejs_ab_new_external` 与 `rejs_ab_detach` 使关联 `TypedArray` 立即失效、`Float16Array` 等全部 12 种视图校验。
2. 运行 `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
