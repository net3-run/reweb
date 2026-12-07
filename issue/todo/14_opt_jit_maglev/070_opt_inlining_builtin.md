# 070 实现 1–4 态函数内联、多帧 FrameState 与高频内建 IR 降级

目标包: `rejs_opt`
目标文件: `crate/rejs_opt/src/{inline.rs,builtin_lower.rs}`
前置依赖: `069`

## 一、背景与动机

在 `Richards`（大量小调度方法调用）、`DeltaBlue`（约束对象 getter/setter 与虚方法分发）及 `EarleyBoyer` 中，函数调用开销占总时间 40%+；如果不内联小函数，后续的类型拆箱（`071`）与逃逸分析/标量替换（`073`）都会在 `Call` 边界被迫中止！本单结合 `Call` 反馈与 `FieldRepr::ConstFunc` 完成 1–4 态内联及内建函数直接 IR 降级。

## 二、核心设计与规范要求

1. **受控函数内联引擎（`inline.rs`）**：
   - 基于 `069` `MirScriptSnapshot` 中记录的 `Call` / `Construct` / 访问器（getter/setter）目标：
     - **单态（1-target）**：发射 `CheckCallee`（或已知 `ConstFunc` + `ValidityCell` 零检查直接内联！），将被调者 CFG-SSA 图直接缝合进调用者基本块；
     - **2–4 态多态内联（Polymorphic Inlining）**：生成小型阶梯分支，把 `DeltaBlue` 等多态虚调用全部内联后合并回 `Phi`。
   - **安全预算控制**：严格限制最大内联深度（如 `MAX_INLINE_DEPTH = 6`）、最大递归层数（1–2 层尾/小自递归展开）与单函数总 SSA 节点预算，防止代码膨胀；被内联节点的 `FrameState` **链式挂接父帧 `FrameStateId`**（支持多层内联精准还原堆栈！）。
2. **高频内建零调用降级（`builtin_lower.rs`）**：
   - 根据 `RealmIntrinsic` + `ValidityCell` 识别并将下列热内建直接降级为单条机器级 IR 节点（彻底省去原生调用帧建立）：
     - `Math.{abs,floor,ceil,round,trunc,sqrt,sin,cos,min,max,imul,clz32,fround,f16round}`
     - `Array.prototype.{push,pop}`（仅 `Packed*` 且容量充足内联写，越界再掉头扩容）
     - `String.prototype.{charCodeAt,codePointAt,length}`
     - `Object.is`、`Array.isArray` 与 `TypedArray` 视图索引读写。

## 三、相对参考路径

- `./crate/rejs_opt/src/`
- `./skill/rust.md`
- `../git/v8/src/maglev/maglev-inlining.cc`（内联决策与预算）
- `../git/v8/src/maglev/maglev-inlining.h`（内联器接口）
- `../git/v8/src/maglev/maglev-graph-builder.cc`（`TryBuildInlineCall`/`BuildCallKnownJSFunction`：单态/多态内联与内联帧状态）
- `../git/v8/src/maglev/maglev-interpreter-frame-state.h`（内联帧状态链）
- `../git/v8/src/maglev/maglev-ir.h`（`CheckValue`/`CallKnownJSFunction` 等内建降级节点）
- `../git/v8/src/compiler/js-call-reducer.cc`（TurboFan 的内建降级：`Math.*`/`Array.prototype.push`/`String.prototype.charCodeAt`/`Object.is`）
- `../git/v8/src/compiler/js-inlining.cc`（TurboFan 内联与帧状态链）
- `../git/v8/src/compiler/js-inlining-heuristic.cc`（内联启发式与预算）
- `../git/v8/src/execution/protectors.cc`（Protector 依赖：内建降级前的守卫来源）
- `../git/firefox/js/src/jit/{TrialInlining.cpp,InlinableNatives.cpp}`（Warp 内联：`TrialInlining::retrieveNextSingleton` 的单例目标选择与 `InlinableNatives` 内建折叠表；旧文档常见的 `Inlining.*`/`MCallOptimize.cpp` 在当前主干已不存在）

## 四、验收标准与执行命令

1. 单元测试校验：嵌套 4 层函数调用与多态 3 子类方法分发内联后正确合成多级 `FrameState` 链；任意子帧守卫触发 Deopt 能逐层正确恢复全部父帧寄存器与返回值；`Math.imul`/`sqrt`/`String.charCodeAt` 成功消除调用节点。
2. `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
