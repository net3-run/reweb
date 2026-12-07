# rejs 自研高性能 JavaScript 引擎架构与研发总览

本文档为 `rejs` 的顶层架构设计与全链路研发索引。项目定位为可嵌入裁剪版 Chromium（`miniblink132` 架构演进路线）及 Tauri 宿主的轻量高性能 JavaScript 引擎，目标在不依赖任何第三方解析/编译/正则/JIT 库的前提下，于解释器（Tier 1）与基线原生 JIT（Tier 2）两条路径全面超越 QuickJS 与 Hermes，并通过独立 C ABI 包 `rejs_capi` 无缝替换 `../git/miniblink132/quickjs/`。

## 一、核心架构决策与超越 QuickJS / Hermes 的关键设计

`rejs` 吸收 QuickJS 的极简体积与 C ABI 形态，融合 Hermes 的寄存器字节码、隐藏类与分代堆思想，并以 Rust 2024 零成本抽象消除两者受限于 C/C++ 历史包袱的固有瓶颈：

| 维度 | QuickJS (`../git/quickjs`) | Hermes (`../git/hermes`) | `rejs` 核心设计 | 超越来源 |
|---|---|---|---|---|
| 值表示 (`Value`) | 64-bit NaN-box (`int32` + `float64` + 指针，强依赖运行时 refcount) | 64-bit NaN-box（无 `i32` 独立标签，整数常以 `f64` 运算） | 64-bit NaN-box：`f64` + 原生有符号 **`i32` 快速标签** + 48-bit 对齐 `GcRef` + `SmallBigInt` | 消除 QuickJS 热路径 refcount 增减；相比 Hermes 免除整型算术 `f64<->i32` 往返转换 |
| 虚拟机模型 | 栈式字节码（`push/pop/dup/rot` 指令密集） | 寄存器字节码（变长指令，8-bit 寄存器为主） | **SSA-lite 寄存器字节码 + 线性扫描分配 + 复制合并** | 相比 QuickJS 指令数减少约 50%；比 Hermes 更激进合并 `Mov` 与常量折叠 |
| 指令分派 | C `computed goto` | C++ `computed goto` | 双分派：`#[cfg(feature = "tail-call")]` **尾调用分派（`become`）** + `loop { match }` 回退 | 规避大 `match` 单一跳表预测失败，每条指令独立间接分支预测 |
| 运行时特化 | 无指令自修改，部分静态快路径 | 无指令内联特化 | **字节码就地 Quickening + 超级指令融合**（`AddI32`/`LtI32JmpFalse`/`GetElemPackedI32`） | 命中单态 `i32`/`f64`/密集数组时绕过通用多态分发与类型检查 |
| 属性与隐藏类 | `JSShape` + 运行时逐次查找（无站点 IC） | `HiddenClass` + 单槽 `Read/WritePropertyCacheEntry` + 原型负匹配 | **每代码块 4-Way 多态内联缓存（PIC）** + 原型 epoch 失效 + 转换写缓存（Add-Cache） | 对单态/多态属性访问实现 1-4 次指针比较直取内联槽，彻底超越 QuickJS |
| 数组存储 | 单一稀疏/密集 `JSValue` 数组 | `ArrayStorage` + `FastArray` | **自适应 Elements Kind**（`PackedI32` / `PackedF64` / `PackedValue` / `HoleyValue` / `SparseDict`） | 数值循环直接读写未装箱 `i32`/`f64` 连续切片，内存减半且可向量化 |
| 垃圾回收 | 确定性引用计数 + 周期性环检测器 | `Hades` 并发分代 GC（含 GC/WB 互斥锁与原子操作） | **单线程零锁零原子分代 GC**：2-4 MiB Bump-Pointer 新生代 + 大小分级老生代 + 512B 卡片表 + 增量标记 | 零 `Arc`/原子/互斥锁；分配仅 3 条指令，吞吐远超 QuickJS 引用计数且无 Hermes 锁同步开销 |
| 正则引擎 | 回溯型 `libregexp`（存在指数级 ReDoS 风险） | 自研字节码回溯引擎 | **三段式手写正则**：`memchr`/SIMD 字面量预过滤 + 线性时间 **Lazy DFA** + PikeVM/回溯回退 | 常见模式线性扫描，免疫回溯灾难 |
| 原生加速 | 无 JIT | 仅静态 Hermes（SH）实验性路径 | **零外部依赖手写基线 JIT（`rejs_jit`）**：AArch64 + x86_64 原生汇编器 + OSR + 4-Way PIC 桩 + 去优化 | 热点循环与高频调用进入本地机器码，不引入 LLVM/Cranelift 体积与编译耗时 |
| WebAssembly | 不支持 | 不支持 | **`rejs_wasm`（基于 `wasmtime` Cranelift + 可选 Winch）**：零拷贝 `ArrayBuffer`、特化 `TypedFunc` 跳板、4 GiB 护栏线性内存 | 纯 Rust 最快 Wasm JIT（近似原生 1.4x-1.8x），可选 Winch 秒级冷编译，零 C++/LLVM 构建 |
| C ABI 桥接 | 原生指针即 `JSValue` | JSI C++ 抽象，无 QuickJS C ABI | **`CapiHandleTable` 稳定句柄桥**：基本类型直通，`GcRef` 句柄化，完整覆盖 `miniblink132` 扩展 | 无痛接入 `miniblink132` 剪裁内核与现有 QuickJS 生态 |

