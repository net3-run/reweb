# 021 实现不相交异常表展开、IteratorClose 优先级与 V8 懒栈追踪

目标包: `rejs_vm`
目标文件: `crate/rejs_vm/src/{except.rs,stack.rs}`
前置依赖: `019`

## 一、背景与动机

`try/catch/finally` 在常态路径须零开销，异常抛出时需在 `015` 产出的不相交区间表上正确二分展开、严格履行 ECMA-262 `for..of` `IteratorClose` 与 `using` 异常优先级语义，并支持 V8 风格 `.stack` 懒解码。

## 二、核心设计与规范要求

1. **不相交异常表二分展开与 `EndFinally`（`except.rs`）**：
   - 在 `015` 编译切分好的**互不重叠** `exception_table` 上以 `O(log K)` 精确二分定位当前 `pc` 的最内层处理器，支持 `catch_reg` 赋值及 `EndFinally` 按 `(comp_kind_reg, comp_val_reg)` 继续外抛/穿透 `return`/`break`。
   - **完整 `for..of` `IteratorClose` 异常优先级**：
     - 若循环体/内部 `throw E1` 触发 `iter.return()` 且 `.return()` 又抛出 `E2`，**原异常 `E1` 必须胜出**；
     - 若因 `break`/`continue`/`return` 正常退出触发 `iter.return()` 且 `.return()` 抛出 `E2`，**`E2` 胜出**；
     - 若 `iter.next()` 或读取 `.value` 自身抛出异常，**严禁调用 `iter.return()`**。
   - **Native-JS-Native 跨界保护**：JS 调 Rust 再重入 JS 时，保证异常展开精准停留在宿主边界帧不越界破坏 `sp`/`bp`。
2. **懒构造 V8 栈追踪（`stack.rs`）**：
   - 抛出瞬间仅记录轻量化 `CapturedFrame { code_id: u32, pc: u32, is_native: bool, native_name: Option<AtomId> }`，仅在脚本访问 `err.stack` 或原生接口调用通用 `format_stack()` 时解码 `LineTable`（移除旧设计 `JS_PrintStack` 名称）；支持 `Error.captureStackTrace(target, ctorOpt)`。
   - **`Error.stackTraceLimit`（V8 语义，参考 `Isolate::GetStackTraceLimit`）**：默认 `10`；取值非 Number（含删除该属性）则不采集帧；负数或 `NaN` 按 `0`；`Infinity` 采集全部帧（引擎硬上限 64 帧）。`rejs_vm` 据此提供帧数上限的读写入口，供 `026` 安装 `Error` 家族时挂接。

## 三、相对参考路径

- `./crate/rejs_vm/src/`
- `./skill/rust.md`
- `../git/v8/src/execution/isolate.cc`（`Isolate::Throw`/`ReThrow`/`UnwindAndFindHandler`：异常抛出与处理器定位）
- `../git/v8/src/codegen/handler-table.cc`（`HandlerTable::LookupHandlerIndexForRange`：按 pc 二分定位最内层处理器）
- `../git/v8/src/execution/frames.cc`（`JavaScriptStackFrameIterator`、`FrameSummary`、栈捕获与懒化详细栈）
- `../git/v8/src/execution/messages.cc`（`Isolate::CreateMessage`/`ReportException`：未捕获异常与位置信息）
- `../git/v8/src/codegen/source-position-table.cc`（pc 到源码位置的变长编码表与迭代器）
- `../git/v8/src/objects/call-site-info.cc`（`CallSiteInfo`：帧到调用点信息的解码）
- `../git/v8/src/builtins/builtins-error.cc`（`ErrorUtils::CaptureStackTrace`、`Error.captureStackTrace` 与 `stack_trace_limit` 处理）
- `../git/v8/src/objects/js-objects.h`（`ErrorStackData`：仅存帧 id，读取 `.stack` 时再物化）
- `../git/v8/src/builtins/builtins-iterator-gen.cc`（`IteratorCloseOnException`：`for..of`/`using` 的关闭与异常优先级）
- `../git/v8/src/builtins/iterator.tq`（`GetIterator`/`IteratorClose`/`IteratorStep` 抽象操作）
- `../git/hermes/lib/VM/JSError.cpp`
- `../git/brimstone/src/js/runtime/stack_trace.rs`

## 四、验收标准与执行命令

1. 单元测试覆盖：多层嵌套 `try/finally` 穿透、`for..of` `body throw E1` vs `return() throw E2` 优先级、`break` 触发 `return() throw E2` 胜出、`next()` 抛错不调用 `return()`、JS->Native->JS 异常回卷、V8 `.stack` 精确行列匹配，以及 `Error.stackTraceLimit` 取 `0`/负数/非数字/`Infinity` 时的采集边界（默认 `10`）。
2. 运行 `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
