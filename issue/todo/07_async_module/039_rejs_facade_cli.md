# 039 实现 rejs Rust 极简安全门面、rejs REPL 与 rejsc 预编译器

目标包: `rejs`
目标文件: `rejs/src/{lib.rs,engine.rs,ctx.rs,val.rs,module.rs,error.rs}`, `rejs/src/bin/{rejs.rs,rejsc.rs}`
前置依赖: `028`, `038`

## 一、背景与动机

`rejs` crate 是面向 Rust 开发者（例如未来 Tauri 集成或独立脚本宿主）以及独立可执行工具的主入口。按 `./skill/doc.md` 与 `./skill/rust.md` 要求，对外接口必须极简高内聚、禁止通配二次导出，并按 Cargo 特性开关装配 `jit`、`wasm`、`wasm-winch`、`temporal`、`intl` 等可选高阶模块。

## 二、核心设计与规范要求

1. **Rust 门面 API 设计（禁止导出冗余内部细节）**：
   - `Engine`（对应 `Vm`）：构建选项 `EngineOpt { mem_limit, stack_limit, gc_threshold, enable_jit, enable_wasm }`，`new_context() -> Result<Context>`，`run_gc()`，`run_pending_jobs()`。
   - `Context<'a>` / `RuntimeContext`：自动调用 `rejs_builtin::install_builtin` 并按开启的 Cargo Feature 自动挂载 `rejs_wasm::install_wasm` / `rejs_temporal::install_temporal` / `rejs_intl::install_intl` / `rejs_jit` 钩子。提供 `eval(&mut self, src: &str, name: &str) -> Result<OwnedVal>`、`eval_bundle(&mut self, rjsb: &[u8]) -> Result<OwnedVal>`、`compile(&self, src: &str, name: &str) -> Result<Vec<u8>>`、`set_global_fn`、`global()`。
   - `OwnedVal`（自动向内部 Root 栈登记或句柄化的安全返回值封装，支持常用 Rust 基本类型互转 `TryFrom`/`Into`）。
   - 配置精确 `features`：`default = ["jit", "wasm", "temporal"]`、`wasm-winch`、`intl`、`intl-compiled-data`、`intl-external-data`、`full = ["jit", "wasm", "temporal", "intl"]`、`tail-call`。
2. **CLI 二进制程序**：
   - `rejs`：支持执行 `.js`/`.mjs`/`.rjsb` 文件、`-e/--eval`、`-m/--module`、`--no-jit`、`--dump-bytecode`、`--gc-stats` 与轻量交互式 REPL。
   - `rejsc`：离线编译 `.js`/`.mjs` 为紧凑零拷贝 `.rjsb` 字节码文件（含字符串重叠打包统计输出）。

## 三、相对参考路径

- `./rejs/src/`
- `./skill/rust.md`
- `../git/quickjs/qjs.c`
- `../git/quickjs/qjsc.c`

## 四、验收标准与执行命令

1. 分别验证 `--no-default-features`、默认特性与 `--all-features`（先以空桩验证未就绪可选包特征条件编译或按拓扑顺序集成）编译无告警。
2. 集成测试（置于 `rejs/tests/`）：通过 `rejsc` 编译包含闭包/模块/正则的脚本为 `.rjsb`，再由 `rejs` 加载执行比对输出；验证内存限制、中断超时与异常栈格式化。
3. 运行 `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
