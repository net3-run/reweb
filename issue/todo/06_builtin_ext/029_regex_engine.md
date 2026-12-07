# 029 实现手写三段式 ES2025 正则引擎（SIMD 预过滤 + Lazy DFA + PikeVM）

目标包: `rejs_regex`
目标文件: `crate/rejs_regex/src/{lib.rs,parse.rs,ir.rs,prefilter.rs,dfa.rs,vm.rs}`
前置依赖: `004`, `005`

## 一、背景与动机

QuickJS 的 `libregexp` 与 Hermes 的正则引擎均采用纯回溯字节码执行，面对 `(a+)+b` 等病理模式极易退化为指数级 ReDoS 灾难，且普通字面量/前缀匹配未能利用 SIMD 加速。严禁引入外部 `regex` crate；本单在 `rejs_regex` 中手写三段式正则引擎：**字面量 SIMD 预过滤器 -> 线性时间 Lazy DFA（无需捕获子组或仅作存在性探测） -> PikeVM / 带回溯字节码 VM**，同时覆盖三大浏览器最新支持的 `/v`（`unicodeSets`）、重复具名捕获组与内联修饰符 `(?i:...)`。

## 二、核心设计与规范要求

1. **手写正则解析器与 IR（`parse.rs`, `ir.rs`）**：
   - 完整支持 `/gimsuydv` 全套修饰符、量词贪婪/惰性、具名捕获组 `(?<name>...)` 与 ES2025 同分支外重复具名组 `(?<x>a)|(?<x>b)`、内联修饰符 `(?ims-ims:...)`、正负先行/后行断言 `(?=...)`/`(?<=...)`、反向引用 `\1`/`\k<name>`。
   - `/u` 与 `/v`（`unicodeSets`）支持 `\p{...}` / `\P{...}`（调用 `rejs_unicode`）与 `/v` 字符类集合差 `--`、交 `&&`、嵌套方括号及多码点字符串属性 `\q{...}`。
   - 合法性校验：非法量词或无效转义在 `/u`/`/v` 模式下严格报 `SyntaxError`；非 `/u`/`/v` 下保留 Web Reality 兼容字符转义。
2. **SIMD 字面量预过滤器（`prefilter.rs`）**：
   - 编译期从 AST 抽取必含前缀/子串/首字符集，扫描长文本前先用 `memchr`/`memmem`/`fearless_simd` 跳跃候选起始位置，对大日志/HTML 匹配提速一个数量级。
3. **线性时间 Lazy DFA + PikeVM / 回溯（`dfa.rs`, `vm.rs`）**：
   - 若正则不含反向引用与任意长度环视（覆盖日常 95%+ 模式）：
     - `is_match` / `find_bounds` 直接由 **Lazy DFA**（按需缓存状态转移表，带上限容量淘汰防止状态爆炸）在 `O(N)` 线性时间完成，彻底免疫 ReDoS。
     - 需要捕获组且无反向引用时可用线性 **PikeVM** 或先用 Lazy DFA 锁定整段匹配起止 `[start, end)` 再仅对短切片做捕获边界抽取。
   - 含反向引用/复杂环视的模式切换至带循环步长保护与零进展空匹配检测的紧凑字节码回溯 VM。
4. 全部匹配接口同时支持 `&[u8]`（Latin1 快路径）与 `&[u16]`（UTF-16 精确索引与代理对识别）。

## 三、相对参考路径

- `./crate/rejs_regex/src/`
- `./skill/rust.md`
- `../git/quickjs/libregexp.c`
- `../git/hermes/lib/Regex/`

## 四、验收标准与执行命令

1. 单元测试覆盖：病理 ReDoS 模式 `/(a+)+b/.test("a".repeat(50000) + "c")` 在毫秒内线性返回 `false`、`/v` 集合差 `[\p{Decimal_Number}--[0-9]]`、重复具名捕获组 `(?<y>\d{4})|(?<y>\d{2})`、内联修饰符 `(?i:abc)def`、正负后行断言、以及 Latin1/UTF-16 代理对推进不分裂。
2. 运行 `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
