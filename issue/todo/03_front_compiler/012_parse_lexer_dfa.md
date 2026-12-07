# 012 实现手写 256 查表 SIMD DFA 词法器

目标包: `rejs_parse`
目标文件: `crate/rejs_parse/src/{lib.rs,token.rs,lexer.rs,keyword.rs}`
前置依赖: `003`, `004`, `005`, `065`

## 一、背景与动机

冷启动延迟直接取决于词法扫描与语法解析速度。禁止使用 `nom`/`logos`/`pest` 等第三方库；本单手写基于 256 字节首字符分派表 + `memchr`/`fearless_simd` 批量跳过的单次扫描 DFA 词法器，在无转义字符的常见标识符与字符串字面量上实现零拷贝切片直出，并将全部 ES2026 关键字与上下文关键字通过 `phf` 编译期映射。

## 二、核心设计与规范要求

1. 定义紧凑 `Token { kind: TokenKind, span: Span, flag: TokenFlag }`（`has_line_terminator_before`、`has_escape`、`has_legacy_octal`）。
2. 设计 `256` 项编译期常量跳表 `ASCII_DISPATCH: [AsciiClass; 256]`（配合 `match_u32!`）：
   - **Hashbang 与注释**：字节偏移 0 支持 ES2023 `#!...`；空白/行注释/块注释用 `memchr`/SIMD 跳过，块注释含换行置 `has_line_terminator_before`；支持 Script 模式 HTML 注释 `<!--`（行内）与 `-->`（行首或跨行块注释后行首，如 `/*\n*/ -->`）。
   - **标识符、私有标识与关键字**：`#` 紧接 `ID_Start`（中间禁空白）产出 `TokenKind::PrivateIdent`；ASCII `[A-Za-z_$0-9]` 单循环直扫并查 `phf::phf_map!`（ES2026 全关键字 + `using`/`await`/`async`/`of`/`from`/`as`/`with`），含 `\u` 或 `>= 0x80` 进入转义与 `rejs_unicode` 校验。
   - **字符串字面量**：用 SIMD/`memchr` 同时扫描闭合引号、`\`、`\n` **以及裸 `\r`（CR）**（未转义 `\r` 必须抛 `SyntaxError`！同时遵循 ES2019 JSON Superset 允许串内出现 U+2028/U+2029，而注释/ASI 仍视其为行终结符）。
   - **模板字符串**：`TemplateBraceStack` 为每层 `${` 维护内嵌 `{`/`}` 深度计数（防 `${ { a: 1 } }` 提前闭合）；同时对 `\r\n` 与裸 `\r` 规范化为 `\n`（含 `\r` 时不能零拷贝，确保 `raw` 与 `cooked` 均规范化，保留标签模板 `cooked = None` 语义）。
   - **数字字面量**：支持十进制、科学计数法、`0x`/`0b`/`0o`、分隔符 `_`（禁止 `00_1`/`08_1` 连续/首尾下划线）、`123n` BigInt（禁止 `1.0n`/`1e2n`/`010n`）、旧八进制 `077`/`08` 延迟严格模式标记、并禁止字面量后紧接 `\uXXXX` 或 `ID_Start`。
   - **正则与除法消歧**：`lex_regex_after_slash()` 支持解析器前瞻后**回退重扫（`relex_as_regex`）**，正确跳过字符类 `[ / ]` 内的 `/` 并收集完整后续 `ID_Continue` 作 flags。

## 三、相对参考路径

- `./crate/rejs_parse/src/`
- `./skill/rust.md`
- `../git/v8/src/parsing/scanner.h`（`Scanner` 接口：`Next`/`Peek`/`ScanRegExpPattern`/`ScanTemplateSpan`）
- `../git/v8/src/parsing/scanner.cc`（词法扫描：数字/字符串/模板/正则重扫/HTML 注释与换行标记）
- `../git/v8/src/parsing/scanner-inl.h`（单字符消费的内联快路径）
- `../git/v8/src/parsing/token.h`（`Token` 枚举与名称/属性表）
- `../git/v8/src/parsing/token.cc`（Token 名称/拼写与运算符映射）
- `../git/v8/src/parsing/keywords.txt`（关键字表源：生成关键字识别表）
- `../git/v8/src/parsing/keywords-gen.h`（由 `keywords.txt` 生成的关键字查表：对照 `phf::phf_map!`）
- `../git/v8/src/parsing/literal-buffer.h`（`LiteralBuffer`：一字节/双字节缓冲的字面量累积）
- `../git/v8/src/strings/char-predicates.h`（空白/行终结符/标识符字符谓词）
- `../git/brimstone/src/js/parser/lexer.rs`
- `../git/hermes/lib/Parser/JSLexer.cpp`
- `../git/quickjs/quickjs.c`

## 四、验收标准与执行命令

1. 使用 `cargo add -p rejs_parse phf --features macros` 及 `memchr fearless_simd thiserror ihash`。
2. 单元测试覆盖：字符串内裸 `\r` 报错 vs U+2028/U+2029 合法、模板 `\r\n` -> `\n` 与 `${ {a:1} }` 深层嵌套、`#!` 首行、`#priv` 与 `# priv` 报错、`077`/`08` 延迟严格错误、`1.0n` 报错、`/*\n*/ -->` HTML 注释、正则 `relex_as_regex` 与 `[/]/g` 字符类解析。
3. 运行 `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
