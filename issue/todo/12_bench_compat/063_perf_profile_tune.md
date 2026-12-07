# 063 采集 Profile 与汇编剖析，完成关键路径调优直至超越 QuickJS 与 Hermes

目标包: `rejs_vm`, `rejs_gc`, `rejs_object`, `rejs_jit`, `rejs_wasm`, `rejs_bench`
目标文件: 视剖析热点定位修改对应核心模块
前置依赖: `045`, `050`, `054`, `058`, `060`

## 一、背景与动机

纸面架构优秀不代表机器码无瓶颈。必须运行真实 8 大基准套件，结合 `./sh/profile.sh`（采样火焰图、缓存缺失与汇编指令级剖析）逐一攻克热点，确保最终实机测试数据硬性达成我们在 [../../index.md](../../index.md) 立下的全部超越指标。

## 二、核心设计与规范要求

1. **采集与剖析流程**：
   - 执行 `./bench/rejs_bench/bench/bench.js --local` 收集首轮基线对比报告（`rejs-interp` / `rejs-jit` vs `quickjs` / `quickjs-ng` / `hermes` / `boa`）。
   - 对落后或未达标项运行 `./sh/profile.sh` 或 `cargo flamegraph` / `perf` / `sample` 检查以下关键热点：
     - 寄存器分派循环是否发生寄存器溢出或多余栈读写、`become` 尾调用是否正确消除帧序言；
     - `Value` NaN-boxing 拆箱/装箱与 `i32` 溢出快路径指令数；
     - 4-Way PIC 命中率与 `Shape` 转移查找、原型 epoch 检查；
     - 新生代 Bump 分配内联情况及 Minor GC 卡片扫描耗时；
     - `JSON.parse` Shape 预测缓存命中率与字符串 SIMD `memchr` 阈值；
     - `rejs_capi` `CapiHandleTable` 查询开销与热点 `TypedFunc` Wasm 跳板开销。
2. **硬性量化验收红线（必须全部达标方可结单）**：
   - `rejs-interp`（Tier 1 解释器）：`W2`+`W3` 几何平均 **>= 2.5x QuickJS**、**>= 1.2x Hermes**、**>= 5x Boa**；`W1` 冷启动 **<= QuickJS**；`W7` 峰值 RSS **<= Hermes**。
   - `rejs-jit`（Tier 2 基线 JIT）：`W2`+`W3` 几何平均 **>= 6x QuickJS**、**>= 3x Hermes**。
   - `rejs_capi`（`W6`）：JS <-> C DOM 往返 **>= 1.5x QuickJS**。
   - `rejs_wasm`（`W8`）：计算内核接近 Cranelift 原生水平，`Memory.buffer` 零拷贝读写无退化。

## 三、相对参考路径

- `./bench/rejs_bench/`
- `./skill/bench.md`
- `./skill/rust.md`
- `./issue/index.md`

## 四、验收标准与执行命令

1. 运行 `./bench/rejs_bench/bench/bench.js --local` 输出全部 8 大基准实测 JSON，校验 `parity` 全绿且上述 4 条几何平均与内存指标 100% 达标。
2. 所有修改完成后运行 `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
