# 040 实现 CapiHandleTable 移动 GC 句柄桥与原生版本化 rejs.h

目标包: `rejs_capi`
目标文件: `crate/rejs_capi/Cargo.toml`, `crate/rejs_capi/src/{lib.rs,handle.rs,abi.rs,error.rs}`, `crate/rejs_capi/include/rejs.h`
前置依赖: `008`, `039`

## 一、背景与动机

`rejs` 内部采用零引用计数的移动式分代 GC（新生代会移动对象地址），而 C/C++ 宿主（特别是 `miniblink132` 的 `MiniV8Impl.cpp`）习惯持有可跨调用持久化、按 `JS_DupValue`/`JS_FreeValue`/`JS_GetRefCount` 显式引用计数管理的 64-bit `JSValue`。若强行放弃移动式 GC 会毁掉分配速度；因此本单在 `rejs_capi` 中构建高效 `CapiHandleTable`，实现“基本值直通零开销、堆对象句柄稳定且移动安全”，同时对外发布清晰、长久稳定的原生版本化 C ABI `rejs.h`。

## 二、核心设计与规范要求

1. **`CapiHandleTable` 双轨桥接模型（`handle.rs`）**：
   - **原始值直通**：`i32` / `f64` / `bool` / `null` / `undefined` / `exception` / `uninitialized` 直接编码为无引用计数立即数（`JS_DupValue`/`JS_FreeValue` 零操作），完全跳过句柄表。
   - **堆对象句柄化**：当任何堆对象（`JsObj`/`JsStr`/`JsBigInt`/Symbol 等）首次跨过 C ABI 边界返回给 C 侧时，在 `CapiHandleTable` 分配一个稳固槽位 `HandleId(u32)`（由空闲链表 O(1) 复用，编码进 C 侧 `JSValue` 指针/载荷），并维护反向映射 `GcPtr -> HandleId`（`ihash`）确保同一个 JS 对象多次传给 C 侧拿到一致句柄与 `obj_id`（支撑 `JS_VALUE_IS_EQ` / `JS_GetObjId`）。
   - 每个 `HandleSlot` 存储：`gc_ptr: GcPtr`、`ref_count: u32`、`obj_id: u32`、`userdata: *mut c_void`、`weak_cb: Option<UserDataWeakFn>`、`trace_count: i32`、`generation: u32`。
   - **GC 协同根与转发指针更新**：Minor/Major GC 标记阶段将所有 `ref_count > 0` 的句柄视作强根（并同时对挂有 `userdata` 的可追踪对象触发 `JS_MarkUserdataObj`）；新生代疏散完毕后统一遍历活跃句柄槽位原地刷新 `gc_ptr` 为新地址；`ref_count == 0` 且堆对象不再可达时进入两阶段弱回调清理。
2. **原生版本化 C ABI（`abi.rs` & `include/rejs.h`）**：
   - 定义干净前缀 `rejs_*` 的现代 C11 头文件（无 QuickJS 历史包袱）：`rejs_runtime_new`、`rejs_runtime_free`、`rejs_context_new`、`rejs_context_free`、`rejs_eval`、`rejs_call`、`rejs_val_retain`/`release`、`rejs_abi_version`。
   - 按开启特性（`jit`、`wasm`、`temporal`、`intl`）在上下文初始化时按需装配对应能力。
3. 构建目标声明 `crate-type = ["cdylib", "staticlib", "rlib"]`，`qjs-compat` 为默认 feature。

## 三、相对参考路径

- `./crate/rejs_capi/src/`
- `./skill/rust.md`
- `../git/miniblink132/quickjs/quickjs.h`
- `../git/quickjs/quickjs.h`

## 四、验收标准与执行命令

1. 单元测试模拟 C 侧 `dup`/`free` 混合连续触发 100 次 Minor GC 移动对象，验证 `HandleId`、`obj_id` 与 `JS_GetRefCount` 在移动前后 100% 保持一致且无悬垂指针。
2. `cargo build -p rejs_capi` 成功产出 `.dylib`/`.so` 与 `.a` 静态库。
3. 运行 `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