## 二、功能取舍边界（不兼容 Node.js，覆盖日常 V8 绝大部分语义）

对齐 `../todo.md`，`rejs` 定位为嵌入式脚本、桌面宿主扩展与浏览器 JS 替代底座，明确不做 Node.js 兼容层，集中算力打磨核心语言与内建库性能：

1. **必须完整支持（Everyday-V8 核心面）**：
   - 语法与执行模型：ES2023–ES2026 主流三大浏览器（Chrome/Firefox/Safari Baseline）核心语义——`var`/`let`/`const`/TDZ、显式资源管理 `using` / `await using`（`Symbol.dispose`/`asyncDispose`）、闭包捕获、解构赋值、默认/剩余参数、展开语法、可选链 `?.`、空值合并 `??`、逻辑赋值、`class` 与 `#private` 私有字段/静态块、模板字符串、标记模板、`for..of`/`for..in`、`try`/`catch`/`finally`、HTML 注释 `<!--`/`-->`。
   - 异步与模块：生成器 `function*`/`yield*`、`Iterator` 助手方法（`Iterator.from`/`.map`/`.filter`/`.take`/`.drop`/`.flatMap`/`.reduce`/`.toArray`）、`async`/`await`、异步生成器 `async function*`、`for await..of`、`Array.fromAsync`、完整 `Promise` A+（含 `Promise.try`/`withResolvers`）与微任务队列、ES Module（静态 `import`/`export`、循环引用实时绑定、`import.meta`、动态 `import()`、Top-Level `await`、Import Attributes `with { type: 'json' }` 与 JSON 模块）。
   - 标准内建对象：`Object`（含 `Object.groupBy` 与 `__proto__`）、`Function`（`call`/`apply`/`bind`）、`Array`（含 `toSorted`/`toReversed`/`toSpliced`/`with`/`at`/`findLast*` 与稳定 TimSort）、`String`（含 `isWellFormed`/`toWellFormed`）、`Number`、`Math`（含 `f16round`/`sumPrecise`）、`Boolean`、`Symbol`、`BigInt`、`Date`（含 ISO-8601/RFC-2822 解析）、`Error` 家族（含 V8 `.stack`、`Error.isError`、`SuppressedError`）、`JSON`（SIMD `parse`/`stringify`）、`RegExp`（`/gimsuydv` `unicodeSets`、具名捕获组、重复组名、内联修饰符 `(?i:...)`、环视、`\p{}`、`RegExp.escape`）、`Map`（含 `Map.groupBy`/`getOrInsert`/`getOrInsertComputed`）、`Set`（含全部 7 个 ES2025 集合方法）、`WeakMap`/`WeakSet`/`WeakRef`/`FinalizationRegistry`、`DisposableStack`/`AsyncDisposableStack`、`ArrayBuffer`（含可调整大小与 `transfer`）/`SharedArrayBuffer`/`DataView`（含 `getFloat16`/`setFloat16`）及全部 12 种 `TypedArray`（含 `Float16Array` 与 `Uint8Array` SIMD Base64/Hex 互转）、`Atomics`（含 `waitAsync` 钩子）、`Proxy`/`Reflect`（全部 13 个陷阱）、`eval`/`Function`、URI 编解码、可插拔 `console` 钩子。
   - **可按特性裁剪的高阶标准包（L5 独立 Crate，避免拖累轻量核心）**：
     - **WebAssembly JS API（`rejs_wasm`，特性 `wasm` 默认开启，可选 `wasm-winch`）**：基于最小化 `wasmtime`（`Cranelift` JIT + 可选单遍 `Winch`），支持 4 GiB 护栏内存、零拷贝 `JsArrayBuffer::External` 映射、Top-16 `TypedFunc` 零分配跳板与 `WasmExternTable` GC 桥。
     - **TC39 Temporal（`rejs_temporal`，特性 `temporal` 默认开启）**：基于 V8/Chrome 与 Boa 共同选用的 **`temporal_rs`**（纯 Rust 零 FFI 损耗），提供完整 `Temporal.{Now,Instant,Duration,PlainDate,PlainTime,PlainDateTime,PlainYearMonth,PlainMonthDay,ZonedDateTime}` 与 `Date.prototype.toTemporalInstant`。
     - **ECMA-402 Intl（`rejs_intl`，特性 `intl` 可选，含 `intl-compiled-data` / `intl-external-data` 子特性）**：基于 Unicode Consortium 官方 **`icu`（ICU4X 2.x）**（纯 Rust 模块化零拷贝 CLDR 引擎），按需支持 `Intl.{Locale,Collator,NumberFormat,DateTimeFormat,PluralRules,RelativeTimeFormat,ListFormat,DisplayNames,Segmenter,DurationFormat}`；关闭 `intl` 时回退极简根序 `localeCompare`。
   - **自动化三浏览器基线巡检**：通过 [../compat.nt](../compat.nt)（NestedText 配置）与 [../script/compatSync.js](../script/compatSync.js) 实时拉取 Can I Use、MDN Browser Compat Data 与 W3C `web-features` 三大权威数据源，生成 [compat_matrix.nt](compat_matrix.nt) 自动审计 Chrome/Firefox/Safari 共同支持的 JS/Wasm 特性并按特性路由归属。
