# 073 实现过程内逃逸分析、标量替换与虚拟对象物化描述

目标包: `rejs_opt`
目标文件: `crate/rejs_opt/src/{escape.rs,scalar_replace.rs}`
前置依赖: `071`, `072`

## 一、背景与动机

面向对象物理引擎和算法基准（Octane **`RayTrace`** V8 **113,958**、**`Box2D`** V8 **110,718**、**`DeltaBlue`** V8 **101,928**、**`EarleyBoyer`** V8 **80,427**）与日常 `for (const x of arr)` 在内层循环高频构造短命临时对象（如 `new Vector(x, y, z)`、临时中间数组、迭代器 `{ value, done }`、短命闭合 `Env`），然后立刻读取其字段并在当轮迭代结束前丢弃。本单在内联（`070`）之后执行**流敏感逃逸分析与标量替换（Allocation Sinking）**，彻底消除未逃逸临时对象的堆分配与 GC 压力，直接将其字段提升进 SSA 物理寄存器！

## 二、核心设计与规范要求

1. **流敏感过程内逃逸分析（`escape.rs`）**：
   - 追踪函数（及内联展开后子树）中所有新建对象指令：`NewObj`、`NewArrLit`、内联构造函数返回的实例、`CreateIterResult`、`CreateEnv` 闭包槽。
   - 仅当指针未逃逸（未写入全局变量/未逃逸数组或逃逸对象字段、未作为非内联函数实参传入未知调用、未随 `return`/`throw` 抛出）时标记为 **`LocalUnescaped`**（并支持沿不同冷分支实现部分逃逸下沉 **Allocation Sinking**：仅在真正走向冷逃逸路径上才发射物化分配）。
2. **标量替换与虚拟对象 `FrameState` 描述（`scalar_replace.rs`）**：
   - 完全删除 `LocalUnescaped` 对象的堆分配指令；
   - 将其全部已知偏移/内联字段或定长元素数组转换为独立 SSA 虚拟值（`Field[0] -> NodeId`, `Field[1] -> NodeId`，且与 `071` 联合直接保留未装箱 **`Int32` / `Float64` 硬件寄存器！**），用局部数据流改写全部对应字段 `LoadField`/`StoreField`。
   - **Deopt 零缺陷按需物化（`VirtualObjectDesc`）**：当跨越任意含活跃虚拟对象的 `DeoptIf`/安全点时，在其 `FrameState` 中记录紧凑 `VirtualObjectDesc { shape_id, len, field_node_li }`——热路径 **零分配零开销**；一旦罕见 Side-Exit Deopt 真实发生，才由 `076` Deopt 恢复器现场分配真实 `JsObj`/`JsArray` 并填入所有字段后退回解释器继续执行！

## 三、相对参考路径

- `./crate/rejs_opt/src/`
- `./skill/rust.md`
- `../git/v8/src/maglev/turbolev-escape-analysis.cc`（逃逸分析：对象逃逸判定与标量替换）
- `../git/v8/src/maglev/turbolev-escape-analysis.h`（逃逸分析 Pass 接口）
- `../git/v8/src/maglev/maglev-ir.h`（`VirtualObject`/`InlinedAllocation`/`AllocationBlock`：虚拟对象与分配块）
- `../git/v8/src/maglev/maglev-graph-builder.cc`（`BuildInlinedAllocation`：虚拟对象创建与分配合并）
- `../git/v8/src/maglev/maglev-post-hoc-optimizations-processors.h`（无逃逸分配的消除）
- `../git/v8/src/deoptimizer/translated-state.cc`（去优化时物化捕获对象与嵌套对象图）
- `../git/v8/src/deoptimizer/translated-state.h`（翻译帧与翻译值结构）
- `../git/v8/src/deoptimizer/frame-translation-builder.cc`（帧状态翻译流：捕获对象的编码）
- `../git/v8/src/deoptimizer/translation-opcode.h`（翻译操作码表）
- `../git/v8/src/deoptimizer/materialized-object-store.cc`（物化对象的存储与复用）
- `../git/v8/src/compiler/escape-analysis.cc`（TurboFan 逃逸分析）
- `../git/v8/src/compiler/escape-analysis-reducer.cc`（TurboFan 标量替换归约器）
- `../git/v8/src/compiler/js-create-lowering.cc`（对象创建降级与折叠分配）
- `../git/firefox/js/src/jit/ScalarReplacement.cpp`

## 四、验收标准与执行命令

1. 单元测试验证：`new Vec3(a, b, c).dot(new Vec3(d, e, f))` 内联+逃逸分析+标量替换后，热循环内 **堆分配计数（Nursery alloc）严格等于 `0`**，且全部运算降级为裸 `f64` 寄存器指令。
2. 专门构造在持有 `VirtualObjectDesc` 中途突然触发 `DeoptIf`（如循环第 500 轮第 1 次传入非数字/修改原型）的用例，验证物化还原对象字段、`instanceof`/原型与返回值 100% 精确无误（叠加 `gc-stress` 压测全绿）。
3. `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
