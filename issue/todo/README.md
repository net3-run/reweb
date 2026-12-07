# rejs 研发工期规划与并发调度总览

本文档将 `rejs` 全量六十四个任务单按模块内聚与依赖拓扑拆分为十二个增量工期目录，明确关键路径、四条并行轨道、`claude` 命令行多 worktree 并发开发规范与归档门禁。顶层架构决策见 [../index.md](../index.md)。

## 一、工期节奏与并行轨道总览

- 整体规模：12 个工期目录、64 个任务单，覆盖 16 个 Rust crate。
- 核心关键路径：`01` -> `02` -> `04` -> `05` -> `07` -> `08` -> `12`。
- **并行轨道 A（编译前端与正则独立推进）**：工期 `01` 完成后，[03_front_compiler](03_front_compiler/README.md)（`012`..`017`）与 `rejs_regex`（[029_regex_engine.md](06_builtin_ext/029_regex_engine.md)）可与 [02_gc_object](02_gc_object/README.md) 完全并行。
- **并行轨道 B（内建库横向并发）**：工期 `04`（VM 核心）完成后，[05_builtin_core](05_builtin_core/README.md) 的 6 个模块（`023`..`028`）与 [06_builtin_ext](06_builtin_ext/README.md) 的 5 个绑定模块（`030`..`034`）按模块文件正交拆开并行开发。
- **并行轨道 C（C ABI、基线 JIT、WebAssembly 与 Temporal/Intl 四线齐发）**：工期 `07` 完成后，[08_capi_miniblink](08_capi_miniblink/README.md)、[09_jit_baseline](09_jit_baseline/README.md)、[10_wasm_runtime](10_wasm_runtime/README.md) 与 [11_temporal_intl](11_temporal_intl/README.md) 互不阻塞、同步推进（其中 `047` ARM64 汇编器与 `048` x86_64 汇编器在 `046` 完成后亦可并行）。
- **并行轨道 D（评测脚手架早鸟启动）**：工期 `05` 完成后即可启动 [059_bench_harness_engine.md](12_bench_compat/059_bench_harness_engine.md) 至 [061_compat_test262_runner.md](12_bench_compat/061_compat_test262_runner.md) 搭建竞品对比框架与 `compat.nt` / `test262-rejs.toml` 运行器，待 `08`..`11` 完成后直接跑全量调优（`063`、`064`）。

## 二、十二个工期目录与交付排期

