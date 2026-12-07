# 025 实现 String 全套方法、isWellFormed 与 SIMD 快路径

目标包: `rejs_builtin`
目标文件: `crate/rejs_builtin/src/string.rs`
前置依赖: `009`, `020`

## 一、背景与动机

`String` 原型方法如 `indexOf`、`split`、`replace`/`replaceAll`、`trim`、`slice` 在模板解析、路由和文本处理中极为频繁。利用 `rejs_object::JsStr` 的 Latin1/UTF-16/Slice/Rope 布局及 `memchr`/`fearless_simd`，大多数子串搜索与切分都可达到接近 C `memchr` 的吞吐。

## 二、核心设计与规范要求

1. **静态方法**：`fromCharCode`、`fromCodePoint`、`raw`。
2. **原型方法**：
   - 下标与码点：`charAt`、`charCodeAt`、`codePointAt`、`at`、`concat`。
   - 查找与比较：`indexOf`、`lastIndexOf`、`includes`、`startsWith`、`endsWith`（纯 Latin1 走 `memchr` SIMD 路径，跳过 UTF-16 转换）、`localeCompare`（未启用 `intl` 特性时使用高效根序码点比较；启用 `rejs_intl` 后可委托 `Intl.Collator` 钩子）。
   - 切片与裁剪：`slice`、`substring`、`substr`（长串返回 `JsStr::Slice` 零拷贝视图）、`trim`/`trimStart`/`trimEnd`（ASCII 空白先用指针双端夹逼，遇非 ASCII 再查 `rejs_unicode::is_whitespace`）、`padStart`/`padEnd`、`repeat`（倍增块拷贝）。
   - 大小写与规范化：`toLowerCase`/`toUpperCase`（纯 ASCII 单遍位运算 `| 0x20` / `& !0x20` SIMD 快路径；非 ASCII 查 `rejs_unicode`）、`normalize`（NFC/NFD/NFKC/NFKD 查表或紧凑合成规则）。
   - ES2024 代理项校验：`isWellFormed()`（无孤立代理项 `0xD800..=0xDFFF` 校验，Latin1 恒为 `true` O(1) 返回）、`toWellFormed()`（孤立代理项替换为 `U+FFFD`）。
   - 正则联动方法与迭代器：`match`、`matchAll`、`replace`、`replaceAll`、`search`、`split`（支持字面量字符串 `split(",")` 与正则分发）、`[Symbol.iterator]`。

## 三、相对参考路径

- `./crate/rejs_builtin/src/`
- `./skill/rust.md`
- `../git/quickjs/quickjs.c`
- `../git/hermes/lib/VM/StringPrimitive.cpp`

## 四、验收标准与执行命令

1. 单元测试验证：UTF-16 孤立代理对在 `isWellFormed`/`toWellFormed`/`codePointAt`/`[Symbol.iterator]` 下的精确行为、长串 `slice` 与 `repeat` 内存上限报错（`RangeError`）、`split` 空分隔符按 UTF-16 码元拆解及正则捕获组保留、`indexOf` Latin1 与 UTF-16 混查。
2. 运行 `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
