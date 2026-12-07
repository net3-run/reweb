# 067 实现统一 FeedbackVector、线性 CacheIR 与 TieringBudget

目标包: `rejs_vm`
目标文件: `crate/rejs_vm/src/{feedback.rs,cache_ir.rs,tiering.rs}`
前置依赖: `020`

## 一、背景与动机

仅靠属性 4-Way PIC 无法支撑 V8 Maglev / SpiderMonkey Warp 级别的中层优化 JIT：优化器需要知道**哪些算术指令始终只遇过 `I32`/`F64`、哪些 `Call` 站点单态调用了哪个具体函数目标、哪些 `GetByVal`/`PutByVal` 遇到过越界或空洞，以及新对象/数组分配点通常膨胀到多少容量**。借鉴 Firefox SpiderMonkey `CacheIR -> WarpOracle` 设计，我们在 `rejs_vm` 中用一套紧凑共享的 `FeedbackVector` + 线性 `CacheIR` 操作同时驱动解释器收集、Tier-2 `rejs_jit` 桩与 Tier-3 `rejs_opt` 优化编译器！

## 二、核心设计与规范要求

1. **每函数紧凑 `FeedbackVector`（`feedback.rs`）**：
   - 在热函数升入 `Owned` 时随 `015` 编译期 `FeedbackLayout` 惰性分配固定长度 `Box<[FeedbackSlot]>`：
     - **`BinOp`/`UnaryOp`/`CmpOp` 反馈格**：单字节状态 `None -> I32 -> I32TruncF64 -> F64 -> Str -> Any`（单调上移，供 `rejs_opt` 安全拆箱消除类型检查！）。
     - **`Call`/`Construct` 反馈**：记录调用总次数 `invocation_count`、单态/4 态观察到的目标 `JsFunc` 弱引用与预期参数计数（供 `rejs_opt` 内联调用与 `ConstFunc` 折叠！）。
     - **`KeyedElem`（`GetByVal`/`PutByVal`）反馈**：记录观察到的接收者 `ShapeId`/`ElemKind`、是否出现过空洞或越界 `seen_oob`/`seen_hole`（未曾越界则允许 `rejs_opt` 激进做 BCE）。
     - **`AllocSite` 反馈**：记录 `[]` / `new Array` / `new Foo()` 创建点的历史 `ElemKind` 与稳定大小（避免运行时二次扩容升降级）。
2. **紧凑共享 `CacheIR` 操作编码（`cache_ir.rs`）**：
   - 定义紧致线形 `CacheOp` 序列（`GuardShape`、`GuardValidityCell`、`GuardIsInt32`、`LoadFixedSlot`、`LoadOverflowSlot`、`LoadUnboxedF64Field`、`CallScriptedTarget` 等），让 Tier-2 与 Tier-3 共享同一套语义真相源。
3. **`TieringBudget` 状态机（`tiering.rs`）**：
   - 统一调控函数粒度升级阶梯：`Interpreter (Cold) -> Owned+Quickened (Warm) -> Tier2 Baseline (rejs_jit) -> Tier3 Opt-SSA (rejs_opt)`，支持运行时参数/CLI 开关（`--no-jit` / `--no-opt-jit`）即时封顶等级，并在热函数长期稳定态阻止无效重编译风暴。

## 三、相对参考路径

- `./crate/rejs_vm/src/`
- `./skill/rust.md`
- `../git/v8/src/objects/feedback-vector.h`（`FeedbackVector`/`FeedbackMetadata`/`FeedbackSlotKind`：各类反馈格布局）
- `../git/v8/src/objects/feedback-vector.cc`（反馈向量分配与更新）
- `../git/v8/src/objects/feedback-vector-inl.h`（反馈格内联读写）
- `../git/v8/src/objects/feedback-cell.h`（`FeedbackCell`：函数到反馈向量的间接单元与中断预算）
- `../git/v8/src/objects/allocation-site.h`（`AllocationSite`：分配点的 ElementsKind 反馈与嵌套点）
- `../git/v8/src/objects/literal-objects.cc`（字面量 boilerplate 与分配点更新）
- `../git/v8/src/interpreter/interpreter-generator.cc`（调用反馈与二元运算反馈的采集）
- `../git/v8/src/ic/binary-op-assembler.cc`（二元/比较运算反馈状态迁移）
- `../git/v8/src/ic/ic.cc`（IC 状态迁移与反馈格写入）
- `../git/v8/src/execution/tiering-manager.cc`（`TieringManager`：预算扣减与分层编译请求）
- `../git/v8/src/execution/tiering-manager.h`（分层状态与预算口径定义）
- `../git/v8/src/objects/js-function.h`（`JSFunction` 的反馈单元晋升为完整反馈向量的时机）
- `../git/v8/src/ic/handler-configuration.h`（IC 处理器的线性位编码 = 对照 `CacheOp` 序列）
- `../git/v8/src/compiler/processed-feedback.h`（供优化编译器消费的只读反馈视图）
- `../git/firefox/js/src/jit/{CacheIR.h,CacheIRCompiler.h,WarpOracle.h}`

## 四、验收标准与执行命令

1. 单元测试验证：循环调用与多态运算下 `FeedbackVector` 状态单调迁移（`I32 -> F64 -> Any`）与 `Call` 目标精确捕获、`TieringBudget` 按阶梯准确升档与 OSR 计数重置。
2. `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