2. **明确排除 / 延后（不做无收益兼容包袱）**：
   - 彻底排除 Node.js 生态：`fs`/`path`/`http`/`net`/`child_process`/`Buffer`/`process`/CommonJS `require`/`libuv`/Electron/N-API。
   - 排除过时 Annex B HTML 字符串包装方法（`String.prototype.{anchor,blink,...}`）、非标准 `RegExp.$1` 静态属性、以及 `Object.prototype.__{define,lookup}{Getter,Setter}__` 之外的冷门历史遗留。
   - 参照 Hermes `../git/hermes/doc/SpecIncompat.md` 主动取舍极罕见非严格模式边缘语义：不做非严格模式 `arguments[i]` 与形参双向映射、禁止向 `arguments` 赋值、不做 Annex B 块级函数提升冲突边角。

## 三、十六包分层工作区拓扑、可选特性矩阵与无环依赖规则

```text
reweb/
├── Cargo.toml                  # 16 个工作区成员，edition = "2024"，resolver = "3"
├── clippy.toml                 # 全局封禁 std 哈希与单线程包 Arc/Mutex/RwLock/Atomic*
├── compat.nt                   # Can I Use / MDN BCD / WebDX Baseline 巡检配置（NestedText）
├── action.js                   # @i18n.site/rs.action 多主机实机评测配置
├── issue/                      # index.md、compat_matrix.nt、todo/README.md、todo/01..12/、done/
├── crate/
│   │   # [L1: 纯原语与编译期静态表]
│   ├── rejs_core/              # NaN-box Value(f64+i32+tag)、AtomId+phf、Span、Error、zmij/itoa/SIMD 工具
│   ├── rejs_unicode/           # 零运行时依赖编译期两级 Trie Unicode 表（ID_Start/Continue、大小写折叠、\p{}）
│   │
│   │   # [L2: 堆管理与对象模型]
│   ├── rejs_gc/                # 单线程分代 GC（Bump 新生代 + Size-Class 老生代 + 卡片表 + 弱引用与外部 Trace 钩子）
│   ├── rejs_object/            # JsStr(5 布局)、Shape 树、JsObj(4 内联槽+拦截器)、JsArray Elements Kind、12 种 TypedArray
│   │
│   │   # [L3: 前端编译器与正则引擎]
│   ├── rejs_parse/             # 手写 256 查表 SIMD DFA 词法器 + 扁平 Arena AST + RD/Pratt ES2026 解析器
│   ├── rejs_bc/                # 寄存器字节码 ISA、静态作用域解析、线性扫描寄存器分配、指令融合、.rjsb 零拷贝快照
│   ├── rejs_regex/             # 手写三段式正则引擎（SIMD 预过滤 + 线性 Lazy DFA + PikeVM/回溯 + /v unicodeSets）
│   │
│   │   # [L4: 虚拟机与核心内建库]
│   ├── rejs_vm/                # 寄存器 VM（尾调用/Switch 分派、Quickening、4-Way PIC、异常、闭包、生成器/异步、ESM）
│   ├── rejs_builtin/           # ES2026 核心内建库（Object/Func/Array/Str/Num/Math/JSON/RegExp/Collection/TypedArray/BigInt/Date/Promise/Proxy）
│   │
│   │   # [L5: 可选特性扩展与原生加速层]
│   ├── rejs_jit/               # [feature: jit] 零外部依赖手写 AArch64 + x86_64 基线 JIT + OSR + 4-Way PIC 桩 + 去优化
│   ├── rejs_wasm/              # [feature: wasm] 基于最小化 wasmtime(Cranelift+Winch) 的 WebAssembly 与零拷贝 JS API
│   ├── rejs_temporal/          # [feature: temporal] 基于 temporal_rs 的 TC39 Temporal API
│   ├── rejs_intl/              # [feature: intl] 基于 icu (ICU4X 2.x) 的模块化 ECMA-402 Intl API
│   │
│   │   # [L6: 对外接口与宿主绑定]
│   └── rejs_capi/              # C ABI (cdylib+staticlib)：CapiHandleTable + rejs.h + miniblink132 QuickJS 兼容头
├── rejs/                       # L6 Rust 门面与 CLI（rejs 解释器/REPL、rejsc 字节码预编译器）
└── bench/
    └── rejs_bench/             # L7 性能评测（对标 QuickJS/QuickJS-NG/Hermes/Boa/V8）与 3-Browser Baseline 兼容校验
```

