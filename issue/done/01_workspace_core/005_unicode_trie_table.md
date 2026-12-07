# 005 生成零运行时依赖两级 Trie rejs_unicode 表（含 /v 与规范化数据）

目标包: `rejs_unicode`
目标文件: `crate/rejs_unicode/src/{lib.rs,table.rs,case.rs,prop.rs,norm.rs}`
前置依赖: `001r1`

## 一、背景与动机

ECMA-262 词法分析需要 `ID_Start`/`ID_Continue`/`WhiteSpace`/`LineTerminator`；`String.prototype` 需要完整大小写（含希腊语上下文词尾 Sigma）与 `normalize("NFC"/"NFD"/"NFKC"/"NFKD")`；ES2024 `/v` `unicodeSets` 正则还必须支持 Properties of Strings（`\p{Basic_Emoji}`、`\p{RGI_Emoji}` 等 7 项）与 `Script_Extensions`。我们在 `rejs_unicode` 编译期生成紧凑 `const` 两级共享页表（参考 `../git/brimstone/icu/custom_data/` 与 `../git/quickjs/unicode_gen.c`），零运行时外部依赖且全查询 O(1)。

## 二、核心设计与规范要求

1. ASCII `< 0x80` 全部 `#[inline(always)]` 单表/位掩码快路径：
   - `is_id_start(cp: u32) -> bool`、`is_id_continue(cp: u32) -> bool`
   - `is_whitespace(cp: u32) -> bool`（覆盖全部 Unicode `Zs` 类 + `\u{FEFF}` + ASCII 空白）
   - `is_line_terminator(cp: u32) -> bool`（`\n`, `\r`, `\u{2028}`, `\u{2029}`）
2. 大小写映射与正则表达式展开：
   - `to_lower(cp: u32, out: &mut [u32; 3]) -> usize`、`to_upper(cp: u32, out: &mut [u32; 3]) -> usize`、`is_cased(cp: u32) -> bool`、`is_case_ignorable(cp: u32) -> bool`（支撑希腊语词尾 Sigma `Σ -> ς/σ` 上下文判定）。
   - `canonicalize_regex(cp: u32, unicode_mode: bool) -> u32` 与 **`case_fold_equiv(cp: u32, unicode_mode: bool, out: &mut [u32; 4]) -> usize`**（直接向 `rejs_regex` Lazy DFA 与 PikeVM 展开如 `'k'`/`'K'`/`'\u{212A}'` 等价类）。
3. 完整 ES2024–ES2026 正则属性查询：
   - Unicode General Category 全部 30 个类别、ECMA-262 Table 65/66 全部二元属性（`ASCII`/`Alphabetic`/`White_Space`/`Hex_Digit`/`IDS_Binary_Operator` 等）、`Script` 与 **`Script_Extensions`**（`\p{scx=...}`）。
   - ES2024 7 项 **Properties of Strings**（`Basic_Emoji`、`Emoji_Keycap_Sequence`、`RGI_Emoji_Modifier_Sequence`、`RGI_Emoji_Flag_Sequence`、`RGI_Emoji_Tag_Sequence`、`RGI_Emoji_ZWJ_Sequence`、`RGI_Emoji` 排序范围与字符串序列数组，参照 `../git/brimstone/icu/custom_data/*.rs`）。
4. `norm.rs` 紧凑静态 `ccc`（Canonical Combining Class）、NFD/NFKD 分解与 NFC 合成双映射表，供 `String.prototype.normalize` 零外部依赖运行。
5. 静态 `.rodata` 页表共享去重以控总体积，并附带可复现 UCD 生成脚本说明（零运行时依赖）。

## 三、相对参考路径

- `./crate/rejs_unicode/src/`
- `./skill/rust.md`
- `../git/v8/src/strings/unicode.h`（Unicode 查询总接口：`unibrow::Utf8`、`ConvertCase` 等）
- `../git/v8/src/strings/unicode.cc`（由 UCD 生成的紧凑查表数据：大小写映射、字母/数字/空白表）
- `../git/v8/src/strings/unicode-inl.h`（内联快路径：ASCII 直接判定、非 ASCII 查表）
- `../git/v8/src/strings/char-predicates.cc`（空白/行终结符位图与数学符号/标识符谓词）
- `../git/v8/src/strings/string-case.cc`（`ConvertCase`：ASCII 快路径与希腊语词尾 Sigma 上下文规则）
- `../git/v8/src/regexp/regexp-compiler.cc`（大小写等价类展开：`/i` 的 `CharacterRange` 处理）
- `../git/v8/src/regexp/regexp-parser.cc`（`\p{...}` 属性名解析、`Script_Extensions` 与 `/v` 字符串属性校验）
- `../git/v8/src/regexp/experimental/experimental-compiler.cc`（`/v` Properties of Strings 在线性引擎中的编译处理）
- `../git/brimstone/icu/custom_data/`
- `../git/brimstone/src/js/common/unicode_property.rs`
- `../git/quickjs/unicode_gen.c`

