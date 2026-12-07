# 025 实现 String 全套方法、isWellFormed 与 SIMD 快路径

目标包: `rejs_builtin`
目标文件: `crate/rejs_builtin/src/string.rs`
前置依赖: `009`, `020`

## 一、背景与动机

`String` 原型方法如 `indexOf`、`split`、`replace`/`replaceAll`、`trim`、`slice` 在文本与 DOM 处理中极为频繁。利用 `rejs_object::JsStr` 的五布局模型及 `rejs_unicode` 编译期规范化/大小写表，大多数子串操作可直抵 `memchr`/SIMD 原语吞吐上限。

## 二、核心设计与规范要求

1. **静态方法**：`fromCharCode`、`fromCodePoint`、`raw`。
2. **原型方法**：
   - 下标与码点：`charAt`、`charCodeAt`、`codePointAt`、`at`、`concat`、`[Symbol.iterator]`。
   - 查找与区域比较：`indexOf`、`lastIndexOf`、`includes`、`startsWith`、`endsWith`（Latin1 直走 `memchr`/SIMD）、`localeCompare` / **`toLocaleLowerCase`** / **`toLocaleUpperCase`**（未开启 `intl` 时走标准码点/根规则，启用 `rejs_intl` 时委托 `IntlHookTable`）。
   - 切片、裁剪与填充：`slice`、`substring`、`substr`（长串返回 `JsStr::Slice` 零拷贝视图）、`trim`/`trimStart`/`trimEnd`（并挂 **`trimLeft`/`trimRight`** 别名）、`padStart`/`padEnd`、`repeat`（倍增拷贝）。
   - 大小写与规范化：`toLowerCase`/`toUpperCase`（纯 ASCII 单遍 SIMD `| 0x20`/`& !0x20`，非 ASCII 查 `rejs_unicode` 含希腊语词尾 Sigma）、`normalize`（NFC/NFD/NFKC/NFKD 直接使用 `005` `rejs_unicode::norm`）。
   - ES2024 代理项校验：`isWellFormed()`（Latin1 恒为 `true` O(1) 返回）与 `toWellFormed()`（孤立代理替换为 `U+FFFD`）。
   - 正则协议分发：`match`、`matchAll`、`replace`、`replaceAll`、`search`、`split`（支持字面量字符串 `split(",")` 与 Symbol 协议调用：`025` 先以 `{ [Symbol.split]() {} }` 等自定义对象单测验证协议分发，真实 `RegExp` 联调纳入 `030`）。

## 三、相对参考路径

- `./crate/rejs_builtin/src/`
- `./skill/rust.md`
- `../git/brimstone/src/js/runtime/intrinsics/string_prototype.rs`
- `../git/hermes/lib/VM/StringPrimitive.cpp`

## 四、验收标准与执行命令

1. 单元测试验证：UTF-16 孤立代理对在 `isWellFormed`/`toWellFormed`/`codePointAt` 下准确、希腊语 Sigma 大小写与 `normalize("NFC"/"NFD")`、`trimLeft`/`toLocaleLowerCase`、长串 `slice`/`repeat` 内存上限、以及自定义 `[Symbol.split]` 对象协议测试（含回调中触发 GC 根保护）。
2. 运行 `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
