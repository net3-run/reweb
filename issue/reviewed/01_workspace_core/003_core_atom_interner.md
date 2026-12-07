# 003 实现高低数组索引隔离的 AtomId 驻留表与编译期 phf 预定义表

目标包: `rejs_core`
目标文件: `crate/rejs_core/src/{atom.rs,predefined.rs}`
前置依赖: `002`

## 一、背景与动机

JavaScript 属性查找与字面量驻留需要 O(1) 整数比对 `AtomId`。参考 QuickJS 的 `JSAtom` 与 Hermes 的 `IdentifierTable`，我们将 `0..=0x7FFF_FFFF` 编码入 `AtomId(u32)` Bit-31 内联索引；同时修复 ECMA-262 完整合法数组下标（`0..=2^32 - 2`，即 `0..=4_294_967_294`）中 `2^31..=2^32 - 2` 若误用 Bit-31 位或会导致 `0x8000_0000 | 0xFFFF_FFFE == 0xFFFF_FFFE` 与 `2147483646` 碰撞的隐患，并将 Latin1 与 UTF-16 缓冲区物理分离以严格满足 `cast_ptr_alignment = "deny"`。

## 二、核心设计与规范要求

1. 定义 `#[repr(transparent)] #[derive(Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)] pub struct AtomId(u32);`：
   - Bit 31 (`0x8000_0000`) 严格仅用于 `0..=0x7FFF_FFFF` 内联下标：`try_from_inline_index(idx: u32) -> Option<AtomId>` 与 `as_inline_index(self) -> Option<u32>` 零分配零查表。
   - 完整 ECMA-262 数组下标 `2^31..=u32::MAX - 1`（`2147483648..=4294967294`）正常驻留于 `AtomTable`，并在 `AtomEntry` 标记 **`IS_HIGH_ARRAY_INDEX`**；`AtomTable::as_array_index(&self, id: AtomId) -> Option<u32>` 先判 Bit-31 快路径，再仅 1 次 `flag` 位检测即可精确识别高位数组索引且零碰撞。
   - **ID 空间闭合定义**：Bit-31 置位 = 内联数组下标；Bit-31 清零时 `id < PREDEFINED_COUNT` 为编译期预定义原子，`id >= PREDEFINED_COUNT` 为 `AtomTable` 槽位（`slot = id - PREDEFINED_COUNT`，承载运行时驻留字符串、动态 Symbol 与 `#private` 名称），三者互斥并覆盖全部 `u32`。
   - **规范数组索引字符串归约**：`intern_latin1`/`intern_utf16` 先判定入参是否为 `CanonicalNumericIndexString`（无前导零/正号/小数的十进制整数且 `<= 4294967294`），是则直接返回内联 `AtomId` 或复用唯一的高位索引条目，保证 `intern("123") == try_from_inline_index(123)`（数组索引键与同文本字符串键恒等）。
   - `0..PREDEFINED_COUNT` 为编译期固定 ID（含 ES2026 新增 `Symbol.dispose`、`Symbol.asyncDispose` 及常用内建属性名约 260 项，参考 `../git/brimstone/src/js/runtime/builtin_names.rs`、`../git/quickjs/quickjs-atom.h` 与 V8 `WELL_KNOWN_SYMBOL_ROOT_LIST`），通过 `phf::phf_map!` 编译期完美散列；Well-Known Symbol 以 `AtomKind::Symbol` 占据独立固定 ID 段，供 `Value::from_symbol` O(1) 构造。
2. 实现运行时 `AtomTable`：
   - 定义 `AtomKind { String, Symbol, Private }`（`phf` 仅命中 `String`，彻底隔离 `Symbol.iterator`、用户 `Symbol` 与类 `#private` 名称空间）。
   - 物理分离存储：**`latin1_buf: Vec<u8>` + `utf16_buf: Vec<u16>`**（杜绝奇数长度 Latin1 后切片 `&[u16]` 引发对齐 UB 与 Clippy 拒绝）。
   - 强制**跨编码去重不变量**：`intern_utf16` 若全部码元 `<= 0xFF`，先归约走 `latin1_buf` 查找与驻留，确保 `"foo"`（Latin1）与 `"foo"`（UTF-16）拥有同一 `AtomId`。
   - `AtomEntry` 紧凑控制在 16 字节：`{ offset: u32, len: u32, hash: u32, kind: AtomKind, flag: u8 }`；支持动态 Symbol 生命周期标注与 `mark_atom` / `sweep_unmarked` 槽位回收，并在死字节数超过活字节数时原地压缩 `latin1_buf`/`utf16_buf` 防止长时驻留内存泄漏。
