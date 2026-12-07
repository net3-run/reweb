# 064 达标三浏览器基线 >=95% 通过率、全链路 Fuzz 与最终文档发布

目标包: `rejs_bench`, `rejs`, `rejs_capi`, `rejs_wasm`
目标文件: `bench/rejs_bench/test262-rejs.toml`, `rejs/i18n/zh/README.md`, `bench/rejs_bench/i18n/zh/README.md`
前置依赖: `061`, `062`, `063`

## 一、背景与动机

工程收口阶段需将语法语义兼容性稳定在可用阈值之上，并通过结构化 Fuzz 清除任何潜在解析崩溃、GC 悬垂指针或 C ABI 越界缺陷，同时先更新 `compat_matrix.nt` 核查零缺口，最终按 `./skill/doc.md` 完成性能报告与多语言文档准备。

## 二、核心设计与规范要求

1. **三浏览器 Baseline + Everyday-V8 兼容性封版**：
   - 运行 `./script/compatSync.js --refresh` 刷新最新 [../../compat_matrix.nt](../../compat_matrix.nt)，确认全部 `core`/`wasm`/`temporal`/`intl` 主流特性无未映射或遗漏项。
   - 运行 `rejs_compat --all-features` 全量执行 `test262-rejs.toml`（开启 `jit` + `wasm` + `temporal` + `intl`），要求总通过率 **>= 95.0%**；同时在 `--no-default-features` 核心配置下亦 >= 95.0%，并使 `diff_oracle` 对所有核心样本无静默不一致。
2. **全链路 Fuzzing 安全门禁**：
   - 针对 `rejs_parse`（畸形 UTF-8/深嵌套源码）、`rejs_bc`（恶意篡改 `.rjsb` 字节码）、`rejs_regex`（极端字符类与量词）、`rejs_gc`（压力分配与弱引用循环）、`rejs_capi`（C API 异常边界）连续跑 Fuzz 测试，做到 **零 panic、零段错误、零 ASan 告警**。
3. **多语言文档收口（遵循 `./skill/doc.md`）**：
   - 用最终真实采集的多平台（或全主机）评测数据重跑 `./bench/rejs_bench/bench/bench.js` 更新 `i18n/zh/bench/*.md` 与图表链接。
   - 检查 `rejs/Cargo.toml` 英文 `description`/`keywords`、`rejs/examples/` 可运行示例与中文文档一致性、极简 `pub` 接口。
   - 向用户汇报最终工作小结并请用户审阅后，再按 `./skill/doc.md` 执行 `i18n-site` 多语言翻译与 `bun x mdt` 生成 `README.md`。

## 三、相对参考路径

- `./compat.nt`
- `./script/compatSync.js`
- `./skill/doc.md`
- `./skill/bench.md`
- `./issue/index.md`

## 四、验收标准与执行命令

1. `cargo run -p rejs_bench --bin rejs_compat -- --all-features` 输出总通过率 >= 95.0%。
2. `./sh/clippy.sh` 与 `./test.sh` 全绿通过（含 `--no-default-features` 与 `--all-features` 全矩阵验证）。
3. 核对 `issue/todo/`、`issue/ing/`、`issue/done/` 已全部清零归档至 `issue/reviewed/`。
