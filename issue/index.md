# rejs 自研高性能 JavaScript 引擎架构与研发总览

本文档为 `rejs` 的顶层架构设计与全链路研发索引。项目定位为**直面 V8 级峰值性能、同时支持无 JIT 极速裁剪（iOS）**的新一代纯 Rust 2024 JavaScript 引擎，目标在 [zoo.js.org](https://zoo.js.org/) 两条赛道同时冲击第一名，并通过现代零冗余原生 C ABI（`include/rejs.h`）深度服务裁剪版 Chromium/Blink 与 Tauri 宿主。

## 一、对标 V8 与 `zoo.js.org` 第一名的核心架构设计

> 竞品数据基线（`zoo.js.org` 实时榜单 `engines.json`）：
> - **有 JIT 榜第一**：`v8 14.7.0`（arm64 **65,722** / amd64 **60,309**），紧随其后 `jsc`（60,954 / 51,384）、`spidermonkey`（30,664）。
> - **无 JIT 榜第一（iOS 核心参考）**：`hermes-v1`（arm64 **5,144** / amd64 **4,279**），`v8 jitless`（4,131 / 3,881），`jsc jitless`（3,377 / 3,099），`quickjs`（2,799 / 2,220），`brimstone`（585 / 548）。

`rejs` 吸收 QuickJS 的极简静态表、Hermes 的寄存器字节码、`../git/brimstone` 的 Realm 启动堆快照/`ValidityCell`/`NonZeroU64` 值编码、Firefox SpiderMonkey 的统一 `CacheIR -> Warp` 反馈思想以及 **V8 14.7（Pre-Parser + Ignition + Sparkplug + Maglev + Orinoco + Irregexp）** 的多层优化管线，在纯单线程 Rust 2024 中消除锁/原子/C++ 历史包袱。V8 源码对照统一取自 `../git/v8` 主干快照 `ff1932435f`（V8 16.1.0 候选；榜单基线 14.7.0 仅用于分数对标），各任务卡的“相对参考路径”已逐条校验存在，查阅约定见 [todo/README.md](todo/README.md) 第五节：

| 架构维度 | 借鉴来源（V8 / Brimstone / SpiderMonkey / Hermes） | `rejs` 核心实现 |
|---|---|---|
| **值编码 (`Value`)** | 负静默 NaN 空间分离 + 原生 `i32` 标签 | 64-bit NaN-boxing：`Value(u64)` 将全部非 `f64` 标签锁定负 qNaN `0xFFF8..=0xFFFF`（`0xFFF8_0000_0000_0000` 毒值拦截 x86_64 未规范化 NaN）；保留原生 IEEE-754 `f64` 零取反直进 FPR + 单指令 `bits < 0xFFF8_0000_0000_0000` + 原生 `i32` + `SmallBigInt`（`[-2^47, 2^47-1]`），热路径用 `Value::EMPTY` 哨兵零空间开销 |
| **前端与懒解析** | V8 Pre-Parser + Brimstone Arena AST | 256 查表 SIMD DFA 词法器 + 轻量 **Pre-Parser** 跳过未调用嵌套函数并采集自由变量集合（首次调用按需编译，攻克 `CodeLoad`）+ SoA 扁平 Arena AST + RD/Pratt ES2026 解析器 |
| **字节码 VM 与统一反馈** | V8 Ignition + SpiderMonkey `CacheIR` + Brimstone 变宽指令 | 统一单字节 **`Wide16` (`0xFE`)** 前缀寄存器 ISA + `FeedbackSlot` + 惰性 **COW Quickening**（冷函数零拷贝直跑只读 `.rjsb`，热函数单次拷贝转 `Owned` 并两态锁存融合）+ 寄存器持 `JsEnv` + 统一 `FeedbackVector`/`CacheIR`（记录 Named/Keyed/Call/Construct/BinOp/CmpOp/AllocSite） |
| **对象模型与数组** | V8 Slack Tracking / FieldRepr / ElementsKind + Brimstone `ValidityCell` | 32B 基头 + **尾部变长内联槽 + V8 Slack Tracking** + `FieldRepr`（`Smi`/`F64`/`Tagged`/`ConstFunc`）+ **`ValidityCell` 细粒度级联原型守卫** + `CommonShape` 池 + **7 态 `ElemKind`**（`Empty -> PackedI32 -> PackedF64 -> HoleyF64 -> PackedVal -> HoleyVal -> SparseDict`） |
| **Orinoco 级单线程分代压缩 GC** | V8 Scavenger + Page Compaction + Brimstone `ReadOnlySpace`/`gc-stress` | 2-4 MiB Bump-Pointer 新生代（Bit-0 转发位、`HandleScope` 固定页栈）+ 按页增量标记-Remark-清扫-**原地压缩**老生代（512B 卡片表 + **BOT `CardObjectTable`**）+ `LargeObjSpace` + `ReadOnlySpace`（零扫描）+ `gc-stress` 毒化自检 |
| **预序列化启动快照** | V8 Startup Snapshot + Brimstone `brimstone_serialized_heap` | **`rejs_snapshot`（`build.rs` 预烘焙完整默认 Realm）**：运行时 `memcpy` + 线性重定位，**`< 50 µs`** 启动全量 ES2026 Realm（且无需 JIT，iOS 直接享用） |
| **多层可插拔 JIT** | V8 Sparkplug + Maglev / SpiderMonkey Warp（均严格可选 Cargo 特性） | **Tier 2 (`rejs_jit`, `jit`)**：AArch64/x86_64 基线 JIT（W^X `MAP_JIT`/`memfd` 双映射、CacheIR 原生桩、内联 3 指令 bump 分配与 4 指令写屏障、零栈图安全点不变式）<br>**Tier 3 (`rejs_opt`, `opt-jit`)**：Maglev 级单遍 CFG-SSA 优化 JIT（多态函数内联、全链路 `i32`/`f64` 拆箱、值域/GVN/LICM/边界检查消除 BCE、**逃逸分析/标量替换与 Allocation Sinking**、双轨寄存器分配与精确 GC StackMap、Eager/Lazy Deopt + OSR） |
| **三+一段式正则引擎** | V8 Irregexp + Brimstone `MatchStartFilter`/`RequiredLiteralFilter` | `memchr`/SIMD 双层预过滤 + 线性 **Lazy DFA**（严格限定非 `/g`/非 `/y` `test()` 与快速拒识）+ 最左优先 **PikeVM**（`ClearCapture`）+ **`[cfg(feature = "jit")]` Irregexp-lite 原生正则 JIT**，全面覆盖 ES2024 `/v` 与 ES2025 修饰符/重名捕获组 |
| **可选标准 Crate** | Chrome/Firefox/Safari 三浏览器 Baseline | **`rejs_wasm`**（`wasmtime` Cranelift + 可选 `Winch`，Zero-Copy + WasmGC/EH/Memory64/JS String Builtins/JSPI）、**`rejs_temporal`**（`temporal_rs` 0.2.6）、**`rejs_intl`**（`icu` ICU4X 2.4.0 模块化） |
| **现代原生 C ABI (`rejs_capi`)** | V8 `HandleScope`/`Persistent` + 裁剪 Chromium/Blink 原生原语 | **完全摒弃 QuickJS `qjs-compat` 引用计数包袱**：单一现代 `include/rejs.h`，提供零分配基本值 `RejsVal`、O(1) 栈式 `HandleScope`、32-bit 防 ABA `PersistTable`、7 钩子 DOM 拦截器、双支持宿主 `userdata` + 两阶段弱回调与协同 GC 图追踪 |

## 二、功能取舍边界（不兼容 Node.js，覆盖三浏览器 Baseline 标准）

对齐 `../todo.md`，`rejs` 定位为嵌入式脚本、桌面宿主扩展与浏览器 JS 替代底座，明确不做 Node.js 兼容层，按 [../compat.nt](../compat.nt) + [../script/compatSync.js](../script/compatSync.js) 实时巡检 Can I Use / MDN BCD / WebDX `web-features`（生成 [compat_matrix.nt](compat_matrix.nt)，**`unmapped = 0`**）：

1. **必须完整支持（Everyday-V8 & Chrome/Firefox/Safari Baseline 核心面）**：
   - 语法与执行模型：ES2023–ES2026 完整语法（`var`/`let`/`const`/TDZ、上下文关键字 `using` / `await using`、`#!` Hashbang、`#private`/`#x in obj`、Import Attributes `with { type: 'json' | 'text' }`、ES2025 `import(x, { with })`、顶层 `await`、HTML 注释）。
   - 异步与模块：`function*`/`yield*`、全套 `Iterator` 助手（含 `includes`/`join`/`zip`/`zipKeyed`/`[Symbol.dispose]`）、`async`/`await`、异步生成器（`[Symbol.asyncDispose]`）、`Array.fromAsync`、完整 `Promise`（含 `try`/`withResolvers`）、ES Module（循环实时绑定、`import.meta`、错误不缓存）。
   - 标准内建对象：`Object`（`groupBy`）、`Function`、`Array`（`toSorted`/`toReversed`/`toSpliced`/`with`/`at`/`findLast*`/UTF-16 字典序 TimSort）、`String`（`isWellFormed`/`toWellFormed`/`toLocale*`）、`Number`/`Math`（`f16round`/`sumPrecise` via `xsum`）、`Boolean`/`Symbol`/`BigInt`/`Date`/`Error`（`Error.isError`/`SuppressedError`/V8 懒 `.stack`）、`JSON`（单遍直构流式 SIMD JSON、`rawJSON`/`isRawJSON`/`reviver` `context.source`）、`RegExp`（`/gimsuydv`、重名捕获组、`(?ims-ims:...)`、`RegExp.escape`）、`Map`/`Set`/`Weak*`/`FinalizationRegistry`（含非全局 `Symbol` 弱键与 `KeepDuringJob`）、`DisposableStack`/`AsyncDisposableStack`、`ArrayBuffer`（可调整大小/预留不搬移/`transfer`）/`SharedArrayBuffer`/`DataView`/`12 种 TypedArray`（含 `Float16Array`、`Uint8Array` SIMD Base64/Hex）、`Atomics`（`notify`/`waitAsync`/`pause` 宿主钩子）、`Proxy`/`Reflect`（13 陷阱）、`eval`/`Function`、URI 与可插拔 `console`。
   - **独立可裁剪 L5 标准扩展包**：`rejs_wasm`（Wasm 2.0 + WasmGC + Exception Handling `Tag`/`Exception`/`JSTag` + Memory64 + Multi-Memory + Relaxed SIMD + Extended Const + `toResizableBuffer`/`toFixedLengthBuffer` + JS String Builtins + 可选 `wasm-jspi`/`wasm-winch`）、`rejs_temporal`（全 8 类 + `toLocaleString` 4 组合互操作）、`rejs_intl`（含 `DurationFormat`/`Segmenter`/`NumberFormat v3`/`PluralRules`/`Locale` 完整信息）。
2. **明确排除**：Node.js 生态（`fs`/`path`/`http`/`net`/`Buffer`/`process`/CJS `require`/`libuv`/Electron/N-API）、Worker 宿主 API（`js-modules-workers`）、过时 Annex B HTML 包装方法与非标准 `RegExp.$1`、非严格模式 `arguments[i]` 双向绑定与向 `arguments` 赋值。

## 三、十九包分层工作区拓扑、可选特性矩阵与无环依赖规则

```text
reweb/
├── Cargo.toml                  # 19 个工作区成员，edition = "2024"，resolver = "3"
├── clippy.toml                 # 全局封禁 std 哈希与全部 28 种 Atomic* / Arc / Weak / Mutex / RwLock
├── compat.nt                   # Can I Use / MDN BCD / WebDX Baseline 巡检配置（NestedText）
├── action.js                   # @i18n.site/rs.action 多主机实机评测配置
├── issue/                      # index.md、compat_matrix.nt、todo/README.md、todo/01..15/、done/、reviewed/
├── crate/
│   │   # [L1: 纯原语、过程宏与静态表]
│   ├── rejs_core/              # NaN-box Value(f64+i32+SmallBigInt)、AtomId+phf、zmij/itoa/SIMD（ryu-js 仅 dev 差分预言机）
│   ├── rejs_macro/             # [新增] proc-macro: #[derive(GcTrace)], #[js_object], #[js_builtin], match_u32!
│   ├── rejs_unicode/           # 零运行时依赖编译期两级 Trie Unicode 表（含 /v Emoji 字符串集合与规范化表）
│   │
│   │   # [L2: 分代压缩 GC 与 V8 级对象模型]
│   ├── rejs_gc/                # Nursery + 增量标记-Remark-按页压缩 OldGen + BOT + LargeSpace + ReadOnlySpace + gc-stress
│   ├── rejs_object/            # 变长内联槽 JsObj + Slack Tracking + ValidityCell + FieldRepr + 7态 ElemKind + JsBigInt/JsProxy/JsPromise/JsRegExp 细胞 + half::f16
│   │
│   │   # [L3: 懒解析前端、字节码与正则引擎]
│   ├── rejs_parse/             # SIMD DFA 词法器 + Pre-Parser 懒跳过 + SoA Arena AST + RD/Pratt ES2026 解析器
│   ├── rejs_bc/                # Wide16 寄存器字节码 + FeedbackSlot 规划 + 线性扫描分配 + 校验器 + .rjsb 零拷贝
│   ├── rejs_regex/             # SIMD 双过滤 + 线性 Lazy DFA(test) + PikeVM(exec) + /v + 零-dyn RegexJitHook 入口
│   │
│   │   # [L4: 分层虚拟机、统一 Feedback/CacheIR 与核心内建库]
│   ├── rejs_vm/                # Loop分派(可选 cfg rejs_tail_call) + COW Quickening + FeedbackVector/CacheIR + 4-Way PIC + MOP/Proxy + promise_core + 零-dyn HookTable
│   ├── rejs_builtin/           # ES2026 内建库（直构流式 SIMD JSON + FastProtoGuard + 根栈保护 + TypedArray 快路径）
│   │
│   │   # [L5: 可选多层 JIT 与标准扩展层]
│   ├── rejs_jit/               # [feature: jit] W^X 双映射/MAP_JIT + AArch64/x86_64 汇编器 + Tier-2 Sparkplug 基线 JIT + OSR + Irregexp 正则 JIT (`regex_jit/`)
│   ├── rejs_opt/               # [新增, feature: opt-jit] Tier-3 Maglev 级 SSA 优化 JIT（内联/拆箱/GVN/LICM/BCE/逃逸分析/StackMap/Deopt）
│   ├── rejs_wasm/              # [feature: wasm] 最小化 wasmtime(Cranelift+Winch+gc+threads) + ResourceLimiter + JSPI
│   ├── rejs_temporal/          # [feature: temporal] temporal_rs 0.2.6 + Intl 4 组合互操作
│   ├── rejs_intl/              # [feature: intl] icu (ICU4X 2.4.0) + icu_experimental 0.7.0 + icu_provider_blob 2.4.0
│   │
│   │   # [L6: 预序列化启动快照、原生 C ABI 与门面]
│   ├── rejs_snapshot/          # [新增, feature: snapshot] build.rs 预烘焙 Realm 启动堆快照（<50µs 启动，零 JIT）
│   └── rejs_capi/              # 原生 C ABI (cdylib+staticlib)：HandleScope/PersistTable + 7 钩子 DOM 拦截器 + 协同 GC + include/rejs.h
├── rejs/                       # L6 Rust 门面与 CLI（rejs 解释器/REPL/--no-jit、rejsc 字节码编译）
└── bench/
    └── rejs_bench/             # L7 对标 zoo.js.org (#1 V8 / #1 JIT-less Hermes-v1) + Octane/JetStream/Web-Tooling + Test262 + Fuzzilli
```

### Cargo 可选特性裁剪矩阵（iOS 无 JIT 与全量 V8 级双轨自由切换）

| Cargo Feature | 对应 Crate / 模块 | 默认开启 | 体积与性能定位 |
|---|---|---|---|
| `--no-default-features` | `rejs_core..rejs_builtin` | 基础核心 | **零 JIT / 零 Wasm / 零外部大数据**（<= 1.5 MiB），纯粹高效解释器 |
| `snapshot` | `rejs_snapshot` | 是 | 编译期预序列化 Realm 启动堆快照（**`< 50 µs` 冷启动，零 JIT，iOS 强烈推荐开启**） |
| `jit` | `rejs_jit`（含 `regex_jit/`） | 是 | Tier-2 Sparkplug 基线 JIT + 正则 Irregexp-lite 原生 JIT（iOS 关掉即可通过审核） |
| `opt-jit` | `rejs_opt`（自动开启 `jit`） | 是 | Tier-3 Maglev 级 SSA 优化 JIT（直面 V8 峰值性能，关闭时零编译与内存开销） |
| `wasm` / `wasm-winch` / `wasm-jspi` | `rejs_wasm` | `wasm` 默认是 | `wasmtime`（最新稳定版；Cranelift 默认 / `winch` / `async` 纤程 JSPI），`OnceCell` 惰性初始化 |
| `temporal` / `temporal-fs-tzdb` | `rejs_temporal` | `temporal` 默认是 | `temporal_rs`（最新稳定版；支持内置 TZDB 或外部文件系统 TZDB） |
| `intl` / `intl-compiled-data` / `intl-external-data` | `rejs_intl` | `full` 开启 | ICU4X（最新稳定版）叠加式数据提供器（支持编译期内置与外部 `.postcard` Blob） |

预设组合：`default = ["snapshot", "jit", "opt-jit", "wasm", "temporal"]`；`full = ["snapshot", "jit", "opt-jit", "wasm", "temporal", "intl"]`。
**iOS 推荐配置**：`--no-default-features --features snapshot,wasm,temporal`（零动态代码生成，`W^X` 完全剥离，同时保留 `< 50 µs` 启动快照与完整语言/Temporal 能力；若 iOS 不含 Wasm 可仅用 `--no-default-features --features snapshot`）。

### 严格无环依赖拓扑

1. `rejs_core` -> `thiserror`, `ihash`, `phf` (`macros`), `zmij`, `itoa`, `fearless_simd`, `memchr`, `strum`（dev-dependency `ryu-js` 仅作差分预言机；`xsum`/`half` 不在本包，分别由 `rejs_builtin`/`rejs_object` 直接依赖，禁止二次导出）。
2. `rejs_macro` -> `proc-macro2`, `quote`, `syn`（纯编译期，零运行时依赖）。
3. `rejs_unicode` -> 零运行时外部依赖。
4. `rejs_gc` -> `rejs_core`, `rejs_macro`, `ihash`, `strum`, `thiserror`（禁止库内声明 `#[global_allocator]`，`rusty_alloc` 仅限二进制入口 `rejs` 与 `rejs_bench`）。
5. `rejs_object` -> `rejs_core`, `rejs_macro`, `rejs_unicode`, `rejs_gc`, `half`, `ihash`, `memchr`, `fearless_simd`, `thiserror`。
6. `rejs_parse` -> `rejs_core`, `rejs_macro`, `rejs_unicode`, `ihash`, `phf`, `memchr`, `fearless_simd`, `thiserror`。
7. `rejs_bc` -> `rejs_core`, `rejs_parse`, `crc32fast`, `ihash`, `thiserror`。
8. `rejs_regex` -> `rejs_core`, `rejs_macro`, `rejs_unicode`, `memchr`, `fearless_simd`, `ihash`, `thiserror`（暴露零-`dyn` `RegexJitHook` 槽，绝不反向依赖 `rejs_jit`！）。
9. `rejs_vm` -> `rejs_core`, `rejs_macro`, `rejs_unicode`, `rejs_gc`, `rejs_object`, `rejs_parse`, `rejs_bc`, `rejs_regex`, `ihash`, `thiserror`（通过零 `dyn` 静态函数指针表 `BuiltinHookTable`/`JitHookTable`/`OptHookTable`/`IntlHookTable`/`TemporalHookTable` 与上层解耦）。
10. `rejs_builtin` -> `rejs_core`, `rejs_macro`, `rejs_unicode`, `rejs_gc`, `rejs_object`, `rejs_regex`, `rejs_vm`, `ihash`, `zmij`, `itoa`, `half`, `xsum`, `jiff`（`tz-system`, 无内置 TZDB）, `fastrand`, `coarsetime`, `memchr`, `fearless_simd`, `thiserror`。
11. `rejs_jit` -> `rejs_core`, `rejs_gc`, `rejs_object`, `rejs_bc`, `rejs_regex`, `rejs_vm`, `ihash`, `thiserror`（内含 `regex_jit/` 模块并挂载 `RegexJitHook`）。
12. `rejs_opt` -> `rejs_core`, `rejs_gc`, `rejs_object`, `rejs_bc`, `rejs_vm`, `rejs_jit`, `ihash`, `thiserror`。
13. `rejs_wasm` -> `rejs_core`, `rejs_gc`, `rejs_object`, `rejs_vm`, `rejs_builtin`, `wasmtime`（最新稳定版：`cranelift,runtime,std,gc,gc-drc,threads` + 可选 `winch`/`async`）, `ihash`, `thiserror`。
14. `rejs_temporal` -> `rejs_core`, `rejs_gc`, `rejs_object`, `rejs_vm`, `rejs_builtin`, `temporal_rs`, `timezone_provider`, `ihash`, `thiserror`。
15. `rejs_intl` -> `rejs_core`, `rejs_gc`, `rejs_object`, `rejs_vm`, `rejs_builtin`, `icu`, `icu_experimental`, `icu_provider_blob`, `ihash`, `thiserror`。
16. `rejs_snapshot` -> build-dep `rejs_core..rejs_builtin`（可选 `rejs_temporal`），runtime 仅输出静态字节切片给 `rejs` / `rejs_capi` 挂载。
17. `rejs_capi` -> `rejs_core`, `rejs_gc`, `rejs_object`, `rejs_bc`, `rejs_vm`, `rejs_builtin`, 可选 `rejs_snapshot` / `rejs_jit` / `rejs_opt` / `rejs_wasm` / `rejs_temporal` / `rejs_intl`, `ihash`, `thiserror`。
18. `rejs` -> `rejs_core`, `rejs_gc`, `rejs_bc`, `rejs_vm`, `rejs_builtin`, 可选 `rejs_snapshot` / `rejs_jit` / `rejs_opt` / `rejs_wasm` / `rejs_temporal` / `rejs_intl`, `rusty_alloc`, `thiserror`。
19. `rejs_bench` -> `rejs`（`full`）, `rejs_capi`, 可选 `bench-quickjs` / `bench-quickjs-ng` / `bench-hermes` / `bench-boa` / `bench-v8`, `rusty_alloc`, `ihash`, `sonic-rs`, `thiserror`。

严禁使用 `nom`、`logos`、`pest`、`regex`、`boa_*`、`swc_*`、`oxc_*`、`serde_json`、`cranelift`（用于 JS JIT）、`inkwell`、`unicode-*` 等第三方引擎/解析/JS-JIT 库；WebAssembly、Temporal 与 Intl 仅在独立隔离的 L5 特性包内使用 `wasmtime`、`temporal_rs` 与 `icu`（ICU4X 2.4.0）。

## 四、现代原生 C ABI 契约设计（`include/rejs.h`，零 `qjs-compat`）

`rejs_capi`（构建为 `cdylib` + `staticlib` + `rlib`）仅提供**单一现代、版本化、为移动分代 GC 与 Blink/Tauri 宿主量身打造的 `include/rejs.h`**（彻底抛弃 QuickJS 逐值 `JS_DupValue`/`JS_FreeValue` 引用计数模型）：

1. **O(1) 栈式 `RejsHandleScope` + `RejsPersist` 移动 GC 句柄模型**：
   - `#[repr(C)] struct RejsVal(u64)`：原始立即数（`undefined`/`null`/`bool`/`i32`/`f64`/`SmallBigInt`）零表查询、零句柄分配；堆引用以栈作用域句柄或持久句柄访问，彻底消除 C++ 宿主侧类似 `miniblink132` 的巨型伪句柄数组税。
   - `rejs_scope_enter`/`rejs_scope_exit` 仅移动固定页句柄栈水位指针；`rejs_scope_escape` 将单个返回值提升至父作用域；Moving GC 线性扫描句柄页并原地回写转发指针，零反向哈希查询开销。
   - 长寿命跨作用域句柄采用带 32-bit `generation` 防 ABA 的 `PersistTable`（`rejs_persist_new`/`get`/`reset`/`free`/`set_weak`）。
2. **第一等 Blink/Chromium 原生宿主原语**：
   - **ABI 护栏与 Panic 边界**：`REJS_ABI_VERSION`、`RejsStatus`、`RejsAbiInfo { struct_size, major, minor, patch, feature_mask }`、所有 `extern "C"` 入口包覆 `ffi_guard!`（`dev` 捕获 `catch_unwind` 返回 `REJS_ERR_INTERNAL`，`release` `immediate-abort` 零开销）。
   - **零拷贝字符串与二进制视图**：`rejs_str_new_external_latin1`/`utf16`（带析构回调）、`rejs_str_view`、`rejs_ab_new_external` + 自定义 `ArrayBuffer` 分配器 + `rejs_ab_detach`、12 种 `TypedArray`（`rejs_ta_kind`/`rejs_ta_view`）。
   - **完整 7 钩子 Blink DOM 拦截器 + 内联字段**：`RejsInterceptor`（`indexed_get`/`indexed_set`/`name_get`/`name_set`/`name_query`/`name_delete`/`name_own_keys`）与 `rejs_class_register`（`internal_field_count` / `is_html_dda` / `rejs_obj_set_internal_ptr`）。
   - **两阶段弱析构 + 协同宿主 GC 图追踪**：支持 `JsObj` 与 `JsStr` 双挂载宿主 `userdata`、`REJS_WEAK_SCAN -> REJS_WEAK_FREE` 避重入协议、以及 `rejs_rt_set_gc_hooks` + `trace_epoch` 打破 C++ Oilpan/`RefPtr` 与 JS 双向引用环；配以 `REJS_JOB_PRE`/`POST` 微任务泵、跨线程安全 `AtomicBool` `rejs_rt_request_interrupt` 与 `#ifdef REJS_FEATURE_*` 可选扩展。

## 五、对标 V8 与 `zoo.js.org` 第一名的双轨评测与兼容度体系

| 赛道 / 指标维度 | 对标基线（同机绑定 P 核 + `zoo.js.org` 17 项指标） | 目标验收红线 |
|---|---|---|
| **赛道 A：无 JIT 模式（iOS 构型）** (`--no-default-features --features snapshot`) | `zoo.js.org` JIT-less 第一 **`hermes-v1`**（arm64 **5,144** / amd64 **4,279**）、`v8 jitless`（4,131） | Octane 几何平均 **`> 6,000–8,000`**（稳居 JIT-less 榜第一），Stripped 体积 **`<= 1.8 MiB`**（纯核 `<= 1.5 MiB`），零 `W^X` 页 |
| **赛道 B：全特性多层 JIT** (`--features snapshot,jit,opt-jit`) | `zoo.js.org` 总榜第一 **`v8 14.7.0`**（arm64 **65,722** / amd64 **60,309**）、`jsc`（60,954） | 与同机 V8 逐项拉齐并冲刺反超：Tier-2 对标 Sparkplug（`>= 0.9x V8 --no-opt`），Tier-3 `rejs_opt` 算术/对象/数组微基准 **`>= 0.9x–1.2x V8`**，Octane 17 项几何平均 **`>= 66,000`**（arm64 反超 V8 14.7.0 登顶第一） |
| **冷启动、内存与专用路径** | 同机 `v8`、`quickjs`、`hermes-v1` | Realm 快照冷启动 **`< 50 µs`（`<= 0.25x V8`）**、峰值 RSS **`<= 0.4x V8`**；流式 SIMD JSON **`>= 1.1x V8`**；Irregexp-lite 正则 **`>= 12,000`**（超 V8 9,580）；Wasm Cranelift **`>= 0.9x V8`** |
| **合规、快照与 Fuzzilli** | 固定 SHA `tc39/test262` + `javascript-zoo` `conformance/` + Fuzzilli | Everyday-V8 Test262 **`>= 96.5%`**（`jit`/`opt-jit` 相比解释器 **0 回归**，`wasm >= 98%`，`temporal >= 95%`，`intl >= 92%`）；`gc-stress` + `Fuzzilli` 24h 零崩溃/零误优化 |

## 六、强制编码与文档红线

1. 严格遵守 [../AGENTS.md](../AGENTS.md)、[../skill/rust.md](../skill/rust.md)、[../skill/bench.md](../skill/bench.md) 与 [../skill/doc.md](../skill/doc.md)：
   - Rust 2024 版（`resolver = "3"`），依赖一律通过 `cargo add` / `cargo add -D` 添加。
   - **第三方 crate 一律取最新稳定版**：`cargo add` 不带版本号（默认即最新），禁止 `@版本`、`=`、`<` 之类锁定或降级。规划里出现的版本号只是核实当日（2026-12-07）的快照——`wasmtime` 51.0.1、`temporal_rs` 0.2.6、`icu` 2.4.0、`icu_experimental` 0.7.0、`jiff` 1.1.0 等——开工时以实际解析到的版本为准，特性与 API 按当时的最新源码重新核对。
   - **禁止英文复数命名**：包名、目录名、文件名、函数名、变量名、结构体字段名均禁英文复数，集合用 `_li` 后缀，枚举集合变体用 `XxxList`（Cargo `tests/`、`features`、`rejs` 与外部 crate 名除外；ECMA-262 规定的 JS 属性名字符串如 `getOwnPropertyNames`/`keys`/`values`/`entries`/`unscopables` 不受此限，实现它们的 Rust 标识符仍须遵守）。
   - 单文件不超过 **800 行**；热路径禁止 `dyn`；单线程引擎包禁止 `Arc`/`Weak`/`Mutex`/`RwLock`/全部 28 种 `Atomic*`；全局哈希统一 `ihash`；禁止通配二次导出；所有 `unsafe` 块附英文 `// SAFETY:` 说明；代码注释全部用英文。
   - 严禁 `#[allow(...)]` / `#![allow(...)]`；每次合入均须经只读 `clippy --all-features`、`rejs` + `rejs_capi` 特性矩阵检查及 `./test.sh` 全绿通过。
   - Miri 统一经 `./miri.sh -p <crate>` 运行（仓库 `.cargo/config.toml` 启用了 `build-std`，直接 `cargo miri` 会失败）；`ihash` 硬件层是 `aese` 内联汇编，Miri 用例路径不得经过哈希表。

## 七、工期与任务索引

详细排期（15 个工期目录、81 个任务单：`001` 已归档 + `001r1`、`002`..`080` 待开发）、正交并行轨道与 `claude` 并发工作流见 [todo/README.md](todo/README.md)。
