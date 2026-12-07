# 008 实现 Ephemeron 弱引用与 miniblink132 外部 Trace 钩子

目标包: `rejs_gc`
目标文件: `crate/rejs_gc/src/{weak.rs,external.rs}`
前置依赖: `007`

## 一、背景与动机

ECMAScript 需要 `WeakMap`/`WeakSet`/`WeakRef`/`FinalizationRegistry`；同时，替换 `../git/miniblink132/quickjs/` 的关键难点在于 Blink DOM C++ 对象与 JS 对象之间存在双向跨语言引用（C++ 持 `JSValue`，JS 对象持 `userdata`），这在 `../git/miniblink132/quickjs/MiniV8Impl.cpp` 中通过 `JS_SetUserdata`、`JS_MarkUserdataObj` 与两阶段弱回调（`JS_USER_DATA_WEAK_SCAN` / `JS_USER_DATA_WEAK_FREE`）完成联合环回收。`rejs_gc` 必须原生内建这一两阶段外部追踪协议。

## 二、核心设计与规范要求

1. **Ephemeron（`WeakMap` / `WeakSet`）不动点标记**：
   - 在常规强引用三色标记完成后，进入 Ephemeron 迭代轮：遍历活跃 `WeakMap` 列表，仅当 `key` 已被标记为可达（Black/Gray）时，才标记对应 `value` 并将其加入 `gray_stack`；重复迭代直到无新对象被标记（处理链式键依赖 `k1 -> v1(k2) -> v2`）。
2. **`WeakRef` 与 `FinalizationRegistry`**：
   - `WeakRef` 所指目标在当前 GC 轮次存活则保留并在疏散时更新转发指针，否则原子清零为 `Undefined`（同一微任务轮次 Keep-Alive 集合保护由 `rejs_vm` 协同）。
   - `FinalizationRegistry` 死亡目标在清扫前收集其 `held_value` 入队等待 JS 微任务回调执行，同时支持 `unregister_token`。
3. **C++/宿主外部追踪与两阶段弱析构钩子（`external.rs`）**：
   - 为带外部 `userdata` 的对象或字符串维护紧凑旁表或扩展记录 `ExternalEntry { userdata: *mut c_void, weak_cb: Option<ExternalWeakFn>, trace_epoch: u32 }`：
     - 外部强追踪钩子：`set_external_tracer(cb, opaque)`，允许 `rejs_capi` 在标记阶段被回调执行 `JS_MarkUserdataObj` / `JS_MarkTraceCountValue` 语义，并用 `trace_epoch` 防止 C++/JS 互指死循环。
     - **两阶段弱清理协议**：清扫确认目标不可达后，先对全批死亡外部对象按阶段 `WeakStep::Scan` 触发回调（允许宿主清理句柄索引/解绑 V8Head 双向链而不触发重入销毁），再在第二趟 `WeakStep::Free` 真正释放 `userdata` 内存并回收堆槽位。
   - 若析构/弱回调仅存在少量常规外部缓冲区（如 `ArrayBuffer` 后备内存），直接挂入 `FinalizerList` 批量释放。

## 三、相对参考路径

- `./crate/rejs_gc/src/`
- `./skill/rust.md`
- `../git/miniblink132/quickjs/MiniV8Impl.cpp`
- `../git/miniblink132/quickjs/quickjs.h`
- `../git/hermes/doc/GenGC.md`

## 四、验收标准与执行命令

1. 单元测试验证：链式 `WeakMap` key-value 可达性、`WeakRef` 回收清零、`FinalizationRegistry` 清理任务生成、C++ 风格双向环状 `ExternalEntry` 通过外部 tracer 与 `WeakStep::Scan` -> `WeakStep::Free` 两阶段完整回收无悬垂访问。
2. 运行 `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
