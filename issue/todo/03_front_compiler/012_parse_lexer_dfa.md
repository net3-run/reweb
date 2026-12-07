# 012 实现手写 256 查表 SIMD DFA 词法器

目标包: `rejs_parse`
目标文件: `crate/rejs_parse/src/{lib.rs,token.rs,lexer.rs,keyword.rs}`
前置依赖: `004`, `005`

## 一、背景与动机

冷启动延迟直接取决于词法扫描与语法解析速度。禁止使用 `nom`/`logos`/`pest` 等第三方库；本单手写基于 256 字节首字符分派表 + `memchr`/`fearless_simd` 批量跳过的单次扫描 DFA 词法器，在无转义字符的常见标识符与字符串字面量上实现零拷贝切片直出，并将所有 ES2023 关键字通过 `phf` 编译期映射到枚举。

## 二、核心设计与规范要求

1. 定义紧凑 `Token { kind: TokenKind, span: Span, flag: TokenFlag }`（`has_line_terminator_before`、`has_escape`）。
2. 设计 `256` 项编译期常量跳表 `ASCII_DISPATCH: [AsciiClass; 256]`：
   - 空白与行注释/块注释：用 `memchr` / SIMD 一次跨过连续空格、`\n` 或 `*/` 边界；支持 HTML 风格单行注释 `<!--`（行内）与 `-->`（行首，按非模块 Script 语义）。
   - 标识符与关键字：ASCII `[A-Za-z_$0-9]` 连续扫描单循环完成；非转义且首字符为关键字范围时先查 `phf` 编译期关键字表，仅当含 `\`（`\uXXXX` / `\u{...}`）或非 ASCII 字节（>= 0x80）时才进入转义解码与 `rejs_unicode` 校验路径。
   - 字符串字面量：用 `memchr3(quote, b'\\', b'\n')` 高速扫到闭合引号；无反斜杠时直接产出零拷贝 `&'a str` 切片。
   - 模板字符串：内部维护轻量 `TemplateBraceStack` 记录 `${` 嵌套深度，配合解析器精准识别 `}` 后的模板续段（`TemplateMiddle`/`TemplateTail`）与标签模板非法转义（tagged template `cooked = None` 语义）。
   - 数字字面量：支持十进制、科学计数法、`0x`/`0b`/`0o`、数字分隔符 `_`（连续或首尾 `_` 报错）、`123n` BigInt 后缀及合法后续字符检查。
   - 正则字面量 `/pattern/flags` vs 除法 `/` / `/=`：由解析器按当前语法期望通过 `lex_regex_after_slash()` 显式触发，避免单独词法状态机错判。
3. 严禁 `unsafe` 越界或在无效 UTF-8 上 panic（输入强制以 `&[u8]` 经单次 UTF-8 校验后保证合法）。

## 三、相对参考路径

- `./crate/rejs_parse/src/`
- `./skill/rust.md`
- `../git/quickjs/quickjs.c`
- `../git/hermes/lib/Parser/JSLexer.cpp`

## 四、验收标准与执行命令

1. 使用 `cargo add -p rejs_parse phf memchr fearless_simd thiserror ihash`（严格按需）。
2. 单元测试覆盖：全部标点运算符（`?.`, `??=`, `>>>=`, `**=`）、正则与除法消歧上下文、嵌套模板字符串、`\u{...}` 关键字还原校验（如 `awai\u0074` 在非异步上下文）、HTML 注释与行终结符标记。
3. 运行 `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
