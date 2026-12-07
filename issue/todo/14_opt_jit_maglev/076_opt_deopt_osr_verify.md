# 076 实现 Eager/Lazy Deopt、Tier-3 OSR、rejs 装配与 gc-stress 差分验证

目标包: `rejs_opt`, `rejs_vm`, `rejs`
目标文件: `crate/rejs_opt/src/{deopt.rs,osr.rs}`, `crate/rejs_vm/src/stack_walk.rs`, `rejs/src/engine.rs`, `crate/rejs_opt/tests/opt_diff.rs`
前置依赖: `050`, `075`

## 一、背景与动机

优化 JIT 最大工程挑战在于**随时允许激进假设在运行期失效并 100% 精确退回解释器现场（Deoptimization）**，且必须能从 Tier-1/Tier-2 热循环直接 **OSR 切入 Tier-3** 并在移动 GC 遍历栈上原生帧的 `StackMap` 时做到 **0 漏根、0 误标**。本单把 `rejs_opt` 通过零-`dyn` `OptHookTable` 接入 `rejs`（严格受 `#[cfg(feature = "opt-jit")]` 控制，iOS 无 JIT 彻底不编入），并在 `gc-stress` 毒化旧空间下完成三层全量差分验收。

## 二、核心设计与规范要求

1. **Eager Deopt 与 Lazy Deopt（`deopt.rs`）**：
   - **Eager Deopt**：守卫失败即刻跳转尾部冷桩，进入通用去优化恢复桥，依据 `074` `DeoptLocation` 从物理 GPR/FPR/栈槽读取最新数值、**现场物化所有 `VirtualObjectDesc` 未逃逸虚拟对象**、按外->内重建一层或多层内联 `CallFrame` 到固定 `reg_buf`，无缝切入解释器精准字节码 `pc` 继续运行！
   - **Lazy Deopt（原型/依赖失效守卫）**：当内联或外提依赖的 **`ValidityCell`**（或 `NoElementsProtector`）被某次被调函数动态篡改时，遍历调用栈帧订阅表并原地将栈上受影响 JIT 帧返回地址切换为 `lazy_deopt_trampoline`（待该内部调用返回瞬间自动去优化还原！）。
2. **StackMap 实时 GC 帧遍历（`rejs_vm/src/stack_walk.rs` & `deopt.rs`）**：
   - Major/Minor GC 发生时，若栈上混合了解释器帧、Tier-2 帧与 Tier-3 Opt-JIT 帧，按返回地址查 `074` `SafepointEntry` 精确扫描与就地回写所有活在 GPR/FPR/栈溢出槽内的 `GcRef` / `Tagged Value`（并更新紧随其后的 Deopt 现场）。
3. **Tier-1/2 -> Tier-3 OSR 与 `rejs` 无环装配（`osr.rs`, `rejs/src/engine.rs`）**：
   - `rejs_opt::install_opt(&mut vm)` 注入 `OptHookTable`（仅 `#[cfg(feature = "opt-jit")]` 且 `enable_opt_jit == true`）；实现从 Tier-1/2 循环头加载寄存器值直接完成入口拆箱并进入 Tier-3 循环机器码的 OSR 序言。
4. **3 层 + `gc-stress` 狂暴差分等价测试套件（`tests/opt_diff.rs`）**：
   - 覆盖全部极难边界用例：多层内联中途触发 `Eager Deopt` 含多态虚对象现场物化、被调函数内修改原型/触发 **`Lazy Deopt`**、热循环每次迭代分配触发 Minor GC 校验 StackMap 零漏根、`Crypto`/`RayTrace`/`DeltaBlue`/`Gameboy`/`zlib` 等典型负载三层（Interp vs Baseline vs Opt-JIT）**逐位 `Object.is` 全等**。

## 三、相对参考路径

- `./crate/rejs_opt/src/`
- `./crate/rejs_vm/src/`
- `./rejs/src/`
- `./skill/rust.md`
- `../git/v8/src/deoptimizer/deoptimizer.cc`（按翻译重建解释器/基线帧与惰性去优化触发）
- `../git/v8/src/deoptimizer/deoptimizer.h`（去优化器/去优化类型/帧描述）
- `../git/v8/src/deoptimizer/translated-state.cc`（帧值还原与虚拟对象物化）
- `../git/v8/src/deoptimizer/frame-description.h`（输出帧的寄存器与栈槽集合）
- `../git/v8/src/deoptimizer/frame-translation-builder.cc`（帧状态翻译流：寄存器/栈槽/捕获对象编码）
- `../git/v8/src/deoptimizer/deoptimize-reason.cc`（全部去优化原因及到文本的映射）
- `../git/v8/src/deoptimizer/translation-opcode.h`（翻译操作码表）
- `../git/v8/src/objects/deoptimization-data.h`（去优化入口表与字面量数组）
- `../git/v8/src/objects/dependent-code.cc`（`DependentCode::MarkCodeForDeoptimization`：标记代码待惰性去优化）
- `../git/v8/src/objects/code.h`（代码对象的去优化标记与相关数据字段）
- `../git/v8/src/execution/frames.cc`（遍历优化帧并在返回点触发惰性去优化）
- `../git/v8/src/codegen/maglev-safepoint-table.cc`（按返回地址查安全点表以定位活引用）
- `../git/v8/src/execution/tiering-manager.cc`（Tier-3 升级与 OSR 入口请求）
- `../git/v8/src/runtime/runtime-test.cc`（优化编译测试钩子：差分测试驱动）
- `../git/v8/src/flags/flag-definitions.h`（GC 压测与堆校验开关）
- `../git/v8/test/mjsunit/maglev/`（优化编译/去优化回归用例）
- `../git/firefox/js/src/jit/Bailouts.cpp`

## 四、验收标准与执行命令

1. 运行 `cargo test -p rejs_opt --features gc-stress` 全绿通过（验证全部 `StackMap` 与 `VirtualObject` 恢复经 `0x01` 毒化移动 GC 零悬垂）。
2. 运行 `cargo check -p rejs --no-default-features --features snapshot`（验证 iOS 无 JIT 零 `rejs_jit`/`rejs_opt` 编入）与 `cargo check -p rejs --all-features` 全绿。
3. `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