### Cargo 可选特性裁剪矩阵

| Cargo Feature | 对应 Crate / 模块 | 默认开启 | 体积与性能定位 |
|---|---|---|---|
| `--no-default-features` | `rejs_core..rejs_builtin` | 基础核心 | 极简纯 ES2026 解释器，零 Wasm/JIT/Temporal/Intl 数据，适合最小嵌入式配置 |
| `jit` | `rejs_jit` | 是 | 手写 AArch64 + x86_64 基线 JIT + OSR，计算与对象循环提速至 QuickJS 6x+ |
| `wasm` / `wasm-winch` | `rejs_wasm` | `wasm` 默认是 | `wasmtime`（Cranelift 默认 / `wasm-winch` 秒级冷编译），零拷贝共享内存 |
| `temporal` | `rejs_temporal` | 是 | `temporal_rs`（V8 同源 Rust 实现），完整时区/日历精准时间运算 |
| `intl` / `intl-compiled-data` / `intl-external-data` | `rejs_intl` | `full` / `browser` 开启 | ICU4X 2.x 模块化本地化，支持编译期内置数据或外部按需加载 Blob |
| `qjs-compat` | `rejs_capi` | 是 | 导出全部 QuickJS + `miniblink132`（`weolar`）兼容符号与头文件 |
| `tail-call` | `rejs_vm` | 可选（Nightly） | 基于 Rust `become` 的独立指令尾调用 THREADED 分派 |