3. 导出零拷贝视图 `AtomStr<'a> { Latin1(&'a [u8]), Utf16(&'a [u16]) }` 供编译器、`.rjsb` 与错误格式化使用。

## 三、相对参考路径

- `./crate/rejs_core/src/`
- `./skill/rust.md`
- `../git/v8/src/objects/name.h`（`raw_hash_field` 位域：哈希未计算掩码、整数索引缓存与哈希字段类型，对照 `AtomId` 内联索引与缓存哈希）
- `../git/v8/src/objects/name-inl.h`（`Name` 哈希的惰性计算与数组索引快速路径）
- `../git/v8/src/objects/string-table.cc`（进程级字符串驻留表：`StringTable::LookupKey`、弱表回收与重哈希）
- `../git/v8/src/objects/symbol-table.cc`（`Symbol.for` 全局符号注册表：对照 Symbol 命名空间隔离）
- `../git/v8/src/roots/roots.h`（`READ_ONLY_ROOT_LIST`/`WELL_KNOWN_SYMBOL_ROOT_LIST`：对照预定义原子与 Well-Known Symbol 固定 ID）
- `../git/v8/src/objects/keys.cc`（属性键枚举中数组索引键的提取与排序：对照 `as_array_index`）
- `../git/brimstone/src/js/runtime/builtin_names.rs`
- `../git/quickjs/quickjs-atom.h`
- `../git/hermes/lib/VM/IdentifierTable.cpp`

## 四、验收标准与执行命令

1. 通过 `cargo add -p rejs_core phf --features macros` 与 `ihash` 添加依赖。
2. 单元测试覆盖：`"0"`..`"2147483647"` 内联往返、`intern("123")` 与 `try_from_inline_index(123)` 等价、`"2147483648"` 与 `"4294967294"` 不碰撞且 `as_array_index` 返回 `Some`、`"4294967295"` 与 `"01"` 返回 `None`、`intern_latin1(b"abc") == intern_utf16(&[97,98,99])`、`Symbol`/`Private` 名称空间隔离、Well-Known Symbol 固定 ID 稳定、以及 `sweep_unmarked` 回收与缓冲区压缩。
3. 运行 `./sh/clippy.sh` 与 `./test.sh` 全绿通过。

