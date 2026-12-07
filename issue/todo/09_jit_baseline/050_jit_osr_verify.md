# 050 实现循环头部 OSR 接入、rejs 装配与 gc-stress 差分测试

目标包: `rejs_jit`, `rejs`
目标文件: `crate/rejs_jit/src/osr.rs`, `rejs/src/engine.rs`, `crate/rejs_jit/tests/jit_diff.rs`
前置依赖: `039`, `049`

## 一、背景与动机

长循环通常出现在顶层脚本或单次入口函数中，必须通过 **On-Stack Replacement（OSR）** 直接从循环回边切入本地机器码。同时本单将 `rejs_jit::install_jit` 在 `rejs` 门面中按 `#[cfg(feature = "jit")]` 装配到位（零 `rejs_vm -> rejs_jit` 环依赖），并以 `gc-stress` 配合 50+ 差分等价测试锁死语义 100% 一致。

## 二、核心设计与规范要求

1. **安全可控的循环 OSR 接入（`osr.rs`）**：
   - 字节码编译期标注可安全替换的回边入口点（**明确白名单准入**：含 `with`、直接 `eval`、生成器或 `async` 的恢复帧设置 **`jit_eligible = false`**，自动跳过 Baseline JIT / OSR！）。
   - `rejs_jit` 为每个合格 OSR 入口生成轻量适配序言（直接接管当前 `CallFrame` 的 `REG_BASE` 连续 `reg_buf` 与寄存器持有 `JsEnv`），回边计数达标即通过 `JitHookTable::osr_enter` 无缝切换至本地机器码。
2. **`rejs` 门面无环装配（`rejs/src/engine.rs`）**：
   - 仅当 `#[cfg(feature = "jit")]` 且 `EngineOpt::enable_jit == true` 时调用 `rejs_jit::install_jit(&mut vm)`；开启 `--no-default-features`（iOS 无 JIT 构型）或运行时 `--no-jit` 时完全不编译或完全跳过执行 JIT 代码。
3. **50+ 差分等价测试套件（`tests/jit_diff.rs`）**：
   - 逐用例在 `enable_jit = false` 与 `enable_jit = true`（附带低 OSR 阈值强制触发 JIT）及高强度 GC 环境下双跑比对 **`Object.is` 返回值、副作用数组与异常类型/栈行号**，涵盖：`i32` 溢出与 `-0.0`、`i32::MIN / -1`、`ElemKind` 升格去优化、`try/catch/finally`、DOM 拦截器、`ValidityCell` 原型动态篡改、递归 JIT->JIT 调用栈溢出与跨线程中断抢占。

## 三、相对参考路径

- `./crate/rejs_jit/src/`
- `./rejs/src/`
- `./skill/rust.md`
- `../git/v8/src/execution/tiering-manager.cc`（分层升级判定：回边/调用预算触发与 OSR 判定）
- `../git/v8/src/execution/tiering-manager.h`（分层状态与预算字段）
- `../git/v8/src/codegen/compiler.cc`（基线/优化编译入口与 OSR 编译标志）
- `../git/v8/src/compiler/osr.cc`（OSR 图改写：循环入口到 OSR 入口的替换）
- `../git/v8/src/compiler/osr.h`（OSR 工具函数声明）
- `../git/v8/src/runtime/runtime-test.cc`（`%CompileBaseline`/`%OptimizeFunctionOnNextCall` 等测试钩子：对照差分测试开关）
- `../git/v8/src/interpreter/bytecodes.h`（`JumpLoop`：回边指令 = OSR 入口候选）
- `../git/v8/src/interpreter/bytecode-generator.cc`（`LoopBuilder`：循环头与回边的发射位置）
- `../git/v8/src/objects/code.h`（`Code`：OSR 标志/偏移/种类字段）
- `../git/v8/src/execution/frames.cc`（栈上帧类型识别与优化帧替换）
- `../git/v8/src/flags/flag-definitions.h`（分层预算等阈值开关）
- `../git/v8/src/d8/d8.cc`（`--allow-natives-syntax` 与 `%` 原语：差分测试的驱动方式）
- `../git/v8/test/mjsunit/maglev/`（优化编译/去优化相关的 mjsunit 用例）

## 四、验收标准与执行命令

1. 运行 `cargo test -p rejs_jit` 与 `cargo check -p rejs --no-default-features`（确认 iOS 零 JIT 编译全绿）全部通过。
2. `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
