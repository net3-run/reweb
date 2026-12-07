# 046 实现双映射 W^X 可执行内存、JitExit ABI 与零环 JitHookTable

目标包: `rejs_jit`
目标文件: `crate/rejs_jit/src/{lib.rs,mem.rs,abi.rs,tier.rs}`
前置依赖: `018`, `019`, `020`

## 一、背景与动机

严格禁止引入 Cranelift/LLVM 作为 JS JIT；同时必须先修补旧设计中四项工程与安全漏洞：① 在 Linux 若复用同一 64 KiB `mprotect(RX)` 块写入新函数，正在栈上的旧函数会失去 EXEC 权限或触发 SIGSEGV；② >8B 的 `JitExit` 结构体返回在 Windows x64 ABI 会强制占用 `RCX` `sret`；③ `046` 前置 `039` 会形成编译环；④ 禁止与 `rejs_vm` 之间使用 `dyn` 或形成循环依赖。

## 二、核心设计与规范要求

1. **跨平台无 SIGSEGV 的 W^X 可执行代码页池（`mem.rs`，通过最小手写 `unsafe extern "C"` OS FFI 声明，零额外依赖）**：
   - **macOS (`aarch64-apple-darwin`)**：`mmap(..., MAP_JIT)` + **`WriteProtectGuard` RAII 守卫**（即使错误退出也确保恢复 `pthread_jit_write_protect_np(1)`）+ 精准增量 `sys_icache_invalidate(ptr, len)`。
   - **Linux (`x86_64` / `aarch64`)**：采用 **`memfd_create` RW+RX 双映射（Dual Mapping）**——同一物理页同时映射只写虚拟视图与只执行虚拟视图（支持 64 KiB 无 `mprotect` 连续 Bump 打包且绝不剥夺栈上在飞函数 EXEC 权限！）；ARM64 显式刷 I-Cache（`__clear_cache` / `DC CVAU + DSB ISH + IC IVAU + DSB ISH + ISB`）。
   - **Windows**：`CreateFileMapping` 双映射（或按 4 KiB 独立页提交绝不覆写已冻结 `RX` 页）+ `FlushInstructionCache`。
2. **固定寄存器约定与 Win64 兼容单 `u64` ABI（`abi.rs`）**：
   - 定义 `#[repr(C)] pub struct JitFrameCtx { vm: *mut Vm, reg_base: *mut Value, pic_read: *const ReadPicEntry, pic_write: *const WritePicEntry, const_pool: *const Value, exit_pc: u32, exit_val: u64 }`（**严禁使用复数 `regs` / `REG_REGS`，统一用 `reg_base` / `REG_BASE`！**）。
   - 规定平台 Callee-Saved 钉死寄存器 `REG_CTX`、`REG_BASE`、`REG_SCRATCH0..3`、`FREG_SCRATCH0..1`。
   - 所有慢路径跳板（`jit_slow_*`）与 JIT 入口函数**仅返回单个 `u64` 编码 `JitExit` 哨兵**，附加恢复偏移与值通过 `JitFrameCtx::{exit_pc, exit_val}` 传递，100% 消除 Microsoft x64 隐藏 `sret` 寄存器偏移陷阱！
3. **无环安装协议与 Tier-2 热度预算（`tier.rs`）**：
   - 提供 `install_jit(vm: &mut Vm)` 将纯函数指针表 `rejs_vm::JitHookTable` 注入 `Vm`（`rejs_vm` 对 `rejs_jit` 零依赖！）。
   - 维护 Tier-2 触发预算与函数字节码体积上限，并随 `Vm` 析构统一释放全部 OS 页；iOS/无 `jit` 特性时完全不参与编译。

## 三、相对参考路径

- `./crate/rejs_jit/src/`
- `./skill/rust.md`
- `../git/v8/src/common/code-memory-access.h`（W^X 写权限作用域 `RwxMemoryWriteScope`）
- `../git/v8/src/common/code-memory-access-inl.h`（写作用域进入/退出的内联实现）
- `../git/v8/src/common/code-memory-access.cc`（按平台的代码页权限切换实现）
- `../git/v8/src/heap/code-range.cc`（`CodeRange`：代码空间预留与命中判定）
- `../git/v8/src/heap/memory-allocator.cc`（页分配/权限设置/共享内存映射）
- `../git/v8/src/base/platform/platform.h`（`OS::Allocate`/`SetPermissions`/`DiscardSystemPages`：mmap/VirtualAlloc 抽象层）
- `../git/v8/src/base/platform/platform-posix.cc`（POSIX 平台实现：`mmap`/`mprotect`）
- `../git/v8/src/base/platform/platform-darwin.cc`（Darwin 平台：MAP_JIT 与写保护细节）
- `../git/v8/src/codegen/flush-instruction-cache.cc`（改写机器码后的 I-Cache 刷新）
- `../git/v8/src/codegen/assembler.h`（`Assembler`：代码缓冲区增长、`Label`/跳转回填）
- `../git/v8/src/codegen/label.h`（`Label`：绑定前后的链式回填）
- `../git/v8/src/execution/frames.h`（出口帧布局：JIT/内建调用运行时的边界 = 对照 `JitExit`）
- `../git/v8/src/codegen/interface-descriptors.h`（`CallDescriptor`：按内置约定分配参数寄存器 = 对照 `REG_CTX`/`REG_BASE` 固定寄存器）
- `../git/v8/src/codegen/x64/interface-descriptors-x64-inl.h`（x64 上各内置的寄存器约定）
- `../git/v8/src/codegen/arm64/interface-descriptors-arm64-inl.h`（arm64 上各内置的寄存器约定）
- `../git/v8/src/objects/instruction-stream.h`（JIT 代码对象布局）
- `../git/hermes/doc/JIT.md`
- `../git/hermes/lib/VM/JIT/`

## 四、验收标准与执行命令

1. 单元测试在当前平台分配双映射 / `MAP_JIT` 页，连续写入多个函数（模拟栈上激活 A 时再写 B），刷新 I-Cache 后并发/嵌套执行验证零 SIGSEGV 与准确返回，析构全归还 OS 内存。
2. `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
