# 009 实现 16B 头五布局 JsStr 与 SIMD 字符串操作

目标包: `rejs_object`
目标文件: `crate/rejs_object/src/{lib.rs,str.rs,rope.rs}`
前置依赖: `003`, `004`, `005`, `007`, `008`, `065`

## 一、背景与动机

真实 JS 与 DOM 脚本中 90% 以上字符串为纯 Latin1/ASCII，且高频存在 `+` 拼接、`.slice()` 切片及宿主传入的零拷贝外部字符串。我们在 `rejs_object` 实现五种物理布局统一的 16B 紧致头部 `JsStr`，从设计源头彻底修补 `Rope::flatten` 原地写回与跨 Latin1/UTF-16 切片哈希一致性的两处隐蔽致命缺陷。

## 二、核心设计与规范要求

1. 压缩 `#[repr(C)] pub struct JsStr` 头部至 **16 字节**：
   - `header: GcHeader`（**高 16 位直接内联存储 `flag: StrFlag`**：`kind: StrKind` + `is_hashed` + `is_ascii` + `has_external_userdata`，无复数字段名）
   - `len: u32`（UTF-16 码元长度，对齐 `String.length`）
   - `hash: u32`（`0` 表未计算；若非零哈希巧合计算得 `0` 则归一置 `1`）
   - 五种物理布局（实现 `#[derive(GcTrace)]`）：
     - **`InlineLatin1`**：尾部 `[u8; len]`；**`InlineUtf16`**：尾部 `[u16; len]`（8 字节头对齐确保 `u16` 自然对齐）。
     - **`Rope { left: GcPtr<JsStr>, right: GcPtr<JsStr>, depth: u16, is_utf16: bool }`**：精确 4 步 `flatten` 协议——(1) 用 `Root<JsStr>` 锚定自身；(2) 按记录的 `is_utf16` 一次性分配目标 `InlineLatin1`/`InlineUtf16` `flat`（允许安全触发 GC）；(3) 显式迭代栈拷贝填充（防深嵌套爆栈）；(4) **原地转为 `Slice { base: flat, offset: 0 }` 并调用 `write_barrier(rope, flat)`**（GC 扫描遇到 `offset == 0 && len == base.len` 的转发节点时自动短路直接重定向至 `flat`！）。
     - **`Slice { base: GcPtr<JsStr>, offset: u32 }`**：强制 **`Slice` 嵌套深度恒 `<= 1`**（切片之切片合并 `offset` 直指底层平串/外串）；短切片直接拷贝防整块母串泄漏。
     - **`External { ptr: *const u8, is_utf16: bool, free_cb: Option<ExternalStrFreeFn>, opaque: *mut c_void }`**：零拷贝封装 `.rjsb` 常量与 `rejs_capi` 外部字符串；`is_utf16 == true` 时强制校验 `ptr` 2 字节对齐；注册 `has_finalizer`（含 `Heap::drop` 释放），有活跃 `Slice` 指向时不提前释放母串。
2. **跨编码缓存哈希一致性不变量（防 `"abc" === "🎉abc".slice(2)` 错判！）**：
   - `InlineLatin1` 对 `[u8]` 哈希；任意 UTF-16 串（含 `InlineUtf16`/`Slice`/`External`）计算哈希时**单遍同时检测是否全部码元 `<= 0xFF`**：若是则仅对每个码元低字节做相同哈希（保证与 `InlineLatin1` 逐位一致！），若含 `> 0xFF` 码元则对 `[u16]` 哈希（绝不可能等于任何 Latin1 串）。
3. 基于 `rejs_core::simd` 与 `memchr` 实现高频操作：
   - `eq`（先比 `len` -> 已算 `hash` -> 同构/跨编码 SIMD 比对）、`cmp`、`concat`、`index_of`/`last_index_of`、`to_utf8`（非复数命名，纯 ASCII 零拷贝借用）与 `is_one_byte_storage()` / `raw_str_view()`（供 `rejs_capi` 的 `rejs_str_view` 直用）。

## 三、相对参考路径

- `./crate/rejs_object/src/`
- `./skill/rust.md`
- `../git/v8/src/objects/string.h`（`String` 物理布局体系：Seq/Cons/Sliced/Thin/External 与长度/哈希字段）
- `../git/v8/src/objects/string.cc`（`String::Flatten`/`SlowFlatten`/`MakeThin`/`VisitFlat`：展平与瘦串转发）
- `../git/v8/src/objects/string-inl.h`（`StringShape` 判别与各类布局的内联访问）
- `../git/v8/src/strings/string-hasher.cc`（`StringHasher`：单/双字节同内容同哈希的计算方式）
- `../git/v8/src/objects/string-comparator.cc`（跨编码比较：`String::Equals`/`Compare`）
- `../git/v8/src/strings/string-builder.cc`（`StringBuilder`：拼接累积与超限展平策略）
- `../git/v8/src/strings/owning-external-string-resource.h`（外部字符串资源的所有权与释放时机）
- `../git/v8/src/api/api.cc`（`String::NewExternalOneByte`/`NewExternalTwoByte` 与 `String::WriteUtf8`）
- `../git/brimstone/src/js/runtime/string_value.rs`
- `../git/hermes/lib/VM/StringPrimitive.cpp`
- `../git/quickjs/quickjs.c`

## 四、验收标准与执行命令

1. 单元测试验证：10 万次循环 `+` 拼接并立即于老生代 `Rope` 触发 `flatten` 后执行 Minor GC（验证根锚定、写屏障与 GC 短路）、`"abc" == "🎉abc".slice(2)` 跨编码哈希与 `eq` 一致性、`Slice` 深度恒 `<= 1`、`External` 字符串（含 `free_cb`）在新生代/老生代/`Heap::drop` 均正确释放。
2. 运行 `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
