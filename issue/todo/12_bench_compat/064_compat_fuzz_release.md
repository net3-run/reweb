# 064 实现分域 Test262 达标、proptest + cargo-fuzz 与 3 层差分验证

目标包: `rejs_bench`, `rejs`, `rejs_capi`, `rejs_wasm`
目标文件: `bench/rejs_bench/test262-rejs.toml`, `bench/rejs_bench/fuzz/`, `bench/rejs_bench/tests/prop_diff.rs`, `rejs/i18n/zh/README.md`, `bench/rejs_bench/i18n/zh/README.md`
前置依赖: `061`, `062`, `063`

## 一、背景与动机

在进入 Tier-3 SSA 优化 JIT 与最终 V8 榜首对决（工期 `15`）前，必须用具体可复现的 `proptest` + `cargo-fuzz` 与 3 层差分预言机把核心引擎、基线 JIT 与 C ABI 的语义等价性、Fuzz 安全性和分域 Test262 通过率锁死在最高标准之上。

## 二、核心设计与规范要求

1. **三浏览器 Baseline + Everyday-V8 兼容性达标**：
   - 运行 `./script/compatSync.js --refresh` 确认 `unmapped_bcd=0`、`unmapped_caniuse=0`。
   - 运行 `rejs_compat --all-features` 与 `--no-default-features --features snapshot`（iOS 无 JIT 构型）全量执行固定 SHA `test262` 与 `javascript-zoo/conformance/`：
     - `core >= 96.5%`、`rejs-jit` 相对解释器 **0 回归**、`wasm >= 98%`、`temporal >= 95%`、`intl >= 92%`。
2. **具体落地 `proptest` + `cargo-fuzz` + 差分预言机（`tests/prop_diff.rs`, `fuzz/`）**：
   - **`proptest`（进入 `./test.sh` 可复现回归种子）**：生成随机算术/位运算/浮点边界（`-0.0`/`NaN`/`i32::MIN`）/动态原型链/可调 `TypedArray` 脚本，断言 `rejs-interp` vs `rejs-jit`（**强制 `osr_threshold = 1` 激进触发 OSR！**）返回值按 **`Object.is` 逐位一致且异常构造函数名称一致**。
   - **`cargo-fuzz` 四大 Fuzz Target（含 ASan/UBSan 持续运行脚本）**：① 语法感知 JS 生成器；② 恶意截断/偏移变异 `.rjsb`；③ 复杂 `/v`/后行/修饰符正则；④ 宿主 C ABI（`rejs_eval`/`rejs_str_view`/`RejsInterceptor` + 高频 Minor GC）。确保 **零 panic、零段错误、零 ASan/UBSan 告警**。
3. **预检文档与示例同步（`./skill/doc.md`）**：检查 `rejs/Cargo.toml` 英文说明、`rejs/examples/` 与中文文档同步性，为 `079`/`080` 全栈夺冠最终文档生成做准备。

## 三、相对参考路径

- `./compat.nt`
- `./script/compatSync.js`
- `./skill/doc.md`
- `./skill/bench.md`
- `./issue/index.md`
- `../git/v8/test/fuzzer/`（Fuzz 目标集：解析/RegExp/JSON/Wasm 等的入口写法）
- `../git/v8/test/fuzzer/regexp.cc`（正则 Fuzz：模式生成 + 多引擎结果差分）
- `../git/v8/tools/clusterfuzz/js_fuzzer/`（JS 变异 Fuzz：模板/变异器/基准驱动）
- `../git/v8/src/flags/flag-definitions.h`（Fuzz 模式开关）
- `../git/v8/src/sandbox/bytecode-verifier.cc`（不可信字节码的校验：对照 `.rjsb` 截断/偏移变异）
- `../git/v8/test/unittests/regexp/regexp-fuzzer.cc`（正则 Fuzz 的单元测试入口）
- `../git/v8/test/unittests/wasm/`（Wasm 解码/验证的一致性测试样例）

## 四、验收标准与执行命令

1. `cargo run -p rejs_bench --bin rejs_compat -- --all-features` 输出全部子域达标且 0 JIT 回归。
2. `cargo test -p rejs_bench --test prop_diff` 与各 `cargo-fuzz` 短跑（每 Target `>= 60s` + ASan）零崩溃、零偏差。
3. `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
