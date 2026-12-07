# 077 在 rejs_jit 中实现可选 Irregexp-lite 原生正则 JIT（攻克 RegExp）

目标包: `rejs_jit`, `rejs_regex`
目标文件: `crate/rejs_jit/src/regex_jit/{mod.rs,compile.rs,arm64.rs,x64.rs}`, `crate/rejs_jit/src/{lib.rs,tier.rs}`, `crate/rejs_regex/src/jit_hook.rs`
前置依赖: `029`, `047`, `048`

## 一、背景与动机

在 [zoo.js.org](https://zoo.js.org/) Octane 17 项几何平均中，**`RegExp` 单项的跨引擎差距极大**：V8（Irregexp **9,580**）与 JSC（YARR **11,875**）是把正则编译为原生代码的回溯匹配器，相对解释型回溯引擎（Hermes-v1 **688**、QuickJS **464**、Brimstone **151**）有 **20x–70x** 差距，直接决定能否在总分超越 V8！同时为严守单向无环（`rejs_jit -> rejs_vm -> rejs_regex`），**正则原生 JIT 必须放在 `rejs_jit/src/regex_jit/` 之内，并仅在开启 `jit` 特性时向 `rejs_regex` 注册零-`dyn` 函数指针 `RegexJitHook`**——关闭 `jit` 的 iOS 构型自动零开销回退 `029` SIMD 双过滤 + Lazy DFA + PikeVM！

## 二、核心设计与规范要求

1. **零环 `RegexJitHook` 契约（`rejs_regex/src/jit_hook.rs` & `rejs_jit/src/regex_jit/mod.rs`）**：
   - `rejs_regex` 定义纯函数指针钩子 `RegexJitFn = fn(compiled: &CompiledRegex, hay: RegexHaystack, start_pos: usize, cap_out: &mut [i32]) -> RegexJitRes`，严禁反向依赖 `rejs_jit`。
   - `rejs_jit::install_jit` 同时注册 `JitHookTable` 与 `RegexJitHook`；当正则执行达到热阈值（如 8 次匹配或输入 > 256 码元）时触发异步/同步单遍 Irregexp 机器码编译。对照 V8：默认 `--regexp-tier-up` 且 `regexp_tier_up_ticks = 0`，即 `IrRegExpData::TierUpTick` 在解释执行后把 ticks 减到 0，下一次执行即编译原生码（`jitless` 则隐含 `--regexp-interpret-all`），rejs 的阈值须做成可调开关以便对标。
2. **Irregexp-lite ARM64 & x86_64 原生代码生成（`compile.rs`, `arm64.rs`, `x64.rs`）**：
   - 复用 `047`/`048` 汇编器与 `046` W^X 双映射/`MAP_JIT` 内存池：
   - **关键优化**：① 内联 SIMD/向量字符匹配与 Brimstone `MatchStartFilter`/`RequiredLiteralFilter`；② ASCII 256-bit 位图字符类（4 条位测试指令无分支命中 `\d`/`\w`/`\s`）；③ 原生固定长度量词循环展开与栈上 `ClearCapture` / 回溯帧栈（无堆分配捕获数组写 `cap_out`！）；④ 栈深与步长中断保护（防病理模式原生爆栈或阻塞事件循环）；⑤ 热切换 Latin1（`u8`）与 UTF-16（`u16`）双特化入口。

## 三、相对参考路径

- `./crate/rejs_jit/src/`
- `./crate/rejs_regex/src/`
- `./skill/rust.md`
- `../git/v8/src/regexp/regexp-macro-assembler.h`（原生正则汇编接口：字符检查/回溯/成功等原语）
- `../git/v8/src/regexp/regexp-macro-assembler.cc`（公共辅助与剪枝）
- `../git/v8/src/regexp/regexp-macro-assembler-arch.h`（按体系结构选择宏汇编器实现）
- `../git/v8/src/regexp/arm64/regexp-macro-assembler-arm64.cc`（AArch64 正则原生码生成：字符类位图测试、回溯栈与量词循环）
- `../git/v8/src/regexp/x64/regexp-macro-assembler-x64.cc`（x64 正则原生码生成）
- `../git/v8/src/regexp/regexp-compiler.cc`（节点到原生码的一遍编译与 `EmitQuickCheck` 预过滤）
- `../git/v8/src/regexp/regexp-compiler-tonode.cc`（AST -> 节点图：量词/断言/后行断言结构）
- `../git/v8/src/regexp/regexp-nodes.h`（`Node` 层次：`SeqNode`/`ActionNode`/`ChoiceNode`/`LoopChoiceNode`）
- `../git/v8/src/regexp/regexp.cc`（调用原生码、结果向量与全局匹配循环）
- `../git/v8/src/regexp/regexp-stack.cc`（回溯栈内存管理与上限）
- `../git/v8/src/regexp/regexp-bytecodes.h`（原生码与解释器共用的语义规格）
- `../git/v8/src/objects/js-regexp.cc`（按输入编码缓存原生码与升级到原生码的时机）
- `../git/v8/src/objects/regexp-match-info.cc`（捕获偏移写入）
- `../git/v8/src/regexp/regexp-bytecode-peephole.cc`（窥孔融合多字节码为复合指令：对照原生内联优化）
- `../git/firefox/js/src/irregexp/`（SpiderMonkey 经 `import-irregexp.py` 导入的 V8 Irregexp，源码在 `imported/` 下，与上面的 V8 路径同源）
- `../git/brimstone/src/js/runtime/regexp/`

## 四、验收标准与执行命令

1. 差分测试验证全部 `029` 复杂正则边界（`/v`、后行断言、反向引用、`ClearCapture`、重复具名组、`/g`/`/y`、孤立代理项）在 PikeVM 与 `regex_jit` 下捕获组偏移与 `lastIndex` 100% 一致。
2. Octane `regexp.js` 单项基准测试吞吐达到或超越 V8（目标 **`>= 10,500`–`12,000+`**），并确认 `--no-default-features`（iOS 无 JIT）零引入。
3. `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
