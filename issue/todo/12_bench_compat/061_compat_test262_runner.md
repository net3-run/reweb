# 061 实现 compat.nt 驱动的 3 层兼容评测与差分预言机

目标包: `rejs_bench`
目标文件: `bench/rejs_bench/src/bin/{rejs_compat.rs,diff_oracle.rs}`, `bench/rejs_bench/test262-rejs.toml`
前置依赖: `059`

## 一、背景与动机

遵循用户指示“不追求完美实现冷门历史语法，但需覆盖日常 V8 绝大部分并对齐三大主流浏览器 Baseline（包括 `wasm`、`temporal`、`intl` 等可选特性）”。本单将 [../../../compat.nt](../../../compat.nt) 与 [../../compat_matrix.nt](../../compat_matrix.nt) 直接接入 Rust 测试跑道，构建 3 层自动化兼容性评测工具，量化给出各特性域通过率与回归告警。

## 二、核心设计与规范要求

1. **Tier A：Everyday-V8 + 3-Browser Baseline `test262` 运行器（`rejs_compat.rs` + `test262-rejs.toml`）**：
   - 参考 `../git/quickjs/run-test262.c` 与 `../git/quickjs/test262.conf`，编写并发多线程（测试运行器允许线程池隔离单测）`test262` 解析执行器：读取测试文件 YAML Frontmatter（`negative`/`flags`/`includes`/`features`），注入 harness（`assert.js`/`sta.js`），单用例设硬超时（如 2s 防无限循环）与栈/内存隔离。
   - `test262-rejs.toml` 分组定义：
     - `core`（ES5–ES2026 语言、表达式、语句、类、闭包、Promise、ESM、Builtins、RegExp）
     - `wasm`（WebAssembly JS-API 套件，开启 `wasm` 时自动跑）
     - `temporal`（`built-ins/Temporal/**`，开启 `temporal` 时自动跑）
     - `intl`（`intl402/**`，开启 `intl` 时自动跑）
     - 显式 `exclude` 列表（仅含已决策放弃的 Annex B HTML 包装、非严格 `arguments` 映射、过时 `escape` 等）。
   - 输出分域统计 JSON + Markdown 摘要，并与基线快照比对检测任何新退化。
2. **Tier B：自动差分预言机（`diff_oracle.rs`）**：
   - 支持将目录/Fuzz 语料或 [../../compat_matrix.nt](../../compat_matrix.nt) 中抽样脚本同时投喂 `rejs`（解释器 & JIT）、QuickJS 与 V8（`d8`/Bun），比对标准输出、返回值类型与异常名称，发现静默语义偏差立即落盘最小复现 `.js` 用例。
3. **Tier C：主流前端与 `miniblink132` 真实脚本冒烟集**：
   - 收录常用真实 JS 片段（如轻量响应式框架、JSON Schema、URL/日期解析、Markdown 解析器等纯 JS 算法脚本）作为零 Node 依赖真实生态冒烟门禁。

## 三、相对参考路径

- `./bench/rejs_bench/`
- `./compat.nt`
- `./issue/compat_matrix.nt`
- `../git/quickjs/run-test262.c`
- `../git/quickjs/test262.conf`

## 四、验收标准与执行命令

1. 运行 `cargo run -p rejs_bench --bin rejs_compat -- --smoke` 在内置测试样本上输出各域通过率 JSON 报表，确认 `test262-rejs.toml` 与 `issue/compat_matrix.nt` 路由同步无遗漏。
2. `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
