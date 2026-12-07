# 038 实现 ES Module、实时绑定、TLA 与 Import Attributes

目标包: `rejs_bc`, `rejs_vm`
目标文件: `crate/rejs_vm/src/module.rs`
前置依赖: `037`

## 一、背景与动机

现代前端代码与测试套件以 ES Module 为主流入口。QuickJS 内置了规范一致的 `JSModuleDef` 解析与循环链接，但缺少最新三大浏览器共同支持的 Import Attributes（`import x from "./a.json" with { type: "json" }`）与 JSON 模块原生支持。本单实现完整的 ESM 图加载、实时引用绑定（Live Bindings）、Top-Level `await` 与可插拔宿主加载器 trait。

## 二、核心设计与规范要求

1. **宿主模块加载契约（零 `dyn` 泛型或注册函数指针）**：
   - 定义 `ModuleLoader` trait：`normalize(base_name, spec, attr_li)` 与 `load(canonical_name, attr_li) -> Result<ModuleSource>`（支持 JS 源码、`.rjsb` 预编译包、JSON 文本及原生 C/Rust 合成模块 `NativeModule`）。
2. **两阶段静态链接与实时绑定（Live Indirect Cell）**：
   - 模块导出与导入不拷贝值，而是通过共享 `ExportCell { value: Value, initialized: bool }`（驻留于模块记录并受 GC 追踪）间接读写，支持任意环形依赖下导出变量的实时同步与 TDZ 未初始化报错。
   - 完整实现：`export default`、`export { a as b }`、`export * from`（含冲突歧义检查）、`export * as ns from`、`import * as ns`（不可扩展延迟命名空间异类对象 `ModuleNamespace`）、`import.meta`（可配置填充 `url`/`resolve`）。
3. **Top-Level `await`（TLA）与动态 `import()`**：
   - 模块图按后序拓扑排序异步求值，含 TLA 的模块返回内部异步状态 `Promise` 并阻塞其下游依赖模块的求值启动（按规范支持独立兄弟分支并行）。
   - 动态 `import(specifier, options)` 解析 `options?.with` 属性并在 `JobQueue` 异步加载求值后兑现命名空间对象。
4. **ES2025 JSON Modules**：
   - 遇到 `with { type: "json" }` 时调用 `rejs_builtin::json_parse` 单遍解析生成默认导出只读模块，禁止将 JSON 当作可执行脚本求值。

## 三、相对参考路径

- `./crate/rejs_vm/src/`
- `./skill/rust.md`
- `../git/quickjs/quickjs.c`

## 四、验收标准与执行命令

1. 单元测试覆盖：A<->B 循环导入实时变量更新、导出重名冲突报 `SyntaxError`、TLA 异步初始化阻塞上游模块、动态 `import()` 失败拒绝、`import data from "x.json" with { type: "json" }`、`ModuleNamespace` 键字典序排序与只读检验。
2. 运行 `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