预设组合：`default = ["jit", "wasm", "temporal"]`；`full = ["jit", "wasm", "temporal", "intl"]`；`browser = ["jit", "wasm", "temporal", "intl", "qjs-compat"]`。

严格无环依赖规则：
1. `rejs_core` -> `thiserror`, `ihash`, `phf`, `zmij`, `itoa`, `fearless_simd`, `memchr`, `strum`。
2. `rejs_unicode` -> 零运行时外部依赖。
3. `rejs_gc` -> `rejs_core`, `ihash`, `rusty_alloc`, `thiserror`。
4. `rejs_object` -> `rejs_core`, `rejs_unicode`, `rejs_gc`, `ihash`, `memchr`, `fearless_simd`, `thiserror`。
5. `rejs_parse` -> `rejs_core`, `rejs_unicode`, `ihash`, `phf`, `memchr`, `fearless_simd`, `thiserror`。
6. `rejs_bc` -> `rejs_core`, `rejs_parse`, `ihash`, `thiserror`。
7. `rejs_regex` -> `rejs_core`, `rejs_unicode`, `memchr`, `fearless_simd`, `ihash`, `thiserror`。
8. `rejs_vm` -> `rejs_core`, `rejs_unicode`, `rejs_gc`, `rejs_object`, `rejs_parse`, `rejs_bc`, `ihash`, `thiserror`。
9. `rejs_builtin` -> `rejs_core`, `rejs_unicode`, `rejs_gc`, `rejs_object`, `rejs_regex`, `rejs_vm`, `ihash`, `zmij`, `itoa`, `jiff`, `memchr`, `fearless_simd`, `thiserror`。
10. `rejs_jit` -> `rejs_core`, `rejs_bc`, `rejs_object`, `rejs_vm`, `ihash`, `thiserror`。
11. `rejs_wasm` -> `rejs_core`, `rejs_gc`, `rejs_object`, `rejs_vm`, `rejs_builtin`, `wasmtime`（`default-features = false` 仅开启 `cranelift`、`runtime`、`std`，可选 `winch`）, `ihash`, `thiserror`。
12. `rejs_temporal` -> `rejs_core`, `rejs_gc`, `rejs_object`, `rejs_vm`, `rejs_builtin`, `temporal_rs`, `ihash`, `thiserror`。
13. `rejs_intl` -> `rejs_core`, `rejs_gc`, `rejs_object`, `rejs_vm`, `rejs_builtin`, `icu`（ICU4X 2.x 模块化子包）, `ihash`, `thiserror`。
14. `rejs_capi` -> `rejs_core`, `rejs_gc`, `rejs_object`, `rejs_bc`, `rejs_vm`, `rejs_builtin`, 可选 `rejs_jit` / `rejs_wasm` / `rejs_temporal` / `rejs_intl`, `ihash`, `thiserror`。
15. `rejs` -> `rejs_core`, `rejs_bc`, `rejs_vm`, `rejs_builtin`, 可选 `rejs_jit` / `rejs_wasm` / `rejs_temporal` / `rejs_intl`, `thiserror`。
16. `rejs_bench` -> `rejs`（`full`）, `rejs_capi`, 可选对照特性 `bench-quickjs` / `bench-quickjs-ng` / `bench-hermes` / `bench-boa` / `bench-v8`, `ihash`, `sonic-rs`, `thiserror`。

