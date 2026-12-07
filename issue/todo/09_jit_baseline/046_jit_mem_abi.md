# 046 实现 W^X 可执行内存管理、固定寄存器 ABI 与热点计数器

目标包: `rejs_jit`
目标文件: `crate/rejs_jit/src/{lib.rs,mem.rs,abi.rs,tier.rs}`
前置依赖: `018`, `039`

## 一、背景与动机

严格禁止引入 Cranelift/LLVM 等庞大第三方库作为 JS JIT，以保留毫秒级编译启动与极小二进制体积。基线 JIT 在首次热函数或热循环回边触发时以微秒级 1:1 翻译字节码为本地机器码。本单构建跨平台 W^X 可执行代码页池、固定的 VM-JIT 寄存器调用约定与轻量热点采样计数机制。

## 二、核心设计与规范要求

1. **跨平台 W^X 可执行代码页分配器（`mem.rs`）**：
   - macOS（`aarch64-apple-darwin`）：使用 `mmap(..., PROT_READ | PROT_WRITE | PROT_EXEC, MAP_PRIVATE | MAP_ANON | MAP_JIT, -1, 0)`；写入代码时通过 `pthread_jit_write_protect_np(0)` 切为可写，写毕立即切回 `pthread_jit_write_protect_np(1)` 并调用 `sys_icache_invalidate` 刷新指令缓存。
   - Linux：先 `mmap(PROT_READ | PROT_WRITE)` 写入，块提交时 `mprotect(PROT_READ | PROT_EXEC)` 并刷 I-cache（x86_64/AArch64 `__builtin___clear_cache` 等价汇编写法）。
   - Windows：`VirtualAlloc(MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE)` -> `VirtualProtect(..., PAGE_EXECUTE_READ)` + `FlushInstructionCache`。
   - 使用 64 KiB 块级 Bump 分配器汇总函数机器码，支持随 `Vm` 析构一次性归还全部 OS 页。
2. **固定寄存器约定与 C/Rust 慢路径跳板（`abi.rs`）**：
   - 定义 `#[repr(C)] pub struct JitFrameCtx { vm: *mut Vm, regs: *mut Value, pic_read: *const ReadPicEntry, pic_write: *const WritePicEntry, const_pool: *const Value }`。
   - 规定平台 Callee-Saved 钉死寄存器：`REG_CTX`、`REG_REGS`、`REG_SCRATCH0..3`、`FREG_SCRATCH0..1`，避免热指令反复读写内存栈帧。
   - 定义所有统一慢路径辅助符号（`extern "C" fn jit_slow_add / get_by_id / put_by_id / call / throw / gc_safepoint`），返回 `u64`（正常编码值或哨兵触发去优化/异常展开）。
3. **热点计数与编译预算控制（`tier.rs`）**：
   - 在 `RuntimeCode` 头部保留 `hotness: u16`（默认阈值如调用/回边累计 32 次），达到阈值即触发同步基线编译；若单函数字节码过大（如 > 32 KiB 初始化大包脚本）跳过 JIT 以防冷启动退化。

## 三、相对参考路径

- `./crate/rejs_jit/src/`
- `./skill/rust.md`
- `../git/hermes/doc/JIT.md`
- `../git/hermes/lib/VM/JIT/`

## 四、验收标准与执行命令

1. 单元测试在当前平台分配 W^X 页、写入最小函数返回机器码（如 `ret 42`）并刷 I-cache 后安全执行验证返回值与页释放。
2. `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
