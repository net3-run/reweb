[![crates.io](https://img.shields.io/crates/v/rejs_unicode.svg)](https://crates.io/crates/rejs_unicode) [![docs.rs](https://img.shields.io/docsrs/rejs_unicode)](https://docs.rs/rejs_unicode) [![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# rejs_unicode

rejs 引擎的 Unicode 数据层。

编译期把 Unicode 17.0.0 的字符属性、大小写映射、词法判定、`/v` 字符串属性和规范化数据固化为共享两级页表。运行时无第三方依赖，码点属性查询为 O(1)，字符串属性提供排序范围与序列列表。

ASCII 走内联快路径，非 ASCII 才访问页表。

- [使用](#使用)
- [接口](#接口)
  - [词法判定](#词法判定)
  - [大小写](#大小写)
  - [Unicode 属性](#unicode-属性)
  - [规范化](#规范化)
- [数据生成](#数据生成)

## 使用

```rust
use rejs_unicode::{
  BinaryProperty, NormalForm, case_fold_equiv, has_binary_property, is_id_start, normalize,
  to_lower,
};

assert!(is_id_start('中' as u32));
assert!(has_binary_property('A' as u32, BinaryProperty::Alphabetic));

let mut lower = [0u32; 3];
assert_eq!(to_lower(0x03A3, &mut lower), 1);
assert_eq!(lower[0], 0x03C3);

let mut equivalent = [0u32; 4];
let count = case_fold_equiv(0x006B, true, &mut equivalent);
assert_eq!(&equivalent[..count], &[0x004B, 0x006B, 0x212A]);

let mut output = Vec::new();
normalize(NormalForm::Nfd, &[0x00E9], &mut output);
assert_eq!(output, [0x0065, 0x0301]);
```

## 接口

### 词法判定

- `is_id_start` / `is_id_continue`：ECMAScript 标识符首字符与后续字符，包含 `$`、`_`、ZWNJ、ZWJ。
- `is_whitespace`：ECMAScript `WhiteSpace`，覆盖 `Zs`、`U+FEFF` 与 ASCII 空白。
- `is_line_terminator`：`LF`、`CR`、`U+2028`、`U+2029`。

### 大小写

- `to_lower` / `to_upper`：完整 Unicode 默认大小写映射，支持一对多展开。
- `is_cased` / `is_case_ignorable` / `is_final_sigma`：希腊语词尾 Sigma 的上下文判定。
- `canonicalize_regex` / `case_fold_equiv`：正则 `/i` 与 `/iu` 的等价类展开。

### Unicode 属性

- `general_category`：30 个具体类别；`is_general_category` 同时支持 `L`、`LC`、`M` 等类别组。
- `has_binary_property`：ECMA-262 表 65 的全部二元属性。
- `script` / `script_extension` / `script_by_name`：`Script` 与 `Script_Extensions`。
- `binary_property_by_name` / `general_category_by_name` / `string_property_by_name`：属性别名解析。
- `string_property`：`Basic_Emoji`、`RGI_Emoji` 等 7 个 `/v` 字符串属性，提供排序范围与字符串序列。

### 规范化

- `normalize`：`NFC`、`NFD`、`NFKC`、`NFKD`。
- `canonical_combining_class`：组合类。

## 数据生成

表的来源、下载地址与重新生成命令见 [gen/README.md](https://atomgit.com/net3/reweb/blob/main/crate/rejs_unicode/gen/README.md)。

