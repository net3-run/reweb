# 062 实现 action.js、bench.js 调度脚本、SVG 生成与 mdt 文档流水线

目标包: `rejs_bench`, `rejs`
目标文件: `action.js`, `bench/rejs_bench/bench/{bench.js,hostConf.js,svgGen.js,mdGen.js}`, `rejs/i18n/zh/README.md`, `bench/rejs_bench/i18n/zh/README.md`
前置依赖: `060`

## 一、背景与动机

严格落地仓库既有的 [../../../skill/bench.md](../../../skill/bench.md)、[../../../skill/js.md](../../../skill/js.md) 与 [../../../skill/doc.md](../../../skill/doc.md) 规范，实现一键采集本机及远程硬件实机性能数据、校验 `parity` 指纹、生成白底高对比度 SVG 图表并上传、以及按 `mdt` 递归包含规范（概述前置、明细置末）产出中文基准文档骨架。

## 二、核心设计与规范要求

1. **配置与实机调度（`action.js` & `bench/bench.js`）**：
   - 在仓库根目录创建 `action.js` 配置 `bench` 路由（`package = "rejs_bench"`、`bench_name = "main"`、`profile = "bench"`、`cargo_arg_li = ["--features", "bench-quickjs,bench-hermes"]`）。
   - `bench/rejs_bench/bench/bench.js`（严格遵守 `./skill/js.md`）调用 `@i18n.site/rs.action/run/bench.js`（`benchRun`），支持 `--all`、`--local`、`--host`、`--render`、`--offline`、`--timeout`；合并数据时使用 `parityAssert` 强制校验等价指纹。
   - 原始采集结果持久化至 `bench/rejs_bench/bench/data/<host>.json`。
2. **SVG 与分层 Markdown 渲染（`svgGen.js`, `mdGen.js`）**：
   - `svgGen.js`：白底、高对比度、无多余网格线，图表文字用英文，Markdown 图片 `alt` 用中文，通过 `@i18n.site/s3up/svg.js` 上传（`--offline` 复用已有链接）。
   - `mdGen.js`：分别为 `rejs_bench` 产出 `i18n/zh/bench/{overview.md,detail.md}`，为 `rejs` 产出 `rejs/i18n/zh/{bench.md,bench/detail.md}`，满足 `mdt` 多语言 include 无语言目录硬编码规则。
3. **README 规范初始化**：
   - `rejs/i18n/zh/README.md` 按 `./skill/doc.md` 编写：无安装步骤、产品概述 -> `${ ./bench.md }` -> 接口与使用示例（同步 `rejs/examples/`）-> 末尾 `## 性能评测明细` + `${ ./bench/detail.md }`。

## 三、相对参考路径

- `./skill/bench.md`
- `./skill/js.md`
- `./skill/doc.md`
- `./rejs/README.mdt`

## 四、验收标准与执行命令

1. 运行 `oxlint bench/rejs_bench/bench/*.js` 零警告零错误通过。
2. 模拟数据验证 `./bench/rejs_bench/bench/bench.js --render --offline` 成功产出合法 `overview.md` / `detail.md` / SVG 文件并通过 `bun x mdt` 预览渲染。
3. `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
