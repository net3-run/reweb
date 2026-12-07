# 045 实现 C99 ABI 校验、头文件导出核对、C++20 Blink 模拟宿主演练与 ASan 压测

目标包: `rejs_capi`
目标文件: `crate/rejs_capi/tests/{capi_smoke.rs,c_harness/c99_abi.c,c_harness/blink_embed.cpp}`
前置依赖: `044`, `050`, `076`

## 一、背景与动机

C ABI 跨语言界面最容易发生结构体偏移漂移、头文件漏声明、C++ 链接符号缺失以及在 ASan 下才暴露的移动式 GC 悬垂指针。本单以真实 C99 与 C++20 编译链接 `librejs_capi.a`（并开启 AddressSanitizer + UndefinedBehaviorSanitizer），以工业级严谨度完成全套端到端闭环验证。

## 二、核心设计与规范要求

1. **C99 严格标准与结构体偏移校验（`c99_abi.c`）**：
   - 使用系统 `cc -std=c99 -Wall -Wextra -Werror -pedantic` 直接编译包含 `include/rejs.h` 的纯 C 测试程序：通过 `_Static_assert` 校验所有跨边界结构体（`RejsVal`、`RejsAbiInfo`、`RejsStrView`、`RejsTaView`、`RejsCallInfo`、`RejsClassDef`、`RejsInterceptor`、`RejsRtConfig`）尺寸与对齐；并在启动时验证 `rejs_abi_info()` 版本号与特性位掩码。
2. **头文件与二进制导出表 100% 双向自动比对（`capi_smoke.rs`）**：
   - 解析 `crate/rejs_capi/include/rejs.h` 中全部 `REJS_API` 导出函数声明，与 `librejs_capi.a`（通过 `nm -gU` / object 符号扫描）比对：**头文件声明但二进制缺导出报错，二进制公开导出但头文件未声明亦报错！**
3. **C++20 完整 Blink 模拟宿主 `blink_embed.cpp`**：
   - 以 `c++ -std=c++20 -Wall -Wextra -Werror` 链接 `librejs_capi.a` 跑通整套裁剪 Chromium 典型场景：
     - `DomNode`/`Document`/`Window`/`NodeList`/`Storage` 类注册与对齐内部字段；
     - `RejsHandleScope` + `escape` + `RejsPersist`；
     - 7 钩子 `RejsInterceptor`（`nodeList[0]`、`storage.foo = 1`、`delete storage.foo`、`Object.keys(storage)`）；
     - 零拷贝外部 Latin1/UTF-16 DOM 文本 + 外部 `ArrayBuffer` 传参 12 种 `TypedArray`；
     - Microtask 前后钩子平衡配对 + Oilpan 风格双向引用环经 `trace_host_cb` + `trace_epoch` + `REJS_WEAK_SCAN -> REJS_WEAK_FREE` 完整回收；
     - 跨线程 `AtomicBool` 打断死循环，并兼测已启用的可选 Wasm/Temporal/Intl/JIT/Opt-JIT 扩展。
4. **ASan + UBSan 移动 GC 狂暴压测**：
   - 在 `-fsanitize=address,undefined` 下执行 C++20 测试与内部 10,000+ 轮连续 Minor/Major GC（配合 `gc-stress` 毒化旧空间），验证 **0 内存泄漏、0 UAF、0 悬垂转发指针、0 未定义行为**。

## 三、相对参考路径

- `./crate/rejs_capi/include/rejs.h`
- `./crate/rejs_capi/tests/`
- `./skill/rust.md`
- `../git/v8/test/unittests/api/api-unittest.cc`（C++ API 行为测试的组织方式与断言风格）
- `../git/v8/test/unittests/api/interceptor-unittest.cc`（拦截器 API 的单元测试样例）
- `../git/v8/test/unittests/test-utils.h`（测试夹具与原生上下文辅助）
- `../git/v8/src/heap/heap-verifier.cc`（全堆不变量校验）
- `../git/v8/src/heap/evacuation-verifier.cc`（疏散后指针更新正确性的校验）
- `../git/v8/src/heap/zapping.cc`（调试态用哨兵字节覆写空闲内存：对照 `gc-stress` 毒化）
- `../git/v8/src/heap/stress-scavenge-observer.cc`（按分配节奏强制触发 Minor GC 的压测观察器）
- `../git/v8/src/heap/allocation-observer.cc`（在分配路径插入 GC 压力回调）
- `../git/v8/src/flags/flag-definitions.h`（`--verify-heap`/`--stress-compaction`/`--gc-interval` 等压测开关）
- `../git/v8/tools/sanitizers/`（ASan/MSan/UBSan 构建配置参照）
- `../git/v8/src/diagnostics/unwinder.cc`（栈回溯信息：C++ 宿主帧与 JS 帧的边界）
- `../git/v8/include/v8config.h`（导出符号/内联/调用约定宏：跨平台 ABI 声明方式）
- `../git/miniblink132/quickjs/MiniV8Impl.cpp`

## 四、验收标准与执行命令

1. 运行 `cargo build --release -p rejs_capi --all-features` 验证静态库与动态库同时构建成功，导出符号 0 漂移。
2. 运行 `cargo test -p rejs_capi --all-features`（内含调起 C99 + C++20 ASan/UBSan 宿主编译与执行）全绿通过。
3. 运行 `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
