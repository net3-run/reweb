# 069 实现 WarpOracle 冻结反馈、ValidityCell 订阅与 CFG-SSA 图构建

目标包: `rejs_opt`
目标文件: `crate/rejs_opt/src/{lib.rs,oracle.rs,ir.rs,builder.rs}`
前置依赖: `046`, `067`

## 一、背景与动机

基线 JIT 无法做跨指令寄存器留驻与投机去优化，与 V8 差距高达 5x–15x。借鉴 Mozilla SpiderMonkey **`WarpOracle -> WarpBuilder`** 与 V8 **`Maglev`** 架构：编译器主体绝不直接读取易变的运行时堆结构，而是先由 `Oracle` 离线采集并冻结不可变的 `FeedbackSnapshot` 与所依赖的 `ValidityCell` 清单，随后单遍从 `rejs_bc` 构造紧凑索引化的 CFG-SSA 中间表示，每个可能投机失败的节点显式携带可还原解释器现场的 `FrameState`。

## 二、核心设计与规范要求

1. **不可变反馈镜像采集（`oracle.rs`）**：
   - 遍历热函数字节码及 `067` `FeedbackVector`，冻结生成只读 `MirScriptSnapshot`：包含算术/比较反馈类型、单/多态 `Call` 目标列表与源码、`GetById`/`PutById` 观测 `ShapeId` + `FieldRepr`（`Smi`/`F64`/`Tagged`/`ConstFunc`）+ 原型持有者、以及需要向 **`ValidityCell`** 注册的 **Deopt 依赖清单（`DepList`，禁用复数标识符 `Dependencies`）**（如 `ValidityCell` 有效性、`NoElementsProtector`、`GlobalLexicalEpoch`）。
2. **紧凑扁平 CFG-SSA IR（`ir.rs`, `const { assert!(size_of::<SsaOp>() <= 24) }`）**：
   - 使用 32-bit 索引 (`NodeId(u32)` / `BlockId(u32)`) 存放于 Arena `Vec`（零碎片堆分配！），定义：
     - 控制流：`Jump`, `BranchIf`, `SwitchDense`, `Phi`, `Return`, `Throw`, `DeoptIf(Cond, DeoptReason, FrameStateId)`。
     - 投机守卫：`CheckI32`, `CheckF64`, `CheckShape`, `CheckValidityCell`, `CheckElemKind`, `CheckBounds`, `CheckNotDetached`。
     - 未装箱与通用值节点：区分语义明确的类型标签（`Tagged` / `Int32` / `Uint32` / `Float64` / `Bool` / `Ptr`）与 Side-Effect 标记。
3. **单遍字节码 -> CFG-SSA 翻译（`builder.rs`）**：
   - 基于抽象解释环境逐基本块构建 SSA，在分支合并点精确插入稀疏 `Phi` 节点，并在每个调用、分配及投机守卫节点挂接紧致的差分编码 **`FrameState`（`code_id`, `pc`, `env_reg`, 活跃虚拟寄存器 -> `NodeId` 映射）**，为后续内联（`070`）与 Side-Exit 去优化（`076`）打下完备基石。

## 三、相对参考路径

- `./crate/rejs_opt/src/`
- `./skill/rust.md`
- `../git/v8/src/maglev/maglev-compiler.cc`（`MaglevCompiler::Compile`：图构建 -> 优化 -> 寄存器分配 -> 代码生成的阶段序列）
- `../git/v8/src/maglev/maglev-compilation-info.h`（编译信息：编译单元/原子模式/依赖收集）
- `../git/v8/src/maglev/maglev-compilation-unit.h`（编译单元：内联帧的函数与反馈向量引用）
- `../git/v8/src/maglev/maglev-graph-builder.cc`（`MaglevGraphBuilder`：单遍字节码 -> 图与分支合流）
- `../git/v8/src/maglev/maglev-graph-builder.h`（图构建器接口与归约扩展点）
- `../git/v8/src/maglev/maglev-interpreter-frame-state.cc`（合流点帧状态、Phi 创建与捕获帧状态）
- `../git/v8/src/maglev/maglev-interpreter-frame-state.h`（`InterpreterFrameState`/已知节点态/`DeoptFrame` 层次）
- `../git/v8/src/maglev/maglev-ir.h`（IR 节点定义：`NodeBase` 位域、`CheckMaps`/`Deopt`/`Phi` 及各类值节点）
- `../git/v8/src/maglev/maglev-ir.cc`（节点属性/输入输出/值表示与类型计算）
- `../git/v8/src/maglev/maglev-graph.h`（`Graph`：基本块列表与块内节点链）
- `../git/v8/src/maglev/maglev-graph-verifier.h`（输入类型与图不变量的静态校验）
- `../git/v8/src/maglev/maglev-node-type.h`（类型格：Smi/Int32/Number/HeapObject...）
- `../git/v8/src/maglev/maglev-known-node-aspects.h`（已知映射/类型与已加载属性缓存）
- `../git/v8/src/compiler/js-heap-broker.cc`（为编译器冻结堆数据的只读镜像 = 对照 `MirScriptSnapshot`）
- `../git/v8/src/compiler/heap-refs.h`（brokered 引用类型）
- `../git/v8/src/compiler/compilation-dependencies.cc`（编译依赖登记与安装时校验 = 对照 Deopt 依赖清单）
- `../git/v8/src/objects/dependent-code.cc`（依赖失效时标记优化代码去优化 `MarkCodeForDeoptimization`）
- `../git/v8/src/maglev/maglev-graph-printer.cc`（图打印器：调试与快照测试的输出基础）
- `../git/firefox/js/src/jit/{WarpOracle.h,WarpBuilder.h,MIR.h}`

## 四、验收标准与执行命令

1. 编译期校验 `size_of::<SsaOp>() <= 24`；单元测试验证循环分支合并点 `Phi` 正确性与全部投机节点均具备有效 `FrameState` 且通过静态 SSA 支配检验器（定义必支配所有使用）。
2. `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
