# 080 实现 4 类快照测试、Fuzzilli 差分模糊测试与多语言文档终验发布

目标包: `rejs`, `rejs_opt`, `rejs_bench`
目标文件: `tests/snapshot/`, `bench/rejs_bench/fuzzilli/`, `rejs/README.mdt`, `rejs/i18n/`
前置依赖: `064`, `076`, `079`

## 一、背景与动机

在达到 `zoo.js.org` 双榜第一之后，工程发布必须用极端严格的回归防护网与专业的多语言文档收口：吸收 `../git/brimstone/tests/{snapshot,fuzz}/` 的成熟工程实践，建设 4 类可读文本快照回归测试与覆盖率引导 **Fuzzilli** 差分模糊测试，并严格按照 `./skill/doc.md` 与 `./skill/bench.md` 完成实测 SVG 报表更新、用户审阅与 `i18n-site` + `mdt` 全仓归档。

## 二、核心设计与规范要求

1. **4 类快照测试体系（`tests/snapshot/`）**：
   - 参考 `../git/brimstone/tests/snapshot/` 设立确定性快照门禁：`Parser AST`、`Bytecode ISA + Quickening`、`rejs_opt CFG-SSA IR`（确保不意外退化掉关键内联/BCE/标量替换！）与 `RegExp 字节码 + 预过滤器` 快照，任何非预期退化立刻在 CI 报错。
2. **Fuzzilli 覆盖率引导差分模糊测试桥（`bench/rejs_bench/fuzzilli/`）**：
   - 在 `rejs` CLI 增加受特性控制的 `fuzzilli` REPRL 共享内存覆写接口，对接 Fuzzilli 生成复杂面向对象、原型污染、`try/finally`、Proxy、`Resizable TypedArray` 与循环逃逸程序，开启 **解释器 vs Tier-2 vs Tier-3 `rejs_opt`（强制 `osr_threshold = 1`）+ `gc-stress`** 三方差分 Oracle，连续验证 **24 小时零崩溃、零断言触发、零误优化差异**！
3. **最终兼容度、性能报表与多语言文档收口（遵循 `./skill/doc.md` & `./skill/bench.md`）**：
   - 以最新全特性实测（含 Track A iOS 无 JIT 与 Track B V8 冠军对比图、冷启动、RSS 与 C ABI 数据）重跑 `./bench/rejs_bench/bench/bench.js` 更新全部 SVG（`@i18n.site/s3up/svg.js`）与 `bench/detail.md`。
   - 核查 `rejs/Cargo.toml`（英文）、`rejs/examples/` 与中文 `rejs/i18n/zh/README.md` 同步一致；经用户确认后执行 `i18n-site` 多语言翻译与 `bun x mdt` 生成最终 `README.md`。
   - 确认 `rejs_compat --all-features` 与 `--no-default-features --features snapshot` 均达标 `>= 96.5%`（`jit`/`opt-jit` 0 回归），且全部 `issue/todo/`、`issue/ing/`、`issue/done/` 清零归档至 `issue/reviewed/`。

## 三、相对参考路径

- `./skill/doc.md`
- `./skill/bench.md`
- `./skill/rust.md`
- `../git/v8/src/fuzzilli/fuzzilli.cc`（`Fuzzilli` REPRL 循环：初始化/执行/崩溃与打印协议实现）
- `../git/v8/src/fuzzilli/fuzzilli.h`（REPRL 接口：共享内存文件描述符与结果位）
- `../git/v8/src/fuzzilli/cov.cc`（覆盖率反馈：插桩回调与位图写入）
- `../git/v8/src/fuzzilli/cov.h`（覆盖率位图接口）
- `../git/v8/test/fuzzilli/`（Fuzzilli 模式下的回归测试样例）
- `../git/v8/test/fuzzer/`（解析/RegExp/JSON 等 Fuzz 目标的入口写法）
- `../git/v8/tools/clusterfuzz/js_fuzzer/`（JS 变异 Fuzz 框架：多引擎差分预言机）
- `../git/v8/src/interpreter/interpreter-generator.cc`（解释器/基线/Maglev 三层差分的语义基准）
- `../git/v8/test/unittests/snapshot/serialize-unittest.cc`（快照序列化一致性测试）
- `../git/v8/src/maglev/maglev-graph-printer.cc`（IR 文本打印：快照测试的稳定输出基础）
- `../git/brimstone/tests/snapshot/`
- `../git/brimstone/tests/fuzz/`

## 四、验收标准与执行命令

1. 运行 4 类快照测试全绿、Fuzzilli 短跑回归无报错、`rejs_compat --all-features` >= 96.5%（0 优化偏差）。
2. `./sh/clippy.sh`、`./test.sh` 与全部 `--no-default-features` / `--no-default-features --features snapshot` / `--all-features` 特性矩阵全部零告警通过。
3. 验证 `issue/` 下全部任务卡片（81/81）已按四态闭环归档至 `issue/reviewed/`。