## 四、验收标准与执行命令

1. 确认 `crate/rejs_unicode/Cargo.toml` 无任何外部运行时依赖。
2. 单元测试覆盖：希腊语词尾 Sigma (`"Σ"`, `"ΟΔΥΣΣΕΥΣ".toLowerCase()`)、`\u{00A0}`/`\u{FEFF}`/`\u{3000}` 空白判定、`/iu` `'k'`/`'\u{212A}'` 等价类、`RGI_Emoji`/`Basic_Emoji` 属性与 NFC/NFD 经典用例。
3. 运行 `./sh/clippy.sh` 与 `./test.sh` 全绿通过。

## Dev Execution Report
- Runner: claude CLI (default, effort=high)
- Branch: issue/005_unicode_trie_table
- Elapsed: 1419.4s
- Log: /tmp/reweb/log/dev-005_unicode_trie_table-20261207-060759.log
- Gates (L1-diff): Gate 1 (fmt + oxlint), Gate 2 (clippy + no-allow + <=800 lines), Gate 3 (feature matrix), Gate 4 (nextest)
- Diff: Cargo.lock                                         |   127 +;  crate/rejs_core/src/error.rs                       |    98 +-;  crate/rejs_core/src/lib.rs                         |    18 +-;  crate/rejs_core/src/span.rs                        |    73 +;  crate/rejs_core/src/value.rs                       |   470 +;  crate/rejs_core/tests/span_error.rs                |    69 +;  crate/rejs_core/tests/value.rs                     |   241 +;  crate/rejs_macro/Cargo.toml                        |     8 +;  crate/rejs_macro/README.mdt                        |     3 +;  crate/rejs_macro/i18n/zh/README.md                 |   117 +;  crate/rejs_macro/src/gc_trace.rs                   |   353 +;  crate/rejs_macro/src/js_builtin.rs                 |   373 +;  crate/rejs_macro/src/js_object.rs                  |   206 +;  crate/rejs_macro/src/lib.rs                        |    81 +-;  crate/rejs_macro/src/match_u32.rs                  |    94 +;  crate/rejs_macro/tests/gc_trace.rs                 |   329 +;  crate/rejs_macro/tests/js_builtin.rs               |   104 +;  crate/rejs_macro/tests/js_object.rs                |   173 +;  crate/rejs_macro/tests/match_u32.rs                |    81 +;  crate/rejs_macro/tests/ui.rs                       |     9 +;  .../tests/ui/gc_trace_rejects_conflicting_mark.rs  |    29 +;  .../ui/gc_trace_rejects_conflicting_mark.stderr    |     5 +;  .../tests/ui/gc_trace_rejects_hidden_ptr.rs        |    23 +;  .../tests/ui/gc_trace_rejects_hidden_ptr.stderr    |     5 +;  .../rejs_macro/tests/ui/gc_trace_rejects_string.rs |    21 +;  .../tests/ui/gc_trace_rejects_string.stderr        |     5 +;  .../ui/gc_trace_requires_generic_annotation.rs     |    20 +;  .../ui/gc_trace_requires_generic_annotation.stderr |     5 +;  .../tests/ui/js_builtin_rejects_borrowed_return.rs |    11 +;  .../ui/js_builtin_rejects_borrowed_return.stderr   |     5 +;  .../rejs_macro/tests/ui/js_builtin_rejects_cfg.rs  |    12 +;  .../tests/ui/js_builtin_rejects_cfg.stderr         |     5 +;  .../tests/ui/js_object_requires_array_tail.rs      |    10 +;  .../tests/ui/js_object_requires_array_tail.stderr  |     5 +;  .../tests/ui/js_object_requires_repr_c.rs          |    13 +;  .../tests/ui/js_object_requires_repr_c.stderr      |     5 +;  crate/rejs_unicode/README.md                       |    73 +;  crate/rejs_unicode/README.mdt                      |     3 +;  crate/rejs_unicode/examples/basic.rs               |    21 +;  crate/rejs_unicode/gen/README.md                   |    45 +;  crate/rejs_unicode/gen/unicode_gen.py              |   907 ++;  crate/rejs_unicode/i18n/zh/README.md               |    62 +;  crate/rejs_unicode/src/case.rs                     |   212 +;  crate/rejs_unicode/src/lib.rs                      |    28 +;  crate/rejs_unicode/src/norm.rs                     |   159 +;  crate/rejs_unicode/src/prop.rs                     |   490 +;  crate/rejs_unicode/src/prop_name.rs                |   120 +;  crate/rejs_unicode/src/script_name.rs              |   185 +;  crate/rejs_unicode/src/table.rs                    |   191 +;  crate/rejs_unicode/tests/case.rs                   |   110 +;  crate/rejs_unicode/tests/normalize.rs              |    68 +;  crate/rejs_unicode/tests/property.rs               |   211 +;  crate/rejs_unicode/ucd/VERSION                     |     1 +;  crate/rejs_unicode/ucd/case_data.bin               |   Bin 0 -> 36668 bytes;  crate/rejs_unicode/ucd/case_index.bin              |   Bin 0 -> 8704 bytes;  crate/rejs_unicode/ucd/case_page.bin               |   Bin 0 -> 14848 bytes;  crate/rejs_unicode/ucd/ccc_index.bin               |   Bin 0 -> 8704 bytes;  crate/rejs_unicode/ucd/ccc_page.bin                |   Bin 0 -> 17664 bytes;  crate/rejs_unicode/ucd/compose_data.bin            |   Bin 0 -> 9256 bytes;  crate/rejs_unicode/ucd/compose_index.bin           |   Bin 0 -> 8704 bytes;  crate/rejs_unicode/ucd/compose_page.bin            |   Bin 0 -> 13824 bytes;  crate/rejs_unicode/ucd/flag_index.bin              |   Bin 0 -> 69632 bytes;  crate/rejs_unicode/ucd/flag_page.bin               |   Bin 0 -> 184832 bytes;  crate/rejs_unicode/ucd/fold_data.bin               |   Bin 0 -> 17904 bytes;  crate/rejs_unicode/ucd/fold_index.bin              |   Bin 0 -> 8704 bytes;  crate/rejs_unicode/ucd/fold_len.bin                |     1 +;  crate/rejs_unicode/ucd/fold_off.bin                |   Bin 0 -> 5928 bytes;  crate/rejs_unicode/ucd/fold_page.bin               |   Bin 0 -> 14848 bytes;  crate/rejs_unicode/ucd/gc_index.bin                |   Bin 0 -> 8704 bytes;  crate/rejs_unicode/ucd/gc_page.bin                 | 13319 +++++++++++++++++++;  crate/rejs_unicode/ucd/nfd_data.bin                |   Bin 0 -> 21104 bytes;  crate/rejs_unicode/ucd/nfd_index.bin               |   Bin 0 -> 8704 bytes;  crate/rejs_unicode/ucd/nfd_page.bin                |   Bin 0 -> 19968 bytes;  crate/rejs_unicode/ucd/nfkd_data.bin               |   Bin 0 -> 41956 bytes;  crate/rejs_unicode/ucd/nfkd_index.bin              |   Bin 0 -> 8704 bytes;  crate/rejs_unicode/ucd/nfkd_page.bin               |   Bin 0 -> 34816 bytes;  crate/rejs_unicode/ucd/script_index.bin            |   Bin 0 -> 8704 bytes;  crate/rejs_unicode/ucd/script_page.bin             |   Bin 0 -> 42240 bytes;  crate/rejs_unicode/ucd/scx_data.bin                |     1 +;  crate/rejs_unicode/ucd/scx_index.bin               |   Bin 0 -> 8704 bytes;  crate/rejs_unicode/ucd/scx_len.bin                 |   Bin 0 -> 119 bytes;  crate/rejs_unicode/ucd/scx_off.bin                 |   Bin 0 -> 476 bytes;  crate/rejs_unicode/ucd/scx_page.bin                |   Bin 0 -> 19968 bytes;  crate/rejs_unicode/ucd/string_prop_meta.bin        |   Bin 0 -> 112 bytes;  crate/rejs_unicode/ucd/string_prop_range.bin       |   Bin 0 -> 1280 bytes;  crate/rejs_unicode/ucd/string_prop_seq.bin         |   Bin 0 -> 111648 bytes;  crate/rejs_unicode/ucd/ucanon_data.bin             |   Bin 0 -> 13828 bytes;  crate/rejs_unicode/ucd/ucanon_index.bin            |   Bin 0 -> 8704 bytes;  crate/rejs_unicode/ucd/ucanon_len.bin              |     1 +;  crate/rejs_unicode/ucd/ucanon_off.bin              |   Bin 0 -> 4576 bytes;  crate/rejs_unicode/ucd/ucanon_page.bin             |   Bin 0 -> 10752 bytes;  91 files changed, 19407 insertions(+), 7 deletions(-)
