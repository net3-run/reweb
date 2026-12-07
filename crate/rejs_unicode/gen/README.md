# Unicode 表生成说明

`rejs_unicode` 运行时只读取 `ucd/` 下的二进制表，不依赖任何第三方 crate。表由 `unicode_gen.py` 从 Unicode 17.0.0 的 UCD 文本文件生成，仅在升级 Unicode 版本时重新执行。

## 输入文件

从以下地址下载到同一个目录（下文以 `$UCD` 表示）：

- `https://www.unicode.org/Public/17.0.0/ucd/UnicodeData.txt`
- `https://www.unicode.org/Public/17.0.0/ucd/DerivedCoreProperties.txt`
- `https://www.unicode.org/Public/17.0.0/ucd/PropList.txt`
- `https://www.unicode.org/Public/17.0.0/ucd/Scripts.txt`
- `https://www.unicode.org/Public/17.0.0/ucd/ScriptExtensions.txt`
- `https://www.unicode.org/Public/17.0.0/ucd/PropertyValueAliases.txt`
- `https://www.unicode.org/Public/17.0.0/ucd/CaseFolding.txt`
- `https://www.unicode.org/Public/17.0.0/ucd/SpecialCasing.txt`
- `https://www.unicode.org/Public/17.0.0/ucd/DerivedNormalizationProps.txt`
- `https://www.unicode.org/Public/17.0.0/ucd/emoji/emoji-data.txt`
- `https://www.unicode.org/Public/17.0.0/emoji/emoji-sequences.txt`
- `https://www.unicode.org/Public/17.0.0/emoji/emoji-zwj-sequences.txt`

`CompositionExclusions.txt` 不再单独读取，生成器使用 `DerivedNormalizationProps.txt` 中的 `Full_Composition_Exclusion` 派生属性。

## 生成

```sh
python3 -I crate/rejs_unicode/gen/unicode_gen.py --ucd "$UCD"
```

脚本只使用 Python 标准库。默认把二进制表写到 `crate/rejs_unicode/ucd/`，把名称查找表写到 `crate/rejs_unicode/src/prop_name.rs` 与 `src/script_name.rs`。所有整数按小端序写入，与宿主字节序无关。

## 表结构

- `*_index.bin` + `*_page.bin`：两级共享页表。码点先除以页大小得到页号，页号再索引去重后的页。
- 属性标志表使用 32 码点小页，以降低总体积；其余表使用 256 码点页。
- `case_data.bin`、`fold_*.bin`、`ucanon_*.bin`、`nfd/nfkd_*.bin`、`compose_*.bin`：变长记录，记录偏移存在页表里。
- `scx_*.bin`：仅保存显式 `Script_Extensions`，没有显式值的码点回退到 `{Script}`。
- `string_prop_*.bin`：7 个 ES2024 `/v` 字符串属性的排序范围与字符串序列。

重新生成后运行：

```sh
cargo +nightly fmt -p rejs_unicode
cargo +nightly nextest run -p rejs_unicode
```
