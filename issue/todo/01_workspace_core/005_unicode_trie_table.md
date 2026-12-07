# 005 生成零运行时依赖两级 Trie rejs_unicode 表

目标包: `rejs_unicode`
目标文件: `crate/rejs_unicode/src/{lib.rs,table.rs,case.rs,prop.rs}`
前置依赖: `001`

## 一、背景与动机

ECMA-262 词法分析器需要 `ID_Start` / `ID_Continue` / `WhiteSpace` / `LineTerminator` 判定，字符串与正则引擎需要 Unicode 大小写映射、正则 CaseFold（`/i` 与 `/iu`）及 `\p{...}` 属性类匹配。引入 `unicode-*` 运行时 crate 会带来多余依赖与间接查找开销；对照 `../git/quickjs/libunicode.c` 与 `unicode_gen.c`，我们实现纯 `const` 两级压缩块表，将全部查询降为 O(1) 两次数组索引且零运行时依赖。

## 二、核心设计与规范要求

1. ASCII 快速路径全部 `#[inline(always)]` 编译期 128-byte 查表或位掩码（`< 0x80` 绝不访问大表）：
   - `is_id_start(cp: u32) -> bool`、`is_id_continue(cp: u32) -> bool`
   - `is_whitespace(cp: u32) -> bool`、`is_line_terminator(cp: u32) -> bool`
2. 设计两级压缩块表（Page Size = 256 或 128 码点，相同属性页去重共享索引），总静态 `.rodata` 体积控制在 **200 KB 以内**：
   - `ID_Start` / `ID_Continue` 合并双位属性页表（`u8` 每码点 2 bit）。
   - `to_lower(cp: u32, out: &mut [u32; 3]) -> usize` 与 `to_upper(cp: u32, out: &mut [u32; 3]) -> usize`（支持 1 对多特殊大小写如 `ß` -> `SS`，`i` 土耳其规则留独立参数或标准根规则）。
   - `canonicalize_regex(cp: u32, unicode_mode: bool) -> u32`（同时支持非 Unicode `/i` 与 Unicode `/iu` 规范化及反查等价类，用于 `rejs_regex`）。
   - 核心 `\p{...}` 属性范围表：涵盖 Unicode General Category（`L`/`Lu`/`Ll`/`N`/`Nd`/`Z`/`Zs`/`P`/`S`/`M`/`C` 等全部 30 个类别）及常用 Script（`Latin`/`Han`/`Hiragana`/`Katakana`/`Hangul`/`Cyrillic`/`Greek`/`Arabic`）与 `ASCII`/`Alphabetic`/`White_Space`/`Hex_Digit` 等二元属性（有序 `[start..=end]` 范围或 bitset 查询）。
3. 编写可复现的离线生成脚本或开发工具（不引入运行时构建依赖），从 Unicode UCD 或对照 `../git/quickjs/unicode_gen.c` 产出静态表，并在包内附带简洁校验注释。

## 三、相对参考路径

- `./crate/rejs_unicode/src/`
- `./skill/rust.md`
- `../git/quickjs/libunicode.c`
- `../git/quickjs/libunicode-table.h`
- `../git/quickjs/unicode_gen.c`

## 四、验收标准与执行命令

1. 确认 `crate/rejs_unicode/Cargo.toml` 无任何外部运行时依赖。
2. 单元测试对照 `../git/quickjs/libunicode.c` 抽样验证：BMP 与补充平面标识符合法性（如中文汉字、`\u{1F600}` 非法标识符、`$`、`_`、ZWNJ/ZWJ `ID_Continue`）、全码点 `0..=0x10FFFF` 大小写映射无越界与 panic、常用 `\p{Letter}`/`\p{Script=Han}` 命中。
3. 运行 `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
