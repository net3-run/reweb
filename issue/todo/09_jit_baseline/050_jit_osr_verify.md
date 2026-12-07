# 050 实现循环头部 OSR 接入与解释器/JIT 全量差分等价测试

目标包: `rejs_jit`, `rejs_vm`
目标文件: `crate/rejs_jit/src/osr.rs`, `crate/rejs_jit/tests/jit_diff.rs`
前置依赖: `049`

## 一、背景与动机

长循环（如 `for (let i = 0; i < 10_000_000; i++)`）通常位于顶层脚本或只被调用一次的函数内，若只支持函数入口 JIT 切入则整轮热循环仍会困在解释器中。本单实现 **On-Stack Replacement（OSR）**：在循环回边计数达到阈值时就地编译并从循环入口偏移直接切入本地机器码执行；并建立解释器与 JIT 的自动化差分测试门禁，锁死语义 100% 等价。

## 二、核心设计与规范要求

1. **OSR 接入协议（`osr.rs` & `rejs_vm` 轻量钩子）**：
   - 在字节码编译期记录所有向后跳转目标作为潜在 OSR 入口点（`osr_entry_li`），`rejs_jit` 编译时为每个 OSR 入口发射小型序言适配器（直接复用当前 `CallFrame` 的连续 `regs` 切片与 `env`，立即跳转到对应本地循环头机器码）。
   - 解释器在循环回边计数器达到 `OSR_THRESHOLD` 时触发 `try_jit_osr(vm, frame, loop_pc)`：编译成功即切入本地码执行至函数返回或 Deopt 回退，无缝衔接后续字节码。
   - **彻底特征解耦**：在 `rejs_vm` 内仅通过轻量静态条件/trait 钩子接入 `rejs_jit`；当关闭 `--no-default-features`（不含 `jit`）时零 JIT 代码编入且零二进制膨胀。
2. **解释器 vs JIT 差分等价测试套件（`tests/jit_diff.rs`）**：
   - 收集并执行 50+ 覆盖全部边界的差分用例：递归/嵌套循环 OSR 切入、`i32` 溢出与 `-0.0`、`PackedI32` 运行中途变为 `PackedF64`/对象触发 Deopt、循环体内 `try/catch/finally` 异常捕获、闭包变量修改、中断超时抢占、以及原型链动态失效。
   - 断言同一用例在 `enable_jit = false` 与 `enable_jit = true` 下的返回值、副作用数组与异常类型/栈行号完全一致。

## 三、相对参考路径

- `./crate/rejs_jit/src/`
- `./crate/rejs_vm/src/`
- `./skill/rust.md`

## 四、验收标准与执行命令

1. 运行 `cargo test -p rejs_jit` 与 `cargo check -p rejs_vm --no-default-features` 均全绿通过。
2. 验证顶层单次调用百万次循环成功触发 OSR 并显著加速。
3. `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
