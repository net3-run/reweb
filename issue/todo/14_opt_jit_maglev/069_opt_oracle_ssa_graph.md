# 069 实现 WarpOracle 冻结反馈、ValidityCell 订阅与 CFG-SSA 图构建

目标包: `rejs_opt`
目标文件: `crate/rejs_opt/src/{lib.rs,oracle.rs,ir.rs,builder.rs}`
前置依赖: `046`, `067`

## 一、背景与动机

基线 JIT 无法做跨指令寄存器留驻与投机去优化，与 V8 差距高达 5x–15x。借鉴 Mozilla SpiderMonkey **`WarpOracle -> WarpBuilder`** 与 V8 **`Maglev`** 架构：编译器主体绝不直接读取易变的运行时堆结构，而是先由 `Oracle` 离线采集并冻结不可变的 `FeedbackSnapshot` 与所依赖的 `ValidityCell` 清单，随后单遍从 `rejs_bc` 构造紧凑索引化的 CFG-SSA 中间表示，每个可能投机失败的节点显式携带可还原解释器现场的 `FrameState`。

## 二、核心设计与规范要求

1. **不可变反馈镜像采集（`oracle.rs`）**：
   - 遍历热函数字节码及 `067` `FeedbackVector`，冻结生成只读 `MirScriptSnapshot`：包含算术/比较反馈类型、单/多态 `Call` 目标列表与源码、`GetById`/`PutById` 观测 `ShapeId` + `FieldRepr`（`Smi`/`F64`/`Tagged`/`ConstFunc`）+ 原型持有者、以及需要向 **`ValidityCell`** 注册的 **Deopt 依赖清单（Dependencies）**（如 `ValidityCell` 有效性、`NoElementsProtector`、`GlobalLexicalEpoch`）。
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
- `../git/firefox/js/src/jit/{WarpOracle.h,WarpBuilder.h,MIR.h}`

## 四、验收标准与执行命令

1. 编译期校验 `size_of::<SsaOp>() <= 24`；单元测试验证循环分支合并点 `Phi` 正确性与全部投机节点均具备有效 `FrameState` 且通过静态 SSA 支配检验器（定义必支配所有使用）。
2. `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
