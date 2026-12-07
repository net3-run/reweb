# 060 实现 8 大性能基准负载套件（启动/微基准/Octane/JSON/RegExp/GC/C-API/Wasm）

目标包: `rejs_bench`
目标文件: `bench/rejs_bench/bench/main.rs`, `bench/rejs_bench/src/workload/{mod.rs,w1_startup.rs,w2_micro.rs,w3_octane.rs,w4_web_json_regex.rs,w5_gc.rs,w6_capi.rs,w7_footprint.rs,w8_wasm_temporal.rs}`
前置依赖: `059`

## 一、背景与动机

微基准（如单纯 `fib`）容易掩盖内存分配、IC 失效、GC 停顿和 C ABI 跨界开销；只测真实大应用又难以定位具体组件差距。本单设计完整覆盖 8 大真实与合成工作负载的 `[[bench]]`（`harness = false`），作为调优（`063`）与对外评测报告（`062`）的唯一权威数据底座。

## 二、核心设计与规范要求

1. **8 大负载分类（统一输出结构化 JSON，含吞吐 `ops/s`、延迟 `ms`、RSS 与 `parity`）**：
   - `W1 启动与预编译加载`：冷创建 Runtime+Realm（100 次）、解析编译 1 MB 脚本文本耗时、以及直接加载预编译 `.rjsb` vs QuickJS 字节码 vs Hermes HBC 首帧耗时。
   - `W2 微基准`：移植并适配 `../git/quickjs/tests/microbench.js`（整数循环、浮点计算、字符串拼接与搜索、数组遍历排序、闭包调用、属性读写）。
   - `W3 经典计算与 OOP`：移植 `../git/hermes/benchmarks/octane/` 中的核心代表项（`richards`、`deltablue`、`raytrace`、`nbody`、`splay`、`crypto`）重点压测 4-Way PIC 与 Elements Kind。
   - `W4 典型 Web 载荷`：`MiniReact`（参考 `../git/hermes/benchmarks/MiniReact/`）组件树渲染、1 MB/10 MB 真实结构化 JSON `parse`/`stringify`、以及多模式 `RegExp` 文本切分（含病理正则线性度检查）。
   - `W5 GC 吞吐与停顿`：高频短命对象分配率（测试 Bump-Pointer 新生代）与带大老生代图存活下的 P50/P99/Max GC 停顿微秒数。
   - `W6 C ABI 跨界往返（miniblink132 模拟）`：`rejs_capi` vs QuickJS C API——百万次 DOM 模拟属性读取（带 `ExoticInterceptor`）、JS 回调 `JSCFunction` 传入 `userdata`、`JS_ExternalString` 传递与 `TypedArray` 视图创建。
   - `W7 内存与二进制体积`：空上下文 RSS、执行 Octane 峰值 RSS、`.rjsb` 包体积 vs QuickJS 序列化体积 vs Hermes HBC 体积。
   - `W8 WebAssembly 与 Temporal`：Wasm 矩阵/压缩/SIMD128 内核执行耗时、JS<->Wasm `TypedFunc` 百万次调用与零拷贝 `Memory.buffer` 操作（对比 V8）；以及 `Temporal` 日期运算与 `JSON.stringify` 吞吐。

## 三、相对参考路径

- `./bench/rejs_bench/`
- `./skill/bench.md`
- `../git/quickjs/tests/microbench.js`
- `../git/hermes/benchmarks/`

## 四、验收标准与执行命令

1. 运行 `cargo bench -p rejs_bench -- --list` 正常列出全部 8 类场景；运行单场景抽样 `-- --filter w2_micro --json` 输出合法 JSON 与正确 `parity` 指纹。
2. `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
