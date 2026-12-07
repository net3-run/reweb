# 062 安装 action/s3up 依赖并实现 SVG 与 mdt 报告流水线

目标包: `rejs_bench`, `rejs`
目标文件: `package.json`, `action.js`, `bench/rejs_bench/Cargo.toml`, `bench/rejs_bench/bench/{bench.js,hostConf.js,hostCollect.js,svgGen.js,mdGen.js}`, `rejs/i18n/zh/README.md`, `bench/rejs_bench/i18n/zh/README.md`
前置依赖: `060`

## 一、背景与动机

严格遵循 `./skill/bench.md`、`./skill/js.md` 与 `./skill/doc.md` 规范。注意当前根 `package.json` 尚未安装 `@i18n.site/rs.action` 与 `@i18n.site/s3up`，且远端基准机可能未预安装 `libhermesvm`——默认 `action.js` 若硬开 `bench-hermes` 会导致远端编译失败。本单补全依赖并落地稳健的数据采集、SVG 与分层文档流水线。

## 二、核心设计与规范要求

1. **依赖、`Cargo.toml` 入口与 `action.js`**：
   - 执行 `bun i -D @i18n.site/rs.action @i18n.site/s3up` 补充工程工具依赖。
   - 核验 `bench/rejs_bench/Cargo.toml` 声明 `[[bench]] name = "main" path = "bench/main.rs" harness = false`。
   - 创建根目录 `action.js`：`package = "rejs_bench"`、`bench_name = "main"`、`profile = "bench"`、默认 `cargo_arg_li = ["--features", "bench-quickjs"]`（确保任何裸机无需额外预编 C++ 即可拉起稳定采集，`bench-hermes`/`bench-v8` 按环境探测或显式参数启用）。
2. **`bench.js`、`hostCollect.js` 与白底 SVG / 分层 `mdt` 渲染**：
   - `bench/rejs_bench/bench/{bench.js,hostConf.js,hostCollect.js}` 严格符合 `./skill/js.md`（无单字母变量、无 `class`、`_li` 复数后缀），内置 `parityAssert` 指纹门禁，数据写入 `bench/rejs_bench/bench/data/<host>.json`。
   - `svgGen.js`（白底高对比、图表英文字、alt 中文、`@i18n.site/s3up/svg.js`、`--offline`）与 `mdGen.js`（产出 `rejs_bench/i18n/zh/bench/{overview,detail}.md` 与 `rejs/i18n/zh/{bench,bench/detail}.md`）。
   - 初始化 `rejs/i18n/zh/README.md`（无安装步骤、概述前置、`--features`/`--no-default-features`（iOS 无 JIT 指南）与示例引用、末尾明细）。

## 三、相对参考路径

- `./skill/bench.md`
- `./skill/js.md`
- `./skill/doc.md`
- `./rejs/README.mdt`

## 四、验收标准与执行命令

1. 运行 `oxfmt --check bench/rejs_bench/bench/ action.js && oxlint bench/rejs_bench/bench/ action.js` 零警告通过。
2. 模拟数据验证 `./bench/rejs_bench/bench/bench.js --render --offline` 正常生成 `overview.md`/`detail.md`/SVG 并经 `bun x mdt` 渲染通过。
3. `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
