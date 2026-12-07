# 030 实现 RegExp、FastProtoGuard、RegExp.escape 与每 Realm 缓存

目标包: `rejs_builtin`
目标文件: `crate/rejs_builtin/src/regexp.rs`
前置依赖: `020`, `025`, `029`

## 一、背景与动机

将 `rejs_regex` 绑定至 ECMA-262 `RegExp` 构造器与协议方法、`RegExp.escape()`（ES2025）以及与 `String.prototype.{match,matchAll,replace,replaceAll,search,split}` 的完整联动；同时吸收 `../git/brimstone/src/js/runtime/regexp/fast_proto_guard.rs` 经验，利用 `ValidityCell` 在原型未被篡改时让 `String` 与 `RegExp.prototype.test` 走免数组分配与免动态查表快路径。

## 二、核心设计与规范要求

1. **`RegExp` 构造、静态方法与编译缓存**：
   - `new RegExp(pattern, flags)`、`RegExp(re)` 规范化及 **`RegExp[Symbol.species]`**。
   - **ES2025 `RegExp.escape(str)`**：按规范仅对首字符 ASCII 字母/十进制数字做 `\xNN` 转义，并完整转义 `SyntaxCharacter`、`ControlEscape`、空白/行终结符与**孤立 UTF-16 代理项**。
   - 每 Realm 固定大小单线程不可变编译缓存（`ihash` 环槽命中 `(pattern_atom_or_slice, flags)` -> `CompiledRegex` 不可变句柄，绝不共享可变 DFA 状态或引入 `Mutex`）。
2. **`RegExp.prototype` 访问器、快路径 `FastProtoGuard` 与符号方法**：
   - 全部标志访问器与 `source`、`flags`（按 `dgimsuvy` 字典序）及 **`RegExp.prototype.toString()`**。
   - `exec`（`/d` 标志 `.indices` & `.indices.groups`、重名捕获组聚合、`/g`/`/y` `lastIndex` 及合法代理对步进 `AdvanceStringIndex`）。
   - `test`：当且仅当 **`RegExp.prototype.exec` 与实例自身 `exec` 未被覆写** 时走免数组分配 Lazy DFA 快路径；若被脚本覆写 `exec` 则按规范委托自定义 `exec`！
   - 完整实现 `[Symbol.match]`/`[Symbol.matchAll]`/`[Symbol.replace]`/`[Symbol.search]`/`[Symbol.split]`，并借 `FastProtoGuard`（绑定 `ValidityCell`）加速未篡改 `RegExp.prototype` 时的 `String.prototype.{match,replace,search,split}` 联调（替换函数重入时遵循 `HandleScope` 根保护）。

## 三、相对参考路径

- `./crate/rejs_builtin/src/`
- `./skill/rust.md`
- `../git/v8/src/builtins/regexp.tq`（`RegExp` 构造器、`Symbol.species` 与原型框架）
- `../git/v8/src/builtins/regexp-test.tq`（`test`：未改写 `exec` 时走 `RegExpPrototypeTestFast`，否则委托 `exec`）
- `../git/v8/src/builtins/regexp-exec.tq`（`exec`：结果数组与 `lastIndex` 推进）
- `../git/v8/src/builtins/regexp-match.tq`（`[Symbol.match]` 协议入口）
- `../git/v8/src/builtins/regexp-match-all.tq`（`[Symbol.matchAll]`）
- `../git/v8/src/builtins/regexp-replace.tq`（`[Symbol.replace]`）
- `../git/v8/src/builtins/regexp-search.tq`（`[Symbol.search]`）
- `../git/v8/src/builtins/regexp-split.tq`（`[Symbol.split]`）
- `../git/v8/src/builtins/builtins-regexp.cc`（`RegExpEscape`：`RegExp.escape` 的逐字符转义规则）
- `../git/v8/src/builtins/builtins-regexp-gen.cc`（免结果数组分配的匹配体）
- `../git/v8/src/builtins/regexp-source.tq`（`source`/`flags` 访问器与 `toString`）
- `../git/v8/src/objects/js-regexp.cc`（`JSRegExp`：编译与原生码缓存）
- `../git/v8/src/objects/regexp-match-info.cc`（捕获偏移 -> 结果数组与 `indices`）
- `../git/v8/src/regexp/regexp-utils.cc`（`AdvanceStringIndex` 与未改写 RegExp 判定）
- `../git/v8/src/execution/protectors.cc`（`RegExpSpeciesProtector`：对照 `FastProtoGuard`）
- `../git/brimstone/src/js/runtime/regexp/fast_proto_guard.rs`
- `../git/brimstone/src/js/runtime/intrinsics/regexp_prototype.rs`

## 四、验收标准与执行命令

1. 单元测试验证：`RegExp.prototype.toString()`、`RegExp[Symbol.species]`、`RegExp.escape("foo_123")` 首字符与孤立代理转义、`test()` 在覆盖 `re.exec = ...` 时正确退回规范路径、`FastProtoGuard` 在修改 `RegExp.prototype[Symbol.match]` 后自动失效、与 `025` `String` 全方法联调。
2. 运行 `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