严禁使用 `nom`、`logos`、`pest`、`regex`、`boa_*`、`swc_*`、`oxc_*`、`serde_json`、`cranelift`（用于 JS JIT）、`inkwell`、`unicode-*` 等第三方引擎/解析/JS-JIT 库；WebAssembly、Temporal 与 Intl 仅在独立隔离的 L5 特性包内分别使用业界最高性能的纯 Rust 底座 `wasmtime`、`temporal_rs` 与 `icu`（ICU4X）。

## 四、替换 `miniblink132/quickjs` 的 C ABI 契约设计

`rejs_capi`（构建为 `cdylib` + `staticlib`）同时导出原生极简版本化 C ABI（`include/rejs.h`）与 QuickJS + `miniblink132` 完整兼容层（`include/rejs_qjs_compat.h`，由默认特性 `qjs-compat` 控制）：

1. **移动式 GC 与 QuickJS 引用计数语义的桥接（`CapiHandleTable`）**：
   - 原始值（`i32` / `f64` / `bool` / `null` / `undefined` / `exception`）直接编码为立即数 `JSValue`，零表查询、零内存分配。
   - 跨越 C 边界的堆对象（`JSObject` / `JSString` / `Symbol` / `BigInt`）分配到 `CapiHandleTable` 固定槽位并记录精确 `ref_count`、`obj_id`、`userdata`、`weak_func` 与 `trace_count`。
   - 新生代拷贝或老生代整理时，GC 扫描 `CapiHandleTable` 中 `ref_count > 0` 的活跃槽位作为强根并原地更新转发指针；`ref_count == 0` 且对象不可达时触发两阶段弱回调（`JS_USER_DATA_WEAK_SCAN` -> `JS_USER_DATA_WEAK_FREE`）。
2. **完整覆盖 `miniblink132`（`weolar`）实证扩展接口**：
   - 用户数据与两阶段弱引用：`JS_SetUserdata`、`JS_SetUserdataFromClone`、`JS_GetUserdata`、`JS_GetUserdataByGCObjectHeader`（同时支持 `JSObject` 与 `JSString`）、`JS_MarkUserdataObj`、`JS_MarkUserdataObjByGP`、`JS_MarkTraceCountValue`、`JS_GetTraceCountValue`。
   - Blink DOM 索引/命名属性拦截器：`JS_SetIndexedOrNamePropertyFunction`（`JS_CFUNC_indexer`、`JS_CFUNC_name_property_get`、`JS_CFUNC_name_property_set`、`JS_CFUNC_name_property_query`）与扩展 `JSCFunction` 签名 `(ctx, this_val, argc, argv, userdata, is_constructor)`。
   - 零拷贝外部字符串：`JS_ExternalString`（Latin1/UTF-16）、`JS_GetStringData`、`JS_GetStringSize`、`JS_ContainsOnlyOneByte`。
   - 上下文、对象与执行扩展：`JS_CloneValue`、`JS_DetachGlobalObject`、`JS_GetPropertyImpl`、`JS_SetPropertyInternal2`、`JS_SetPropertyFocus`、`JS_OrOpPropertyFlags`、`JS_SetIsEmptyContext`、`JS_DelConstructor`、`JS_EvalFunctionWithArgs`、`JS_GetConstructorName`、`JS_GetObjId`、`JS_PrintStack`、`JS_GetRefCount`、`JS_IsWhatTypedArray`、`JS_NewTypedArray`、`JS_NewMap`、`JS_IsAsyncFunction`、`JS_IsBytecodeFunction`、`JS_IsPromisePending`、`JS_ExecutePendingJob(..., JSRunJobPendingCb, cb_data)`、`JSMallocFunctions` 中的 `js_malloc_array_buffer` / `js_free_array_buffer` 以及内置 Well-Known Symbol 辅助函数。

