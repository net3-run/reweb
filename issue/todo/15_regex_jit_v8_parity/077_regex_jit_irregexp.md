# 077 在 rejs_jit 中实现可选 Irregexp-lite 原生正则 JIT（攻克 RegExp）

目标包: `rejs_jit`, `rejs_regex`
目标文件: `crate/rejs_jit/src/regex_jit/{mod.rs,compile.rs,arm64.rs,x64.rs}`, `crate/rejs_regex/src/jit_hook.rs`
前置依赖: `029`, `047`, `048`

## 一、背景与动机

在 [zoo.js.org](https://zoo.js.org/) Octane 17 项几何平均中，**`RegExp` 单项的跨引擎差距极大**：V8（Irregexp **9,580**）与 JSC（YARR **11,875**）是纯回溯解释器（Hermes-v1 **688**、QuickJS **464**、Brimstone **151**）的 **20x–70x**，直接决定能否在总分超越 V8！同时为严守单向无环（`rejs_jit -> rejs_vm -> rejs_regex`），**正则原生 JIT 必须放在 `rejs_jit/src/regex_jit/` 之内，并仅在开启 `jit` 特性时向 `rejs_regex` 注册零-`dyn` 函数指针 `RegexJitHook`**——关闭 `jit` 的 iOS 构型自动零开销回退 `029` SIMD 双过滤 + Lazy DFA + PikeVM！

## 二、核心设计与规范要求

1. **零环 `RegexJitHook` 契约（`rejs_regex/src/jit_hook.rs` & `rejs_jit/src/regex_jit/mod.rs`）**：
   - `rejs_regex` 定义纯函数指针钩子 `RegexJitFn = fn(compiled: &CompiledRegex, hay: RegexHaystack, start_pos: usize, cap_out: &mut [i32]) -> RegexJitRes`，严禁反向依赖 `rejs_jit`。
   - `rejs_jit::install_jit` 同时注册 `JitHookTable` 与 `RegexJitHook`；当正则执行达到热阈值（如 8 次匹配或输入 > 256 码元）时触发异步/同步单遍 Irregexp 机器码编译。
2. **Irregexp-lite ARM64 & x86_64 原生代码生成（`compile.rs`, `arm64.rs`, `x64.rs`）**：
   - 复用 `047`/`048` 汇编器与 `046` W^X 双映射/`MAP_JIT` 内存池：
   - **关键优化**：① 内联 SIMD/向量字符匹配与 Brimstone `MatchStartFilter`/`RequiredLiteralFilter`；② ASCII 256-bit 位图字符类（4 条位测试指令无分支命中 `\d`/`\w`/`\s`）；③ 原生固定长度量词循环展开与栈上 `ClearCapture` / 回溯帧栈（无堆分配捕获数组写 `cap_out`！）；④ 栈深与步长中断保护（防病理模式原生爆栈或阻塞事件循环）；⑤ 热切换 Latin1（`u8`）与 UTF-16（`u16`）双特化入口。

## 三、相对参考路径

- `./crate/rejs_jit/src/`
- `./crate/rejs_regex/src/`
- `./skill/rust.md`
- `../git/firefox/js/src/irregexp/`
- `../git/brimstone/src/js/runtime/regexp/`

## 四、验收标准与执行命令

1. 差分测试验证全部 `029` 复杂正则边界（`/v`、后行断言、反向引用、`ClearCapture`、重复具名组、`/g`/`/y`、孤立代理项）在 PikeVM 与 `regex_jit` 下捕获组偏移与 `lastIndex` 100% 一致。
2. Octane `regexp.js` 单项基准测试吞吐达到或超越 V8（目标 **`>= 10,500`–`12,000+`**），并确认 `--no-default-features`（iOS 无 JIT）零引入。
3. `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
