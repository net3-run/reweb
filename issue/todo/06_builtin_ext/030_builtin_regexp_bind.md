# 030 实现 RegExp、RegExp.escape 与每 Realm 编译缓存

目标包: `rejs_builtin`
目标文件: `crate/rejs_builtin/src/regexp.rs`
前置依赖: `020`, `025`, `029`

## 一、背景与动机

将 `rejs_regex` 绑定到 ECMAScript `RegExp` 内建构造器、`RegExp.prototype` 符号协议及 `String` 联动方法，并实现三大浏览器均已支持的 `RegExp.escape()`（ES2025）。同时在 `Realm` 上维护小型正则编译 LRU 缓存，避免循环中重复 `new RegExp(pattern, flags)` 重新编译 DFA/字节码。

## 二、核心设计与规范要求

1. **`RegExp` 构造与静态方法**：
   - `new RegExp(pattern, flags)`、`RegExp(re)` 规范化（含处理 `Symbol.match` 与已有 `RegExp` 覆盖 `flags` 语义）。
   - ES2025 **`RegExp.escape(str)`**：按规范转义首字符十进制数字/ASCII 字母、语法元字符、`SyntaxCharacter`、控制字符与空白/行终结符，确保可安全拼入动态正则。
   - 接入每 Realm 编译缓存（`ihash` 键值 `(pattern_str, flags)`，容量如 64 项固定环槽），命中直接复用已编译正则字节码与预过滤状态。
2. **`RegExp.prototype` 属性与方法**：
   - 访问器：`source`、`flags`（按固定字母序 `dgimsuvy` 排列）、`global`/`ignoreCase`/`multiline`/`dotAll`/`unicode`/`unicodeSets`/`sticky`/`hasIndices`。
   - 核心方法：`exec`（更新 `lastIndex`、写入具名捕获 `.groups` 与 `/d` 标志的 `.indices` 与 `.indices.groups`）、`test`（对无捕获需求的简单正则跳过数组构造快路径！）。
   - 全部 5 个 Well-Known Symbol 协议方法：`[Symbol.match]`、`[Symbol.matchAll]`（返回懒迭代器）、`[Symbol.replace]`（支持 `$$`/`$&`/`$\``/`$'`/`$n`/`$<name>` 与替换函数）、`[Symbol.search]`、`[Symbol.split]`。

## 三、相对参考路径

- `./crate/rejs_builtin/src/`
- `./skill/rust.md`
- `../git/quickjs/quickjs.c`
- `../git/hermes/lib/VM/JSRegExp.cpp`

## 四、验收标准与执行命令

1. 单元测试覆盖：`/g` 与 `/y` `lastIndex` 推进边界、`test()` 无全局标志免分配、`hasIndices` (`/d`) `indices.groups` 精确偏移、`RegExp.escape` 全边界字符与代理项转义、`String.prototype.replaceAll` 与正则协议联动。
2. 运行 `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
