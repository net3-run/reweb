# 045 C++ 宿主实机链接、nm 符号对齐校验与 ASan 零泄漏验证

目标包: `rejs_capi`
目标文件: `crate/rejs_capi/tests/capi_smoke.rs`, `crate/rejs_capi/tests/c_harness/miniblink_compat.cpp`
前置依赖: `044`

## 一、背景与动机

仅靠 Rust 内部单元测试无法证明生成的 C 头文件与静态/动态库能够被 C++17/20 编译器直接 `#include` 并与真实项目链接无缺符号或 ABI 错位。本单编写真实 C++ 集成测试桩，完整模拟 `miniblink132` 与 `QjsFastMake` 的调用模式，并在 AddressSanitizer / LeakSanitizer 门禁下跑通全量验证。

## 二、核心设计与规范要求

1. **全量符号表自动化对标脚本/测试**：
   - 从 `../git/miniblink132/quickjs/{MiniV8Api.h,MiniV8Api.cpp,MiniV8Impl.cpp,qjsUtil.cpp,EmptyCFun.cpp}` 与 `../git/miniblink132/fastmake/QjsFastMake.cpp` 提取全部 `JS_*` 调用与宏符号清单（约 170 项，静态/内联函数需在 `rejs_qjs_compat.h` 可编译调用，导出函数必须存在于 `nm -gU librejs_capi.a`）。
   - `capi_smoke.rs` 自动校验上述符号 100% 存在且无缺失。
2. **真实 C++ 兼容桩（`miniblink_compat.cpp`）**：
   - 直接 `#include "rejs_qjs_compat.h"`（C++20 模式 `-Wall -Werror` 编译无告警）并链接 `librejs_capi.a`。
   - 端到端覆盖场景：
     - 模拟 `V8Isolate` / `V8Object` 生命周期与 `JS_MarkUserdataObj` + 两阶段弱清理；
     - 挂载 Blink DOM 风格索引+命名拦截器的 `Element` 原型与 `CFunction`（校验 `userdata` 与 `is_constructor`）；
     - `JS_ExternalString` + `JS_NewArrayBuffer` + `JS_NewTypedArray(JS_UINT8_TYPED_ARRAY)` 往返读写；
     - `Promise` + `JS_ExecutePendingJob` 带 `JSRunJobPendingCb` 微任务泵；
     - 若启用 `wasm` / `temporal` 特性，验证通过 `JS_Eval` 执行 Wasm 与 Temporal 脚本正常返回；
     - 在 macOS/Linux 上用 `-fsanitize=address` 编译运行测试桩，确保零内存泄漏、零 Use-After-Free 与零越界写。

## 三、相对参考路径

- `./crate/rejs_capi/tests/`
- `./skill/rust.md`
- `../git/miniblink132/quickjs/MiniV8Api.cpp`
- `../git/miniblink132/quickjs/MiniV8Impl.cpp`
- `../git/miniblink132/fastmake/QjsFastMake.cpp`

## 四、验收标准与执行命令

1. `clang++ -std=c++20 -Wall -Werror -fsanitize=address` 编译链接 `miniblink_compat.cpp` + `librejs_capi.a` 并执行退出码为 0。
2. `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
