# 061 实现固定 SHA Test262、javascript-zoo/conformance 与差分预言机

目标包: `rejs_bench`
目标文件: `bench/rejs_bench/src/bin/{rejs_compat.rs,diff_oracle.rs}`, `bench/rejs_bench/test262-rejs.toml`, `bench/rejs_bench/install_test262.sh`
前置依赖: `059`

## 一、背景与动机

单一笼统的“总通过率 >= 95%”容易被海量简单语言用例掩盖核心子系统（如 `RegExp`/`Promise`/`Temporal`/`JIT`）的集中失败，且上游 `tc39/test262` 未固定 Commit SHA 会破坏多机对比可复现性。本单固定 `test262` 上游版本，接入 [ivankra/javascript-zoo](https://github.com/ivankra/javascript-zoo) 的 `conformance/`（`es1..es5` + `compat-table`）并细化分域及特征回归红线。

## 二、核心设计与规范要求

1. **Tier A：固定 SHA Test262 + `javascript-zoo/conformance/` 运行器（`rejs_compat.rs`）**：
   - 新增 `install_test262.sh`：拉取并锁定明确 **`tc39/test262` Commit SHA**（支持 `TEST262_DIR` 环境变量）；同时支持一键拉取运行 `ivankra/javascript-zoo` 的 **`conformance/`（`es1`..`es5` 与 `compat-table/` ES6–ESNext/Intl）** 计分。
   - `test262-rejs.toml` 分域配置与显式标注排除原因（严禁无标注跳过；宿主 Worker API `js-modules-workers` 显式归属浏览器宿主排除）：
     - `language/*` **`>= 96.5%`**、`built-ins/*` **`>= 95.5%`**、`RegExp` **`>= 95.0%`**、`Promise/async` **`>= 97.0%`**、`module-code` **`>= 95.0%`** -> 核心加权总通过率 **`>= 96.5%`**；
     - `rejs-jit`（及后续 `rejs-opt`）相对解释器 **`0 回归`**；
     - `wasm` **`>= 98.0%`**、`temporal` **`>= 95.0%`**、`intl` **`>= 92.0%`**。
2. **Tier B：3 层等价差分预言机（`diff_oracle.rs`）**：
   - 将脚本并行投喂 `rejs-interp`、`rejs-jit`（+ `rejs-opt`）与 QuickJS / V8（`d8`/Bun），严格比对 stdout、`Object.is` 返回值与异常构造函数名称，自动收敛保存最小复现 `.js` 用例。
3. **Tier C：主流前端真实纯 JS 脚本冒烟集**（轻量响应式框架、JSON Schema、URL/日期/Markdown 解析）。

## 三、相对参考路径

- `./bench/rejs_bench/`
- `./compat.nt`
- `./issue/compat_matrix.nt`
- `../git/v8/test/test262/`（test262 套件的接入配置：`testcfg.py`、特性到标志映射与状态清单）
- `../git/v8/test/mjsunit/testcfg.py`（测试套件配置样例：文件发现/标志/失败清单格式）
- `../git/v8/tools/testrunner/`（测试运行器：结果序列化、变体与期望文件匹配）
- `../git/v8/test/mjsunit/mjsunit.js`（断言库：差分预言机可复用的输出约定）
- `../git/v8/test/message/`（错误消息期望测试：按异常类型组织的用例）
- `../git/brimstone/tests/test262/`
- `../git/quickjs/run-test262.c`

## 四、验收标准与执行命令

1. 运行 `cargo run -p rejs_bench --bin rejs_compat -- --smoke` 输出分域通过率 JSON 且与 `compat_matrix.nt` 路由同步。
2. `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