## 五、性能评测与语法兼容度双轨验证体系

1. **性能评测（`bench/rejs_bench` + `./skill/bench.md` 流水线）**：
   - 8 大评测维度：`W1` 冷启动与 `.rjsb` 预编译加载、`W2` 微基准（`../git/quickjs/tests/microbench.js` 算术/闭包/属性/数组）、`W3` 经典计算套件（Octane `richards`/`deltablue`/`raytrace`/`nbody`/`splay`/`crypto`）、`W4` 典型 Web 负载（`MiniReact`、大 JSON 解析/序列化、RegExp 多模式）、`W5` GC 分配压力与 P99 停顿、`W6` `rejs_capi` vs QuickJS C-API 跨语言往返、`W7` RSS 与字节码体积、`W8` WebAssembly 计算内核 + 零拷贝线性内存 + JS<->Wasm `TypedFunc` 跨界往返（对比 V8/Bun）。
   - 量化验收红线（以 `bench-quickjs`、`bench-hermes` 同机绑核采集几何平均加速比及 `parity` 一致性指纹为准）：
     - `rejs-interp`（Tier 1 解释器）：综合计算/对象微基准几何平均 **>= 2.5x QuickJS**、**>= 1.2x Hermes**、**>= 5x Boa**；冷启动 **<= QuickJS**；峰值 RSS **<= Hermes**。
     - `rejs-jit`（Tier 2 基线 JIT）：综合计算/循环/OOP 基准几何平均 **>= 6x QuickJS**、**>= 3x Hermes**。
     - `rejs_capi`：JS <-> C DOM 往返基准 **>= 1.5x QuickJS**。
     - `rejs_wasm`：纯计算吞吐对齐 Cranelift 近原生水平（与 V8 TurboFan Wasm 同数量级），线性内存读写与 `ArrayBuffer` 映射零拷贝。
2. **语法与语义兼容度评测（`rejs_compat` + `diff_oracle`）**：
   - 分层 A（Everyday-V8 精简 test262 + WebAssembly JS API）：通过 `bench/rejs_bench/test262-rejs.toml` 排除超出范围的目录（`intl402`、Annex B 边角、不兼容的 `arguments` 映射等），按语言核心、内建对象、异步/Promise、ESM、RegExp、TypedArray/Collection、WebAssembly 统计通过率，发布验收要求 **>= 95.0%**，且单测失败支持回归比对。
   - 分层 B（差分预言机）：同一脚本并行运行 `rejs` 与 QuickJS / V8，自动比对标准输出、返回值与异常类型。
   - 分层 C（真实脚本与 `miniblink132` 冒烟）：验证常见前端脚本库与 Blink 绑定 C++ 宿主用例。

## 六、强制编码与文档红线

1. 严格遵守 [../AGENTS.md](../AGENTS.md)、[../skill/rust.md](../skill/rust.md)、[../skill/bench.md](../skill/bench.md) 与 [../skill/doc.md](../skill/doc.md)：
   - Rust 2024 版（`resolver = "3"`），依赖一律通过 `cargo add` / `cargo add -D` 添加。
   - **禁止英文复数命名**：包名、目录名、文件名、函数名、变量名、结构体字段名均禁英文复数，集合用 `_li` 后缀，枚举集合变体用 `XxxList`（Cargo `tests/`、`features`、`rejs` 与外部 crate 名除外）。
   - 单文件不超过 **800 行**；热路径禁止 `dyn`；单线程引擎包禁止 `Arc`/`Mutex`/`RwLock`/`Atomic*`；全局哈希统一 `ihash`；禁止通配二次导出；所有 `unsafe` 块附英文 `// SAFETY:` 说明；代码注释全部用英文。
2. 每完成一单必须执行 `./sh/clippy.sh` 与 `./test.sh` 全绿后再提交。

## 七、工期与任务索引

详细排期、并行轨道与 `claude` 命令行并发开发流程见 [todo/README.md](todo/README.md)。