| 工期目录 | 波次 | 涉及包 | 任务范围 | 前置工期 | 核心交付与出口验收 |
|---|---|---|---|---|---|
| [01_workspace_core](01_workspace_core/README.md) | W1 | 根、`rejs_core`、`rejs_unicode` | `001`..`005`（5 单） | 无 | 13 包工作区、`clippy.toml`、NaN-box `Value(f64+i32)`、`AtomId+phf`、SIMD/数字、`rejs_unicode` 两级 Trie 表 |
| [02_gc_object](02_gc_object/README.md) | W2 | `rejs_gc`、`rejs_object` | `006`..`011`（6 单） | `01` | Bump 新生代、Size-Class 老生代、卡片表写屏障、弱引用/外部 Trace、`JsStr`(5 布局)、`Shape`、拦截器、`JsArray` Elements Kind |
| [03_front_compiler](03_front_compiler/README.md) | W2 | `rejs_parse`、`rejs_bc` | `012`..`017`（6 单） | `01` | 256 查表 SIMD DFA 词法器、扁平 Arena AST、RD/Pratt 解析器、寄存器 ISA、线性扫描分配/指令融合、`.rjsb` 零拷贝快照 |
| [04_vm_ic](04_vm_ic/README.md) | W3 | `rejs_vm` | `018`..`022`（5 单） | `02`, `03` | 寄存器栈帧、尾调用/Switch 双分派、Quickening、4-Way PIC、PC 范围异常表与 V8 栈、`eval`/TDZ/`with` |
| [05_builtin_core](05_builtin_core/README.md) | W4 | `rejs_builtin` | `023`..`028`（6 单） | `04` | `Object`/`Function`/`Symbol`、`Array`+TimSort、`String`(SIMD)、`Number`/`Math`/`Error`/URI、SIMD `JSON`、Realm 引导 |
| [06_builtin_ext](06_builtin_ext/README.md) | W2/W4 | `rejs_regex`、`rejs_builtin` | `029`..`034`（6 单） | `01` (`029`), `04` | 三段式手写正则（Lazy DFA+SIMD 预过滤）、`RegExp`、`Map`/`Set`/`Weak*`、`TypedArray`/`ArrayBuffer`、`BigInt`/`Date`、`Proxy`/`Reflect` |
| [07_async_module](07_async_module/README.md) | W5 | `rejs_bc`、`rejs_vm`、`rejs_builtin`、`rejs` | `035`..`039`（5 单） | `04`, `05`, `06` | 无栈生成器、Promise+微任务队列、`async`/`await`/AsyncGen、ES Module+TLA、`rejs` 门面与 `rejs`/`rejsc` CLI |
| [08_capi_miniblink](08_capi_miniblink/README.md) | W6 | `rejs_capi` | `040`..`045`（6 单） | `07` | `CapiHandleTable`、`rejs.h`、完整 QuickJS C API、`miniblink132`（`weolar`）全套扩展钩子、C++ 实机链接与 ASan 验证 |
| [09_jit_baseline](09_jit_baseline/README.md) | W6 | `rejs_jit`、`rejs_vm` | `046`..`050`（5 单） | `04`, `07` | W^X JIT 内存与 ABI、手写 AArch64/x86_64 汇编器、基线 JIT+PIC 桩+去优化、循环 OSR 与解释器差分等价测试 |
| [10_wasm_runtime](10_wasm_runtime/README.md) | W6 | `rejs_wasm`、`rejs`、`rejs_capi` | `051`..`054`（4 单） | `07` | 基于最小化 `wasmtime`（Cranelift+Winch）的 Wasm 引擎、零拷贝 `ArrayBuffer` 内存、`TypedFunc` 跳板与全套 JS API |
| [11_temporal_intl](11_temporal_intl/README.md) | W6 | `rejs_temporal`、`rejs_intl`、`rejs`、`rejs_capi` | `055`..`058`（4 单） | `07` | 基于 `temporal_rs` 的 TC39 `Temporal` 与基于 `icu`（ICU4X 2.x）的模块化 `Intl`，支持特性裁剪 |
| [12_bench_compat](12_bench_compat/README.md) | W7 | `rejs_bench`、`rejs`、全引擎 | `059`..`064`（6 单） | `05` (早鸟), `08`, `09`, `10`, `11` | 8 类性能套件（对比 QuickJS/Hermes/Boa/V8）、3-Browser Baseline `compat.nt` 校验、SVG/mdt 报告、Profile 调优达标与 Fuzz 封版 |

## 三、使用自动化工具调度 `claude` 并发开发与审查

并发开发、隔离工作树、门禁校验与归档流转已固化在 [../../auto.md](../../auto.md) 与 `./tool/` 工具链中（参考 `/Users/z/rs/any` 工作流）：

```bash
# 1. 预演检查正交批计划（不修改任何文件）
./tool/issueDev.js --dry-run 002 005

# 2. 认领入 issue/ing/，隔离创建 /tmp/reweb/<slug> worktree，并发拉起 claude -p（自动挂载 ../git 只读参考），串行合入 main 并执行四段门禁（失败自动续修），全绿后移入 issue/done/
./tool/issueDev.js 002 005

# 3. 主控代理对 issue/done/ 执行深度 Code Review：
#    - 通过：归档至 issue/reviewed/ 并清理 worktree 与临时分支
./tool/issueReview.js 002 005
#    - 需修订：在同工期目录新增聚焦修订卡（如 002r1_xxx.md），归档原卡后继续 ./tool/issueDev.js 002r1

# 4. 如遇合入冲突或需放弃退回 todo：
./tool/issueDev.js --merge 002 005
./tool/issueDev.js --release 002
```

## 四、领单、审查与归档闭环

1. **四态目录隔离**：`issue/todo/`（待办/修订） -> `issue/ing/`（并发开发中，防重复认领） -> `issue/done/`（门禁全绿，待 Code Review） -> `issue/reviewed/`（终态归档）。
2. **代码与测试门禁**：开发前阅读 [../../AGENTS.md](../../AGENTS.md) 与 [../../skill/rust.md](../../skill/rust.md)；修改文档时阅读 [../../skill/doc.md](../../skill/doc.md)；提交前必须通过 `./tool/issueGate.js`（fmt + oxlint + zero `#[allow]` + `<=800` 行 + clippy + nextest）。
3. **主控复核与持续拆卡**：按 [../../AGENTS.md](../../AGENTS.md) 与 [../../auto.md](../../auto.md) 要求，每单合入 `done/` 后由主控审查复杂性、零拷贝、英文复数命名与 `unsafe` 不变式，通过则归档至 `reviewed/`，发现缺陷则拆分 `r1/r2` 修订卡继续交由 `claude` 并发执行。
