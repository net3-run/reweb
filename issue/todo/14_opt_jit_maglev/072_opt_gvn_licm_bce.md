# 072 实现支配树、GVN 守卫消除、LICM 与边界检查消除（BCE）

目标包: `rejs_opt`
目标文件: `crate/rejs_opt/src/{dom.rs,gvn.rs,licm.rs,bce.rs}`
前置依赖: `071`

## 一、背景与动机

即便是特化拆箱后的 SSA IR，在循环体内仍遍布冗余的 `CheckShape`、`CheckValidityCell`、原型链加载、`TypedArray` 数据基址与长度重复加载以及 `arr[i]` 数组边界检查。在 `NavierStokes`、`Mandreel` 与 `zlib`（arm64 V8 **107,389**）等计算与数组基准中，消除这些冗余守卫与循环不变访存是把吞吐翻 3x–5x 直追 V8 的关键 Pass。

## 二、核心设计与规范要求

1. **支配树与自然循环识别（`dom.rs`）**：计算稀疏支配树（Lengauer-Tarjan 或 Cooper-Harvey-Kennedy 快速迭代法）、支配边界与可规约自然循环（Preheader、Header、Latch、Loop-Carried Side Effects 汇总）。
2. **GVN（全局值编号 + 守卫折叠，`gvn.rs`）**：
   - 对纯操作与幂等类型/形状守卫（`CheckShape`、`CheckI32`、`CheckBounds`、`LoadField` 在无内存 Alias 写破坏期间）执行支配序值编号消除同块及跨支配块冗余检查（如连读 `p.x + p.y + p.z` 仅保留**首条 `CheckShape(p)`**！）。
3. **LICM（循环不变量外提，`licm.rs`）**：
   - 将受循环内 Side-Effect 追踪证明不被改写的不变加载与守卫（对象常量属性、`CheckShape`、全局/闭包不变读取、以及未调用用户回调循环内不变 **`ElemStore`/`TypedArray` 基址指针与长度**）整体外提至 Loop Preheader！
4. **感应变量识别与边界检查消除 BCE（`bce.rs`）**：
   - 识别标准循环感应变量 `i` 的线性上下界（`0 <= i < limit`）：
     - 若在 Preheader 内一次证明 `limit <= arr.length`（或通过 `CheckBounds(limit - 1, arr.length)` 合并边界检查），**彻底消除循环内部每次 `arr[i]` 与 `typedArr[i]` 的越界比较分支**；配合不变量已证明的 `!is_detached()`（若循环内部不调用未知 JS 函数），使数组/TypedArray 读写彻底变成裸基址+变址一条机器指令！

## 三、相对参考路径

- `./crate/rejs_opt/src/`
- `./skill/rust.md`
- `../git/v8/src/maglev/maglev-graph-optimizer.cc`（基于已知节点态的加载/守卫去重）
- `../git/v8/src/maglev/maglev-known-node-aspects.cc`（可用表达式与加载缓存）
- `../git/v8/src/maglev/maglev-post-hoc-optimizations-processors.h`（后置优化图处理器：死节点清扫等）
- `../git/v8/src/maglev/maglev-graph-processor.h`（按块前向/后向遍历的 Pass 框架）
- `../git/v8/src/compiler/loop-analysis.cc`（循环分析：自然循环发现与归纳变量）
- `../git/v8/src/compiler/loop-variable-optimizer.cc`（归纳变量界约束与类型收窄）
- `../git/v8/src/compiler/value-numbering-reducer.cc`（全局值编号）
- `../git/v8/src/compiler/redundancy-elimination.cc`（检查冗余消除：`CheckMaps`/`CheckBounds` 的支配去重）
- `../git/v8/src/compiler/load-elimination.cc`（加载消除与别名分析状态）
- `../git/v8/src/compiler/js-native-context-specialization.cc`（元素访问降级：长度加载 + 边界检查的发射位置 = BCE 前的形态）
- `../git/v8/src/compiler/access-builder.h`（数组/类型化数组的长度与基址字段访问描述）
- `../git/v8/src/compiler/simplified-operator.cc`（`CheckBounds`/`CheckedUint32Bounds` 等简化算子）
- `../git/firefox/js/src/jit/{LICM.cpp,ValueNumbering.cpp,RangeAnalysis.cpp}`（循环不变量外提、值编号与基于区间分析的循环边界检查消除；当前主干没有独立的 `BoundsCheckElimination.cpp`，BCE 并入 `RangeAnalysis.cpp`）

## 四、验收标准与执行命令

1. IR 层验证单元测试：`for (let i = 0; i < arr.length; i++) sum += arr[i]` 在 Preheader 后循环体内部 **0 条 `CheckShape`、0 条 `CheckBounds`、0 条 `ElemStore` 基址重加载**；`p.x * p.x + p.y * p.y` 仅有 1 条 `CheckShape(p)`；循环内包含可触发副作用回调 `fn()` 时保守阻断危险不变量外提（严格保语义安全）。
2. `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
