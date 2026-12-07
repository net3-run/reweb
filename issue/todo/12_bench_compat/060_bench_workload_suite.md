# 060 实现 8 大性能基准负载、原生 C ABI W6 与隔离 RSS/体积预算

目标包: `rejs_bench`
目标文件: `bench/rejs_bench/bench/main.rs`, `bench/rejs_bench/fixture/`, `bench/rejs_bench/src/workload/{mod.rs,w1_startup.rs,w2_micro.rs,w3_octane.rs,w4_web_json_regex.rs,w5_gc.rs,w6_capi.rs,w7_footprint.rs,w8_wasm_temporal.rs}`
前置依赖: `043`, `059`

## 一、背景与动机

针对原 `060` 存在的三处设计误差：① `W6` 仍沿用已废弃的 `JSCFunction`/`JS_ExternalString`；② `W7` 在单进程内顺序调各引擎测量 `ru_maxrss` 会因高水位单调不减而完全失真，且缺少嵌入式至关重要的剥离（stripped）产物二进制体积预算；③ Octane 的 `nbody` 夹具路径原先误写在 `octane` 子目录下（真实路径为 `../git/hermes/benchmarks/nbody/`），且随机生成 JSON 会导致跨机 `parity` 不一致。

## 二、核心设计与规范要求

1. **8 大负载套件（输出 JSON 含 `ops/s`、延迟、`ru_maxrss` 与 `parity`）**：
   - `W1 启动与预烘焙快照`：冷创建 100 个 Runtime+Realm（`snapshot` vs `wasm`/`temporal`/`intl` 惰性 `OnceCell`）、编译 1 MB 脚本、直接 `mmap` `.rjsb` 首帧耗时。
   - `W2 微基准`：适配 `../git/quickjs/tests/microbench.js`。
   - `W3 经典 OOP 与物理数值`：Octane（`richards`/`deltablue`/`raytrace`/`splay`/`crypto`）及 `../git/hermes/benchmarks/nbody/`（修正路径！）。
   - `W4 典型 Web 载荷`：`MiniReact`（`../git/hermes/benchmarks/MiniReact/`）、入库确定性 1 MB/10 MB JSON 夹具 **`bench/rejs_bench/fixture/`**（保证跨机 `parityAssert` 一致）与多模式正则。
   - `W5 GC 吞吐与停顿`：高频短命分配与高老生代存活场景下的 P50/P99/Max 停顿微秒统计。
   - **`W6 纯原生 include/rejs.h C ABI 跨界往返`**（全面取代旧 QuickJS 符号）：`rejs_capi`（`RejsHandleScope` + `RejsVal` + 7 钩子 `RejsInterceptor` + `rejs_str_new_external_*` + `rejs_ta_view` + `REJS_WEAK_SCAN`）正面对标 QuickJS C API 百万次 DOM 读写，量化零 `Dup/Free` 栈式句柄收益。
   - **`W7 独立子进程 RSS 与剥离二进制体积预算`**：为每个引擎/负载**拉起独立隔离短命子进程**精确采集洁净峰值 RSS（`ru_maxrss`/`VmHWM`）；并自动化检测 release stripped 静态/可执行产物大小门槛：
     - `--no-default-features`（纯解释器）：**`<= 1.5 MiB`**
     - `--no-default-features --features snapshot`（iOS 最佳无 JIT 构型）：**`<= 1.8 MiB`**
     - `+jit`：**`<= 2.3 MiB`**；`+jit,opt-jit`：**`<= 3.3 MiB`**；同步记录 `wasm`（Cranelift vs `wasm-winch`）、`temporal`、`intl-compiled-data` vs `intl-external-data` 增量体积。
   - `W8 WebAssembly 与 Temporal/Intl`：Wasm 矩阵/SIMD/`TypedFunc`、`Memory.buffer` 零拷贝及 Temporal/Intl 吞吐。

## 三、相对参考路径

- `./bench/rejs_bench/`
- `./skill/bench.md`
- `../git/v8/test/benchmarks/cpp/benchmark-main.cc`（基准驱动：计时循环与统计输出）
- `../git/v8/src/base/platform/time.cc`（高精度计时与线程 CPU 时间获取）
- `../git/v8/src/heap/heap.cc`（堆统计口径：对照 RSS 与停顿统计字段）
- `../git/v8/src/heap/gc-tracer.cc`（GC 追踪：停顿分位数与吞吐统计的采集口径）
- `../git/quickjs/tests/microbench.js`
- `../git/hermes/benchmarks/`

## 四、验收标准与执行命令

1. 运行 `cargo bench -p rejs_bench -- --list` 列出全部 8 组场景；抽跑 `w2_micro`/`w6_capi`/`w7_footprint` 输出合法 JSON 与子进程洁净 RSS + 体积报表。
2. `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
