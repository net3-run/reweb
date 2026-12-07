# 071 实现类型特化、全链路 i32/f64 拆箱、值域分析与密集跳转表

目标包: `rejs_opt`
目标文件: `crate/rejs_opt/src/{specialize.rs,unbox.rs,range.rs,switch_opt.rs}`
前置依赖: `069`, `070`

## 一、背景与动机

基线 JIT 每条算术都要经历“拆箱 -> 运算 -> 溢出检查 -> 装盒 -> 写回内存”，而 V8 Maglev 在进入热循环时一次性完成入口参数拆箱，整个循环体内全部运算使用原生 **未装箱 `i32`/`u32`/`f64` 与硬件 `Phi`**（零 NaN-box 掩码、零装盒分配！）。此外 **`Gameboy`**（arm64 V8 **118,180**）大量依赖大型 `switch (opcode)` 调度，密集跳转表优化直接决定高分上限。

## 二、核心设计与规范要求

1. **投机类型狭义特化与表达式重塑（`specialize.rs`）**：
   - 消费 `BinOp`/`CmpOp` 反馈与属性 `FieldRepr`，将多态 `Add`/`Sub`/`Mul`/`Div`/`BitOp`/`Lt` 与属性 `GetById`/`GetByVal` 狭义特化为纯 `Int32`/`Uint32`/`Float64`/`Tagged` 节点（包括 **`FieldRepr::F64` 直接以 `Float64` 加载/存储未装箱浮点字段**，以及常量函数属性 `FieldRepr::ConstFunc` 直接折叠）。
2. **全局 Representation 传播与最小边界拆箱/装盒（`unbox.rs`）**：
   - 自动插入最小集合的 `UnboxI32`/`UnboxF64`/`Int32ToF64` 与边界外 `BoxI32`/`BoxF64`；热循环回边 `Phi` 全程保持未装箱 **`Int32` 或 `Float64` 表示**，消除回边反复拆装盒；确保 `-0.0`、`NaN` 规范化（仅当外泄为 `Value` 时补齐 `canonicalize_f64`）与 `>>> 0` 无符号语义完全精确。
3. **整数值域分析（`range.rs`）**：
   - 追踪循环变量及位掩码结果值域（如 `(a & 0xff) + (b & 0xff)` 绝不溢出、`for (let i = 0; i < len; i++)` 且 `len <= i32::MAX` 时 `i++` 永不溢出），**直接把 `CheckedAddI32` 降为无溢出分支单周期原生 `RawAddI32`**（攻克 `Crypto` 与 `NavierStokes`！）。
4. **密集 `switch` 跳转表优化（`switch_opt.rs`）**：
   - 识别高密度整型 `switch` 分支（如 `Gameboy` 256 项 Z80 指令派发），降级为单条范围守卫 + **`JumpTable` 直接间接跳转**，避免 O(N) 线性 `cmp/jcc` 瀑布。

## 三、相对参考路径

- `./crate/rejs_opt/src/`
- `./skill/rust.md`
- `../git/v8/src/maglev/maglev-phi-representation-selector.cc`（Phi 表示选择：Int32/Float64/Tagged 的转换插入与回边拆装盒消除）
- `../git/v8/src/maglev/maglev-phi-representation-selector.h`（表示选择器接口）
- `../git/v8/src/maglev/maglev-reducer.h`（归约器接口：拆箱转换的统一入口）
- `../git/v8/src/maglev/maglev-reducer-inl.h`（归约器内联实现）
- `../git/v8/src/maglev/maglev-graph-optimizer.cc`（图优化器：类型收窄、常量折叠与归约规则循环）
- `../git/v8/src/maglev/maglev-graph-optimizer.h`（优化器配置与规则表）
- `../git/v8/src/maglev/maglev-range-analysis.h`（Int32 值域分析：区间传播与溢出证明）
- `../git/v8/src/maglev/maglev-range.h`（区间表示与运算）
- `../git/v8/src/maglev/maglev-range-verification.cc`（值域分析的运行期校验模式）
- `../git/v8/src/maglev/maglev-truncation.cc`（截断反馈：按使用方式选择 Int32 截断）
- `../git/v8/src/maglev/maglev-node-type.cc`（类型格运算）
- `../git/v8/src/maglev/maglev-code-generator.cc`（`Switch` 发射：密集跳转表）
- `../git/v8/src/compiler/representation-change.cc`（TurboFan 的表示转换插入规则）
- `../git/v8/src/compiler/simplified-lowering.cc`（TurboFan 表示选择与类型降级）
- `../git/firefox/js/src/jit/{RangeAnalysis.cpp,ValueNumbering.cpp}`

## 四、验收标准与执行命令

1. 单元测试校验：热点整型/浮点累加循环 IR 中零 `Box`/`Unbox`（仅入口与出口各一次）；`(a & 0xff) + 1` 自动消除溢出检查；`>>>` 无符号结果跨 `2^31` 正确；256 分支 `switch` 成功生成 `JumpTable`；`-0.0` 与溢出回退零偏差。
2. `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