## Dev Execution Report
- Runner: claude CLI (default, effort=high)
- Branch: issue/003_core_atom_interner
- Elapsed: 1939.0s
- Log: /tmp/reweb/log/dev-003_core_atom_interner-20261207-064436.log
- Gates (L1-diff): Gate 1 (fmt + oxlint), Gate 2 (clippy + no-allow + <=800 lines), Gate 3 (feature matrix), Gate 4 (nextest)
- Diff: Cargo.lock                                         | 127 +++-;  crate/rejs_core/Cargo.toml                         |   2 +;  crate/rejs_core/README.mdt                         |   3 +;  crate/rejs_core/examples/atom.rs                   |  37 ++;  crate/rejs_core/i18n/zh/README.md                  |  67 +++;  crate/rejs_core/src/atom.rs                        | 665 +++++++++++++++++++++;  crate/rejs_core/src/lib.rs                         |  10 +-;  crate/rejs_core/src/predefined.rs                  | 474 +++++++++++++++;  crate/rejs_core/tests/atom.rs                      | 460 ++++++++++++++;  crate/rejs_gc/Cargo.toml                           |  12 +;  crate/rejs_gc/README.mdt                           |   3 +;  crate/rejs_gc/examples/basic.rs                    |  41 ++;  crate/rejs_gc/i18n/zh/README.md                    | 101 ++++;  crate/rejs_gc/src/cell.rs                          | 398 ++++++++++++;  crate/rejs_gc/src/error.rs                         |  24 +-;  crate/rejs_gc/src/header.rs                        | 337 +++++++++++;  crate/rejs_gc/src/lib.rs                           | 312 ++++++++++;  crate/rejs_gc/src/nursery.rs                       | 402 +++++++++++++;  crate/rejs_gc/src/root.rs                          | 384 ++++++++++++;  crate/rejs_gc/tests/header.rs                      | 106 ++++;  crate/rejs_gc/tests/heap.rs                        | 182 ++++++;  crate/rejs_gc/tests/root.rs                        | 194 ++++++;  crate/rejs_gc/tests/trace.rs                       | 209 +++++++;  crate/rejs_macro/i18n/zh/README.md                 |   6 +-;  crate/rejs_macro/src/js_builtin.rs                 |  42 +-;  crate/rejs_macro/src/js_object.rs                  |  32 +-;  crate/rejs_macro/src/lib.rs                        |   8 +-;  crate/rejs_macro/tests/gc_trace.rs                 |  76 +--;  crate/rejs_macro/tests/js_builtin.rs               |  13 +;  crate/rejs_macro/tests/js_object.rs                |  29 +;  crate/rejs_macro/tests/match_u32.rs                |  16 +;  crate/rejs_macro/tests/ui/gc_trace_rejects_arc.rs  |  21 +;  .../tests/ui/gc_trace_rejects_arc.stderr           |   5 +;  crate/rejs_macro/tests/ui/gc_trace_rejects_rc.rs   |  21 +;  .../rejs_macro/tests/ui/gc_trace_rejects_rc.stderr |   5 +;  .../rejs_macro/tests/ui/gc_trace_rejects_union.rs  |  20 +;  .../tests/ui/gc_trace_rejects_union.stderr         |   5 +;  crate/rejs_macro/tests/ui/gc_trace_rejects_vec.rs  |  21 +;  .../tests/ui/gc_trace_rejects_vec.stderr           |   5 +;  .../tests/ui/js_builtin_rejects_duplicate_name.rs  |  16 +;  .../ui/js_builtin_rejects_duplicate_name.stderr    |   5 +;  .../tests/ui/js_builtin_rejects_empty_module.rs    |   6 +;  .../ui/js_builtin_rejects_empty_module.stderr      |   5 +;  .../ui/js_builtin_rejects_non_function_item.rs     |   9 +;  .../ui/js_builtin_rejects_non_function_item.stderr |   6 +;  .../ui/js_builtin_rejects_signature_mismatch.rs    |  16 +;  .../js_builtin_rejects_signature_mismatch.stderr   |   8 +;  .../tests/ui/js_object_rejects_duplicate_slot.rs   |  14 +;  .../ui/js_object_rejects_duplicate_slot.stderr     |   6 +;  .../ui/js_object_rejects_generic_zero_size_slot.rs |  14 +;  ...js_object_rejects_generic_zero_size_slot.stderr |  11 +;  .../tests/ui/js_object_rejects_non_tail_slot.rs    |  13 +;  .../ui/js_object_rejects_non_tail_slot.stderr      |   6 +;  .../tests/ui/js_object_rejects_packed.rs           |  12 +;  .../tests/ui/js_object_rejects_packed.stderr       |   5 +;  .../tests/ui/js_object_rejects_zero_size_slot.rs   |  12 +;  .../ui/js_object_rejects_zero_size_slot.stderr     |   5 +;  crate/rejs_unicode/gen/README.md                   |  31 +-;  crate/rejs_unicode/gen/unicode_gen.py              | 222 ++++++-;  crate/rejs_unicode/src/lib.rs                      |  12 +;  crate/rejs_unicode/src/prop.rs                     |  78 ++-;  crate/rejs_unicode/src/prop_name.rs                |  57 ++;  62 files changed, 5336 insertions(+), 108 deletions(-)
