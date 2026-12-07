# rejs 研发工期规划与并发调度总览

本文档将 `rejs` 全量 **81 个任务单**（`001` 已归档至 `issue/reviewed/`；`001r1` 及 `002`..`080` 共 80 个待办单位于 `issue/todo/`）按模块内聚与依赖拓扑拆分为 **15 个增量工期目录**，覆盖 **19 个 Rust crate**，直面 V8 级性能与 [zoo.js.org](https://zoo.js.org/) 双赛道第一（有 JIT 超越 V8 14.7.0 / 无 JIT 超越 Hermes-v1）。顶层架构决策见 [../index.md](../index.md)。

## 一、工期节奏与并行轨道总览

- 整体规模：15 个工期目录、81 个任务单（`001` 已完成归档 + 80 个待办单）、19 个 Rust crate。
- 核心关键路径：`01`（含 `001r1`, `065`） -> `02`（含 `078`） -> `04`（含 `067`） -> `05`（含 `068`） -> `07` -> `09`（Tier-2 Sparkplug 基线 JIT） -> **`14`（Tier-3 Maglev 级 SSA 优化 JIT `rejs_opt`：`069`..`076`）** -> `15`（`079` `zoo.js.org` 实测迭代夺冠 + `080` Fuzzilli 封版）。
- **并行轨道 A（宏、编译前端与正则独立推进）**：`001r1` 完成后，`065`（`rejs_macro`）先行；[03_front_compiler](03_front_compiler/README.md)（`012`..`017`）、[066_parse_preparse_lazy.md](13_macro_snapshot/066_parse_preparse_lazy.md) 与 `rejs_regex`（[029_regex_engine.md](06_builtin_ext/029_regex_engine.md)）可与 [02_gc_object](02_gc_object/README.md) 并行。
- **并行轨道 B（内建库横向并发）**：工期 `04`（VM 核心 + `067` 统一 Feedback/CacheIR）完成后，[05_builtin_core](05_builtin_core/README.md) 的 6 个模块（`023`..`028`）与 [06_builtin_ext](06_builtin_ext/README.md) 的 5 个绑定模块（`030`..`034`）按模块文件正交并发。
- **并行轨道 C（原生 C ABI、基线 JIT、Wasm、Temporal/Intl 与快照五线齐发）**：工期 `07`（含 `068` Realm 启动快照）完成后，[08_capi_miniblink](08_capi_miniblink/README.md)（单原生 `include/rejs.h`，`054`/`056`/`058` 不再触碰 `rejs_capi` 避免写冲突）、[09_jit_baseline](09_jit_baseline/README.md)、[10_wasm_runtime](10_wasm_runtime/README.md) 与 [11_temporal_intl](11_temporal_intl/README.md) 无冲突并行推进。
- **并行轨道 D（Tier-3 SSA 优化 JIT 与 RegExp JIT 并发攻坚）**：`047`/`048` 完成可立即启动 [077_regex_jit_irregexp.md](15_regex_jit_v8_parity/077_regex_jit_irregexp.md)；`rejs_opt` 内部在 `069` 后并行 `070` 与 `071`、`072` 与 `073`，在 `074` 后并行 `codegen_arm64` 与 `codegen_x64`。
- **并行轨道 E（`zoo.js.org` 评测与 Fuzz 脚手架早鸟启动）**：工期 `05` 后提前落地 `059`..`062`，工期 `14` 后直接由 `079` 跑通 Octane 17 项 / JetStream / Web Tooling 火焰图循环打磨直至双榜登顶。

## 二、十五个工期目录与交付排期

| 工期目录 | 波次 | 涉及包 | 任务范围 | 前置工期 | 核心交付与出口验收 |
|---|---|---|---|---|---|
| [01_workspace_core](01_workspace_core/README.md) | W1 | 根、`rejs_core`、`rejs_unicode` | `001`（已归档）, `001r1`, `002`..`005`（5 待办 + 1 归档） | 无 | 19 包工作区、28 种 `Atomic*` 门禁、负 qNaN `Value`、`AtomId` 高低数组索引分离、`xsum`/`half`/`ryu-js`、两级 Unicode + `/v` 表 |
| [02_gc_object](02_gc_object/README.md) | W2 | `rejs_gc`、`rejs_object` | `006`..`011`（6 单） | `01`, `065` | Bit-0 转发新生代、老生代 + BOT、`HostTracer`/`KeepDuringJob`、`JsStr`、`JsObj` 变长槽/Slack Tracking/`ValidityCell`/`FieldRepr`、7 态 `ElemKind` |
| [03_front_compiler](03_front_compiler/README.md) | W2 | `rejs_parse`、`rejs_bc` | `012`..`017`（6 单） | `01`, `065` | SIMD DFA 词法器、SoA Arena AST、ES2026 解析器、`Wide16` + 寄存器 `JsEnv` + `FeedbackSlot`、线性扫描 regalloc、`.rjsb` 与校验器 |
| [04_vm_ic](04_vm_ic/README.md) | W3 | `rejs_vm` | `018`..`022`（5 单） | `02`, `03`, `029` | 固定 `reg_buf` 与分派器、COW Quickening、4-Way PIC + MOP/`Proxy` 陷阱、不相交 `exception_table`、直接 `%eval%`/TDZ/`with` |
| [05_builtin_core](05_builtin_core/README.md) | W4 | `rejs_builtin` | `023`..`028`（6 单） | `04` | `Object`/`Function`/`Symbol`、`Array`+TimSort、`String`、`Number`/`Math`/`Error`、直构流式 SIMD JSON（含 `rawJSON`）、Realm 引导 |
| [06_builtin_ext](06_builtin_ext/README.md) | W2/W4 | `rejs_regex`、`rejs_builtin` | `029`..`034`（6 单） | `01`/`065` (`029`), `04` | SIMD 双过滤 + Lazy DFA(`test`) + PikeVM(`exec`) + `/v`、`RegExp`、`Map`/`Set`/`Weak*`、12 种 `TypedArray` + `Atomics`、`BigInt`/`Date`、`Proxy`/`Reflect` |
| [07_async_module](07_async_module/README.md) | W5 | `rejs_bc`、`rejs_vm`、`rejs_builtin`、`rejs` | `035`..`039`（5 单） | `04`, `05`, `06`, `066`, `068` | 无栈生成器 + `Iterator` 全套、核心 `Promise` + 微任务、`async`/`using`/`Array.fromAsync`、ESM(`json`/`text`)/TLA、`rejs` CLI（含 `--no-jit`） |
| [08_capi_miniblink](08_capi_miniblink/README.md) | W6 | `rejs_capi` | `040`..`045`（6 单） | `07`, `054`, `056`, `058` | 纯原生 `include/rejs.h`（零 `qjs-compat`）、O(1) `HandleScope` + `PersistTable`、7 钩子 DOM 拦截器、`SCAN->FREE` + 协同 GC、C++20 Blink + ASan |
| [09_jit_baseline](09_jit_baseline/README.md) | W6 | `rejs_jit`、`rejs_vm` | `046`..`050`（5 单） | `04`, `067` | W^X（`MAP_JIT`/`memfd` 双映射）与 `JitHookTable`、AArch64/x86_64 汇编器、Sparkplug 级基线 JIT + 内联分配/写屏障、OSR 与差分测试 |
| [10_wasm_runtime](10_wasm_runtime/README.md) | W6 | `rejs_wasm` | `051`..`054`（4 单） | `07` | 最小化 `wasmtime`（Cranelift+Winch+GC+Threads）、`ResourceLimiter` 防增长 UAF、WasmGC/EH/Memory64/`toResizableBuffer`/JS String Builtins/JSPI |
| [11_temporal_intl](11_temporal_intl/README.md) | W6 | `rejs_temporal`、`rejs_intl` | `055`..`058`（4 单） | `07` | `temporal_rs` 0.2.4 与 `icu` 2.2.0（`icu_experimental` + `icu_provider_blob`），完整 `Temporal`/`Intl` 与 4 组合互操作 |
| [12_bench_compat](12_bench_compat/README.md) | W7 | `rejs_bench`、`rejs` | `059`..`064`（6 单） | `05` (早鸟), `07`..`11` | 进程内 FFI 与隔离 CLI 双组对比、`compat.nt` + 固定 SHA `test262` + `javascript-zoo` `conformance/`、action/s3up、双轨差分 Fuzz |
| [13_macro_snapshot](13_macro_snapshot/README.md) | W1/W3/W5 | `rejs_macro`、`rejs_parse`、`rejs_vm`、`rejs_snapshot` | `065`..`068`（4 单） | `001r1`, `014`/`020`/`028` | `rejs_macro` 零 `dyn` 过程宏、V8 Pre-Parser 懒跳过、统一 `FeedbackVector`/`CacheIR`、`< 50 µs` 编译期 Realm 启动堆快照 |
| [14_opt_jit_maglev](14_opt_jit_maglev/README.md) | W7 | `rejs_opt`、`rejs_jit`、`rejs_vm` | `069`..`076`（8 单） | `050`, `067` | **Tier-3 Maglev 级 SSA 优化 JIT**：Oracle + CFG-SSA、多态内联与内建降级、类型特化与 `i32`/`f64` 拆箱、GVN/LICM/BCE、逃逸分析/标量替换、双轨 regalloc+StackMap、ARM64/x64 代码生成、Eager/Lazy Deopt + OSR |
| [15_regex_jit_v8_parity](15_regex_jit_v8_parity/README.md) | W2/W8 | `rejs_jit`、`rejs_regex`、`rejs_gc`、`rejs_bench`、`rejs` | `077`..`080`（4 单） | `007`, `029`, `047`/`048`, `060`, `064`, `076` | 可选 `Irregexp` 原生正则 JIT（`rejs_jit/src/regex_jit/`）、老生代按页压缩 + `LargeObjSpace`/`ReadOnlySpace` + `gc-stress`、`zoo.js.org` Octane/JetStream/Web-Tooling 夺冠打磨、4 类快照与 Fuzzilli |

## 三、使用自动化工具调度 `claude` 并发开发与审查

并发开发、APFS 写时复制构建隔离、`Cargo.lock` 自动合入、只读四段门禁校验与归档流转已固化在 [../../auto.md](../../auto.md) 与 `./tool/` 工具链中：

```bash
# 1. 预演检查正交批计划（不修改任何文件）
./tool/issueDev.js --dry-run 001r1

# 2. 认领入 issue/ing/，隔离创建 /tmp/reweb/<slug> worktree，并发拉起 claude -p，串行合入 main 并执行四段只读门禁，全绿后自动提交移入 issue/done/
./tool/issueDev.js 001r1

# 3. 主控代理对 issue/done/ 执行深度 Code Review：
#    - 通过：归档至 issue/reviewed/ 并清理 worktree 与临时分支
./tool/issueReview.js 001r1
#    - 需修订：在同工期目录新增聚焦修订卡（如 002r1_xxx.md），归档原卡后继续 ./tool/issueDev.js 002r1

# 4. 下一批正交并发示例（完成 001r1 后）
./tool/issueDev.js 002 005 065
```

## 四、领单、审查与归档闭环

1. **四态目录隔离**：`issue/todo/`（待办/修订） -> `issue/ing/`（并发开发中，持有 `.git/reweb-dev.lock`） -> `issue/done/`（门禁全绿并已提交） -> `issue/reviewed/`（终态归档）。
2. **代码与测试门禁**：开发前阅读 [../../AGENTS.md](../../AGENTS.md) 与 [../../skill/rust.md](../../skill/rust.md)；修改文档时阅读 [../../skill/doc.md](../../skill/doc.md)；提交前必须通过 `./tool/issueGate.js`（只读 `fmt + oxlint` / 零 `#[allow]` & `#![allow]` + `<=800` 行 + `clippy --all-features` / `rejs`+`rejs_capi` 特性矩阵 / `nextest`）。
3. **主控复核与持续拆卡**：按 [../../AGENTS.md](../../AGENTS.md) 与 [../../auto.md](../../auto.md) 要求，每单合入 `done/` 后由主控审查复杂性、零拷贝、英文复数命名与 `unsafe` 不变式，通过则归档至 `reviewed/`，发现缺陷则拆分 `r1/r2` 修订卡继续交由 `claude` 并发执行。
