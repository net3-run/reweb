# 009 实现五布局 JsStr 与 SIMD 字符串操作

目标包: `rejs_object`
目标文件: `crate/rejs_object/src/{lib.rs,str.rs,rope.rs}`
前置依赖: `003`, `004`, `005`, `006`

## 一、背景与动机

真实 JS 与 DOM 脚本中 90% 以上字符串为纯 Latin1/ASCII，且大量存在 `+` 拼接、`.slice()` 切片以及由 Blink DOM 传入的静态或长效外部缓冲区（`JS_ExternalString`）。参考 QuickJS `JSString` / `JSStringRope` 与 Hermes `StringPrimitive`，在 `rejs_object` 中设计 5 种物理布局统一的 GC 托管 `JsStr`，实现零拷贝拼接、零拷贝切片与字节码常量/DOM 字符串直透。

## 二、核心设计与规范要求

1. 定义 `#[repr(C)] pub struct JsStr`（首字段为 `GcHeader`），含 `len: u32`（UTF-16 码元长度，与 ECMA-262 `String.length` 一致）、`flags: StrFlag`（`kind: StrKind` + `is_hashed` + `is_ascii` + `has_external_userdata`）与缓存哈希 `hash: u64`：
   - **Layout 1 `InlineLatin1`**：尾部紧跟 `[u8; len]`，ASCII/Latin1 内存节省 50%。
   - **Layout 2 `InlineUtf16`**：尾部紧跟 `[u16; len]`，O(1) 码元下标访问。
   - **Layout 3 `Rope { left: GcPtr<JsStr>, right: GcPtr<JsStr>, depth: u16 }`**：`+` 拼接 O(1) 构造，仅当下标访问、正则匹配或超过深度阈值时触发**非递归显式栈扁平化（`flatten`）**，写回为紧凑 `InlineLatin1` 或 `InlineUtf16`，杜绝深嵌套爆栈（参考 Hermes 迭代展平算法）。
   - **Layout 4 `Slice { base: GcPtr<JsStr>, offset: u32 }`**：长字符串 `.slice()` / `.substring()` O(1) 共享底层只读缓冲区（小切片直接拷贝，避免整块大字符串被长期钉死导致内存泄漏）。
   - **Layout 5 `External { ptr: *const u8, is_utf16: bool, free_cb: Option<ExternalStrFreeFn>, opaque: *mut c_void }`**：零拷贝封装 `.rjsb` 常量表与 Blink `JS_ExternalString`（Latin1/UTF-16）。
2. 利用 `rejs_core::simd` 与 `memchr` 实现高频操作快路径：
   - `eq`：先比 `len`，再比缓存 `hash`（若均已计算），再按 Latin1/UTF-16 同构 SIMD 向量比对。
   - `cmp`（字典序 `<`）、`concat`（小串直接内联合并，大串生成 `Rope`）、`index_of` / `last_index_of`（单字符用 `memchr`，多字符用 Two-Way / SIMD 首字节跳跃）。
   - `to_utf8_bytes`（纯 ASCII 零分配借用 `&[u8]`，含非 ASCII 再转 UTF-8）与 `contains_only_one_byte()`（供 `rejs_capi` 的 `JS_ContainsOnlyOneByte` / `JS_GetStringData` 使用）。
3. 实现 `rejs_gc::Trace`：仅 `Rope` 与 `Slice` 含子 `GcPtr<JsStr>`，其余布局 Trace 为零操作。

## 三、相对参考路径

- `./crate/rejs_object/src/`
- `./skill/rust.md`
- `../git/quickjs/quickjs.c`
- `../git/hermes/lib/VM/StringPrimitive.cpp`
- `../git/miniblink132/quickjs/quickjs.c`

## 四、验收标准与执行命令

1. 单元测试覆盖：10 万次循环 `+` 拼接形成深 `Rope` 并安全展平不栈溢出、切片防内存滞留阈值测试、`External` 外部字符串 GC 释放回调触发、Latin1 与 UTF-16 跨布局相等性/字典序一致。
2. 运行 `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
