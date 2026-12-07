# 040 实现纯原生 RejsHandleScope、PersistTable、ABI 护栏与 Rt/Ctx 生命周期

目标包: `rejs_capi`
目标文件: `crate/rejs_capi/src/{lib.rs,abi.rs,status.rs,handle.rs,rt.rs,ctx.rs}`, `crate/rejs_capi/include/rejs.h`
前置依赖: `039`

## 一、背景与动机

`../git/miniblink132/quickjs/MiniV8Api.h` 之所以必须自己维护几十兆的 `m_scopeHandles` 数组，是因为旧式 QuickJS 强制使用逐值引用计数而缺乏原生栈式 `HandleScope`。`rejs_capi` 彻底抛弃 QuickJS `JS_*` 兼容语义，直接在 `include/rejs.h` 中导出与 `006` 移动分代 GC 天生契合的 **O(1) 栈式 `RejsHandleScope` + 防 ABA `RejsPersist` + `RejsVal(u64)`** 模型，为裁剪版 Chromium/Blink 与 C/C++/Zig 宿主提供零冗余、无全局锁、Panic 安全的现代 C99 ABI。

## 二、核心设计与规范要求

1. **ABI 版本化、状态码与 Panic 安全护栏（`abi.rs`, `status.rs`, `include/rejs.h`）**：
   - 定义 `REJS_ABI_VERSION`、`#[repr(C)] pub struct RejsAbiInfo { struct_size: u32, major: u16, minor: u16, patch: u16, feature_mask: u64 }`（`REJS_FEAT_JIT | REJS_FEAT_OPT_JIT | REJS_FEAT_WASM | REJS_FEAT_TEMPORAL | REJS_FEAT_INTL | REJS_FEAT_SNAPSHOT`）及导出函数 `rejs_abi_info()`。
   - 定义 `#[repr(i32)] pub enum RejsStatus`：`REJS_OK = 0`, `REJS_ERR_EXCEPTION`, `REJS_ERR_INVALID_ARG`, `REJS_ERR_OOM`, `REJS_ERR_SYNTAX`, `REJS_ERR_TYPE`, `REJS_ERR_RANGE`, `REJS_ERR_DETACHED`, `REJS_ERR_INTERRUPTED`, `REJS_ERR_UNSUPPORTED_FEATURE`, `REJS_ERR_ABI_MISMATCH`, `REJS_ERR_INTERNAL`。
   - **跨 FFI Panic 安全边界（`ffi_guard!` 宏）**：全 crate 所有 `extern "C"` 函数统一包覆 `ffi_guard!`——在 `#[cfg(panic = "unwind")]`（dev/test/bench）下经 `std::panic::catch_unwind` 兜底返回 `REJS_ERR_INTERNAL`；在 `#[cfg(panic = "abort")]`（release）下零成本直调；Debug 构建附加单线程亲和调试检查（仅 `rejs_rt_request_interrupt` 通过 `AtomicBool` 跨线程安全！）。
2. **`RejsVal(u64)` + O(1) 栈式 `RejsHandleScope` + `PersistTable`（`handle.rs`）**：
   - **基本值零分配直通**：`undefined`/`null`/`bool`/`i32`/`f64`/`SmallBigInt` 直接按值位模式编码进 `RejsVal(u64)`，零句柄表占用。
   - **固定页 `RejsHandleScope`**：`rejs_scope_enter(rt, &mut scope)` 与 `rejs_scope_exit(rt, &scope)` 仅保存与恢复固定页根栈的 `usize` 水位偏移（O(1) 无 `free`、无反向 `ihash` 查找！）；`rejs_scope_escape(rt, parent_scope, val)` 将单一返回值迁移逃逸至父作用域；Moving GC 线性扫描句柄页并原地回写新地址。
   - **`RejsPersist` 持久句柄**：基于 `006` `PersistentTable`（带 32-bit `generation` 防 ABA），导出 `rejs_persist_new`/`rejs_persist_get`/`rejs_persist_reset`/`rejs_persist_free`/`rejs_persist_set_weak`。
3. **运行时与上下文生命周期（`rt.rs`, `ctx.rs`）**：
   - `RejsRtConfig`（`memory_limit`, `max_stack_byte`, `gc_threshold`, `enable_jit`, `enable_opt_jit`, `use_snapshot`, 自定义 `ArrayBuffer` 分配器 `ab_alloc`/`ab_free` 回调）；`rejs_rt_new`/`free`/`request_interrupt`（跨线程安全 `AtomicBool`）/`set_interrupt_handler`/`set_can_block`/`gc_collect`/`heap_stat`。
   - `rejs_ctx_new`/`rejs_ctx_new_empty`（空全局作用域快建）/`rejs_ctx_free`/`rejs_ctx_global`/`rejs_ctx_detach_global`/`rejs_ctx_set_opaque`/`rejs_ctx_get_opaque`/`rejs_ctx_set_console_hook`。

## 三、相对参考路径

- `./crate/rejs_capi/src/`
- `./crate/rejs_capi/include/rejs.h`
- `./skill/rust.md`
- `../git/v8/include/APIDesign.md`（V8 嵌入式 API 设计原则：句柄/异常/稳定性 = 对照 `rejs.h` 设计）
- `../git/v8/include/v8-handle-base.h`（`HandleScope`/`Handle`/`Local` 的客户端接口）
- `../git/v8/include/v8-local-handle.h`（`Local`/`MaybeLocal`/`EscapableHandleScope`）
- `../git/v8/include/v8-persistent-handle.h`（跨作用域持久句柄：对照 `RejsPersist`）
- `../git/v8/src/handles/handles.h`（VM 内 `HandleScope` 数据结构与水位）
- `../git/v8/src/handles/handles.cc`（`HandleScope` 扩展块分配/释放）
- `../git/v8/src/handles/handle-scope-implementer.h`（固定块句柄存储与作用域进入/离开）
- `../git/v8/src/handles/global-handles.h`（`GlobalHandles` 节点块与弱回调注册）
- `../git/v8/src/handles/global-handles.cc`（`GlobalHandles` 节点创建/销毁与回收）
- `../git/v8/include/v8-isolate.h`（`Isolate::New`/`Dispose`/`RequestInterrupt`/`SetStackLimit` 等宿主接口）
- `../git/v8/include/v8-context.h`（`Context::New`/`DetachGlobal`/`SetData`：对照 `rejs_ctx_*`）
- `../git/v8/include/v8-callbacks.h`（`InterruptCallback` 等宿主回调类型）
- `../git/v8/include/v8-statistics.h`（`HeapStatistics` 字段清单：对照 `rejs_rt_heap_stat`）
- `../git/v8/include/v8-array-buffer.h`（`ArrayBuffer::Allocator`：自定义分配/释放回调 = 对照 `ab_alloc`/`ab_free`）
- `../git/v8/src/api/api.cc`（各 API 入口的异常边界宏与 `EscapableHandleScope::Escape`）
- `../git/v8/src/execution/isolate.cc`（`Isolate::RequestInterrupt`/`StackOverflow` 实现）
- `../git/miniblink132/quickjs/MiniV8Api.h`（仅参照 Blink 嵌入所需概念，禁用 QuickJS API）

## 四、验收标准与执行命令

1. 单元测试覆盖：`RejsAbiInfo` 位掩码与结构体大小校验、百万次 `scope_enter/exit` 零泄漏与 `escape` 在多轮 Minor GC 后指向新地址正确、`PersistTable` `free` 后旧句柄代数校验拒斥 ABA、`AtomicBool` 跨线程中断停机。
2. 运行 `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
