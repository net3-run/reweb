# 003 实现 AtomId 驻留表、整数索引编码与编译期 phf 预定义表

目标包: `rejs_core`
目标文件: `crate/rejs_core/src/{atom.rs,predefined.rs}`
前置依赖: `002`

## 一、背景与动机

JavaScript 属性访问、词法关键字与字节码常量池高度依赖属性名等价比较。参考 QuickJS 的 `JSAtom` 与 Hermes 的 `IdentifierTable` / `PredefinedStrings`，`rejs` 将所有合法数组下标（`0..u32::MAX - 1` 的非负整数）直接内联编码于 `AtomId(u32)` 的最高位（零哈希表插入），并将约 250 个高频内建属性名与 Well-Known Symbol 编译期映射为固定 `AtomId` 常量，实现 O(1) 整数比对。

## 二、核心设计与规范要求

1. 定义 `#[repr(transparent)] #[derive(Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)] pub struct AtomId(u32);`：
   - Bit 31 (`0x8000_0000`) 为数组下标内联标记：`AtomId::from_index(idx: u32)` 当 `idx < 0x8000_0000` 时直接返回 `AtomId(0x8000_0000 | idx)`，零分配零查表；`as_array_index()` 单条位运算还原 `Option<u32>`。
   - `0..PREDEFINED_COUNT` 为编译期固定 ID（`empty_string`、`length`、`prototype`、`__proto__`、`constructor`、`toString`、`valueOf`、`Symbol.iterator`、`Symbol.toStringTag`、`Symbol.unscopables`、`Symbol.asyncIterator`、`then`、`stack`、`message`、`name`、`eval`、`arguments`、`globalThis`、`undefined` 等约 250 项，参考 `../git/quickjs/quickjs-atom.h`）。
   - 使用 `phf::phf_map!` 在 `predefined.rs` 生成编译期静态完美散列映射 `&'static str -> AtomId`，词法/字节码加载识别内建属性零堆查表。
2. 实现运行时 `AtomTable`（仅用于动态字符串与非内建属性）：
   - 使用 `ihash` 开放寻址索引槽位表 + 紧凑字节缓冲区 `Vec<u8>`（按 Latin1 / UTF-16 区分存储）+ 元数据数组 `AtomEntry { offset: u32, len: u32, hash: u64, is_utf16: bool, mark_bit: bool, pinned: bool }`，支持 O(1) 按 `&[u8]`（ASCII/Latin1）与 `&[u16]` 直接查表驻留而不额外构造 UTF-8/UTF-16 临时 `String`。
   - 为小数字符串（如 `"0"`, `"42"`, `"4294967294"`）实现无溢出手写单次扫描 `parse_array_index(&[u8]) -> Option<u32>`，自动路由至 Bit-31 内联 `AtomId`，避免 `"123"` 污染动态表。
   - 预留 `sweep_unmarked(&mut self)` 与 `mark_atom(&mut self, id: AtomId)` 接口，供 `rejs_gc` 回收死属性名并复用槽位空闲链表。
3. 导出轻量 `AtomStr<'a>` 零拷贝视图枚举（`Latin1(&'a [u8])` / `Utf16(&'a [u16])`），供编译器序列化 `.rjsb` 与错误格式化使用。

## 三、相对参考路径

- `./crate/rejs_core/src/`
- `./skill/rust.md`
- `../git/quickjs/quickjs-atom.h`
- `../git/hermes/doc/Strings.md`
- `../git/hermes/lib/VM/IdentifierTable.cpp`

## 四、验收标准与执行命令

1. 通过 `cargo add -p rejs_core phf`（开启 `macros` 特性）与 `ihash` 添加依赖。
2. 单元测试覆盖：`"0"`..`"2147483647"` 内联下标往返与溢出回退、`"01"` 不被误判为下标、预定义 `phf` 查找全部命中、动态驻留与 `sweep_unmarked` 槽位复用。
3. 运行 `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
