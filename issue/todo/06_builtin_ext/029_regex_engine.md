# 029 实现手写 ES2025 正则引擎（SIMD 双预过滤 + Lazy DFA + 最左优先 PikeVM）

目标包: `rejs_regex`
目标文件: `crate/rejs_regex/src/{lib.rs,parse.rs,ir.rs,prefilter.rs,dfa.rs,vm.rs}`
前置依赖: `004`, `005`, `065`

## 一、背景与动机

标准 DFA 匹配 POSIX 最长语义（会将 `/a|ab/.exec("ab")` 错算为 `"ab"`），无法直接替代 ECMAScript 的 NFA 最左优先语义（`/a|ab/` 必为 `"a"`、`/a+?/` 必为 `"a"`）。同时吸收 `../git/brimstone/src/js/runtime/regexp/` 精致的双重预过滤（`MatchStartFilter` + `RequiredLiteralFilter`），我们在 `rejs_regex` 清晰职责分工：**SIMD 双预过滤 -> Lazy DFA（严格仅用于非 `/g`/非 `/y` `test()` 与负向快速拒识） -> 保持最左优先序的 PikeVM / 记忆化回溯 VM**（后续在 `077` 为热点正则叠加可选 `jit` 原生后端）。

## 二、核心设计与规范要求

1. **完整 ES2024 `/v` 与 ES2025 正则解析编译（`parse.rs`, `ir.rs`）**：
   - `/u` 与 `/v` **严禁并用**（`/a/uv` 抛 `SyntaxError`）；`/v` 完整支持集合差 `--`、交 `&&`、保留双标点校验、`\p{...}` 字符串属性 `\q{...}`（按最长串优先降序编译）、先 Simple Case Folding 再求集合差补、以及对 **`MayContainStrings` 集合取反（如 `[^\p{RGI_Emoji}]`/`[^\q{ab}]`）编译期直接抛 `SyntaxError`**。
   - **ES2025 重复具名捕获组与内联修饰符**：同分支序列内重名 `(?<x>a)(?<x>b)` 抛 `SyntaxError`，跨分支允许重名并聚合索引；`(?ims-ims:...)` 仅允许 `i/m/s`（拒绝 `(?ii:)`/`(?i-i:)`/`(?-:)`）并动态作用于内部反向引用 `/(a)(?i:\1)/`。
   - **逆向后行断言**：`(?<=...)`/`(?<!...)` 按右到左逆向编译执行；`/u`/`/v` 严格不分裂合法 UTF-16 代理对且孤立代理不误命中完整代理对；非 `/u`/`/v` 按 16-bit 码元与 Web Reality 退化。
2. **Brimstone 级 SIMD 双预过滤器（`prefilter.rs`）**：
   - `MatchStartFilter`：<= 3 个首字节走 `memchr`/`memchr2`/`memchr3`，否则采用 Latin1 256-bit 位图 + 非 Latin1 码点区间跳跃。
   - `RequiredLiteralFilter`：抽取必含子串用 `memchr::memmem` + 有界偏移窗口过滤。
   - **强制例外**：遇到粘性 **`/y`** 或非多行 **`^`** 锚定模式时**必须禁用预过滤**防止跳过 `lastIndex` 退化或漏判。
3. **严格分工的 Lazy DFA + 最左优先 PikeVM（`dfa.rs`, `vm.rs`）**：
   - **Lazy DFA（`dfa.rs`）**：状态键包含前字符类别 `LookSet`（支持 `^`/`$`/`\b`/`\B`）；**仅允许用于无捕获需求的非 `/g`/非 `/y` `test()` 及负向快速拒识（`find_span` 不直接取代 PikeVM）**，禁止用 POSIX 最长 DFA 截取捕获区！单线程容量封顶淘汰（禁用复数 `find_bounds` 及 `Arc`/`Mutex`）。
   - **最左优先 PikeVM（`vm.rs`）**：保持分支优先序并显式发射循环入口 **`ClearCapture`**（清理 `(?:(a)|(b))*` 残留捕获）与 ECMA `RepeatMatcher` 零宽迭代保护（`/(a*)*/.exec("b")`）；含反向引用时切入带 `(pc, pos)` 有界记忆化及 VM 中断回调检查的安全回溯路径防 ReDoS 挂死。
