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
   - `0..PREDEFINED_COUNT` 为编译期固定 ID（含 ES2026 新增 `Symbol.dispose`、`Symbol.asyncDispose` 及常用内建属性名约 260 项，参考 `../git/brimstone/src/js/runtime/builtin_names.rs` 与 `../git/quickjs/quickjs-atom.h`），通过 `phf::phf_map!` 编译期完美散列。
2. 实现运行时 `AtomTable`：
   - 定义 `AtomKind { String, Symbol, Private }`（`phf` 仅命中 `String`，彻底隔离 `Symbol.iterator`、用户 `Symbol` 与类 `#private` 名称空间）。
   - 物理分离存储：**`latin1_buf: Vec<u8>` + `utf16_buf: Vec<u16>`**（杜绝奇数长度 Latin1 后切片 `&[u16]` 引发对齐 UB 与 Clippy 拒绝）。
   - 强制**跨编码去重不变量**：`intern_utf16` 若全部码元 `<= 0xFF`，先归约走 `latin1_buf` 查找与驻留，确保 `"foo"`（Latin1）与 `"foo"`（UTF-16）拥有同一 `AtomId`。
   - `AtomEntry` 紧凑控制在 16 字节：`{ offset: u32, len: u32, hash: u32, kind: AtomKind, flag: u8 }`；支持动态 Symbol 生命周期标注与 `mark_atom` / `sweep_unmarked` 槽位回收，并在死字节数超过活字节数时原地压缩 `latin1_buf`/`utf16_buf` 防止长时驻留内存泄漏。
3. 导出零拷贝视图 `AtomStr<'a> { Latin1(&'a [u8]), Utf16(&'a [u16]) }` 供编译器、`.rjsb` 与错误格式化使用。

## 三、相对参考路径

- `./crate/rejs_core/src/`
- `./skill/rust.md`
- `../git/brimstone/src/js/runtime/builtin_names.rs`
- `../git/quickjs/quickjs-atom.h`
- `../git/hermes/lib/VM/IdentifierTable.cpp`

## 四、验收标准与执行命令

1. 通过 `cargo add -p rejs_core phf --features macros` 与 `ihash` 添加依赖。
2. 单元测试覆盖：`"0"`..`"2147483647"` 内联往返、`"2147483648"` 与 `"4294967294"` 不碰撞且 `as_array_index` 返回 `Some`、`"4294967295"` 与 `"01"` 返回 `None`、`intern_latin1(b"abc") == intern_utf16(&[97,98,99])`、`Symbol`/`Private` 名称空间隔离、以及 `sweep_unmarked` 回收与缓冲区压缩。
3. 运行 `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
