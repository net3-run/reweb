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

输入文件可以直接放在 `$UCD` 下，也可以把 emoji 三个文件放在 `$UCD/emoji/` 下，生成器两处都会查找；同名时根目录优先。

## 输入校验和

生成器在读取任何输入前校验 SHA-256，任一文件不符即报错退出。升级 Unicode 版本时，先确认新输入，再运行 `--update-checksum` 重写下方清单；没有这一步，生成器不会接受新的输入。

<!-- checksum:begin -->
```text
2e1efc1dcb59c575eedf5ccae60f95229f706ee6d031835247d843c11d96470c  UnicodeData.txt
24c7fed1195c482faaefd5c1e7eb821c5ee1fb6de07ecdbaa64b56a99da22c08  DerivedCoreProperties.txt
130dcddcaadaf071008bdfce1e7743e04fdfbc910886f017d9f9ac931d8c64dd  PropList.txt
9f5e50d3abaee7d6ce09480f325c706f485ae3240912527e651954d2d6b035bf  Scripts.txt
ec2107e58825a1586acee8e0911ce18260394ac8b87e535ca325f1ccbeb06bc6  ScriptExtensions.txt
64e9a5f76f7a1e8b5a47d6a1f9a26522a251208f5276bdfa1559dac7cf2e827a  PropertyValueAliases.txt
ff8d8fefbf123574205085d6714c36149eb946d717a0c585c27f0f4ef58c4183  CaseFolding.txt
efc25faf19de21b92c1194c111c932e03d2a5eaf18194e33f1156e96de4c9588  SpecialCasing.txt
71fd6a206a2c0cdd41feb6b7f656aa31091db45e9cedc926985d718397f9e488  DerivedNormalizationProps.txt
2cb2bb9455cda83e8481541ecf5b6dfda66a3bb89efa3fa7c5297eccf607b72b  emoji-data.txt
12cc8267dc33cbd11ed32bcf6fc5dc2ad9c7a77bae1bdfba2f41b1b9b3ead8dd  emoji-sequences.txt
5b25441daed2322b068c5e70cda522946a4f0274df864445a1965a92e5fc5cad  emoji-zwj-sequences.txt
```
<!-- checksum:end -->

## 生成

```sh
python3 -I crate/rejs_unicode/gen/unicode_gen.py --ucd "$UCD"
```

升级 Unicode 版本时，确认输入后先更新校验和清单：

```sh
python3 -I crate/rejs_unicode/gen/unicode_gen.py --ucd "$UCD" --update-checksum
```

脚本只使用 Python 标准库。默认把二进制表写到 `crate/rejs_unicode/ucd/`，把名称查找表写到 `crate/rejs_unicode/src/prop_name.rs` 与 `src/script_name.rs`。`--src` 需指向 crate 的 `src` 目录：生成器会读取其中的 `prop.rs` 校验二元属性位序，再写回名称表。所有整数按小端序写入，与宿主字节序无关。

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