4. 全接口双模支持 `&[u8]`（Latin1）与 `&[u16]`（UTF-16），并禁止使用 `Arc`/`Mutex`。

## 三、相对参考路径

- `./crate/rejs_regex/src/`
- `./skill/rust.md`
- `../git/v8/src/regexp/regexp-parser.h`（正则 `Parser` 接口与报错点）
- `../git/v8/src/regexp/regexp-parser.cc`（正则语法解析：具名组/重复具名组、内联修饰符、`/v` 集合运算与 `MayContainStrings` 校验）
- `../git/v8/src/regexp/regexp-ast.h`（正则 AST 节点体系）
- `../git/v8/src/regexp/regexp-ast.cc`（AST 节点构造与区间合并）
- `../git/v8/src/regexp/regexp-compiler.cc`（编译到节点：量词展开、`EmitQuickCheck` 必含字符预检、大小写等价类）
- `../git/v8/src/regexp/regexp-nodes.h`（正则节点图：`Node`/`SeqNode`/`ActionNode`/`ChoiceNode` 层次）
- `../git/v8/src/regexp/regexp-compiler-tonode.cc`（AST 到节点图的转换：量词的贪婪/惰性/POSIX 循环）
- `../git/v8/src/regexp/regexp-interpreter.cc`（Irregexp 字节码回溯 VM：捕获槽写入与 `ClearCaptures`）
- `../git/v8/src/regexp/regexp-bytecodes.h`（Irregexp 字节码集：最左优先语义的可执行规格）
- `../git/v8/src/regexp/regexp-bytecode-peephole.cc`（字节码窥孔融合：对照指令融合优化）
- `../git/v8/src/regexp/experimental/experimental-compiler.cc`（线性引擎编译：NFA 状态图与捕获寄存器清理）
- `../git/v8/src/regexp/experimental/experimental-interpreter.cc`（线性 NFA 解释器：无回溯的并行执行）
- `../git/v8/src/regexp/experimental/experimental-bytecode.h`（线性引擎字节码与寄存器编码）
- `../git/v8/src/regexp/regexp.cc`（`RegExpImpl`：编译分层、全局匹配循环与最近匹配信息）
- `../git/v8/src/regexp/regexp-stack.cc`（回溯栈的伸缩与上限）
- `../git/v8/src/regexp/regexp-error.cc`（正则错误类型到消息的映射）
- `../git/v8/src/regexp/regexp-flags.h`（标志位掩码与合法性组合）
- `../git/v8/src/objects/js-regexp.cc`（`JSRegExp` 编译层级：未编译/ATOM/IRREGEXP/EXPERIMENTAL）
- `../git/brimstone/src/js/runtime/regexp/{compiler.rs,matcher.rs,match_start_filter.rs,required_literal_filter.rs}`
- `../git/quickjs/libregexp.c`

## 四、验收标准与执行命令

1. 通过 `cargo add -p rejs_regex memchr fearless_simd ihash thiserror` 添加依赖。
2. 单元测试覆盖：`/a|ab/.exec("ab") == ["a"]`、`/a+?/.exec("aaa") == ["a"]`、`/(?:(a)|(b))*/.exec("ab")` 第二轮清空 group 1、`/(a*)*/.exec("b")` 终止、ReDoS `/(a+)+b/` 线性返回、`/(?<=(\d+))(\d+)/.exec("123")` 逆向捕获、`/v` `[^\q{ab}]` 报 `SyntaxError`、`/y` 禁用预过滤、重复具名组与 `(?i:...)` + `\1` 联动。
3. 运行 `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
