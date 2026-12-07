# 038 实现 ES Module、实时绑定、TLA 与 Import Attributes（json/text）

目标包: `rejs_bc`, `rejs_vm`
目标文件: `crate/rejs_bc/src/module.rs`, `crate/rejs_vm/src/module.rs`
前置依赖: `037`

## 一、背景与动机

现代 JS 与三浏览器基线要求完整的 ES Module 图加载、循环实时绑定、TLA，以及三大浏览器均已落地的 Import Attributes：**`with { type: "json" }` 与 `with { type: "text" }`**，并明确加载器瞬态错误不得污染模块缓存。V8 引擎本身只实现 import attributes 语法与 `SyntheticModule` 宿主合成模块机制（JSON/Text 模块的加载在 Chromium 侧完成），因此 `json`/`text` 模块对齐 V8 的 `SyntheticModule` 建模：宿主解析 → 合成模块 → 只读默认导出。本单通过零-`dyn` `BuiltinHookTable::json_parse_module` 无环集成 JSON 模块，严禁 `rejs_vm` 反向依赖 `rejs_builtin`。

## 二、核心设计与规范要求

1. **零 `dyn` 宿主模块加载契约**：
   - 使用静态函数指针 + opaque 结构体定义 `ModuleLoaderHook`（禁用 `Box<dyn ModuleLoader>`！）：`normalize` 与 `load` 支持 JS 源码、`.rjsb`、JSON/Text 原文及合成模块 `NativeModule`。
   - **规范缓存语义（`http_errors_not_cached`）**：宿主 I/O 瞬态读取失败时不得将失败记录写入永久失败缓存，允许后续重试加载；仅规范化的 JS 求值阶段错误按规范记录模块状态。
2. **两阶段静态链接、实时绑定与 TLA**：
   - `ExportCell` 受 GC 扫描，支持循环实时同步与 TDZ；完整支持各类 `export`/`import`、`ModuleNamespace` 延迟有序键及 `import.meta`。
   - 依赖 `036` `promise_core` 实现后序拓扑异步求值 TLA 与 `import(specifier, { with })`。
3. **Import Attributes（`json` + `text` 模块）**：
   - `with { type: "json" }` 调用 `vm.builtin_hook.json_parse_module` 单遍解析为只读默认导出（零循环依赖，禁止作为脚本执行）。
   - **`with { type: "text" }`**（三浏览器标准）：将 UTF-8 源文本直接生成仅含 `export default <String>` 的合成只读模块；未知 `type` 属性按规范拒载。

## 三、相对参考路径

- `./crate/rejs_vm/src/`
- `./skill/rust.md`
- `../git/v8/src/objects/module.h`（`Module` 基类：状态、请求模块表、异常与导出表接口）
- `../git/v8/src/objects/module.cc`（模块状态机与 `JSModuleNamespace` 命名空间对象：导出绑定的实时读取与键排序）
- `../git/v8/src/objects/source-text-module.h`（`SourceTextModule`：导出种类）
- `../git/v8/src/objects/source-text-module.cc`（`ResolveExport`/`Instantiate`/`RunInitializationCode`/`ExecuteAsyncModule`：链接、循环实时绑定与 TLA 的异步依赖排序）
- `../git/v8/src/objects/synthetic-module.h`（`SyntheticModule`：非 JS 源模块的合成导出 = 对照 JSON/text 模块）
- `../git/v8/src/objects/synthetic-module.cc`（`SyntheticModule` 的导出设置/实例化/求值）
- `../git/v8/src/ast/modules.h`（`SourceTextModuleDescriptor`：导入/导出说明符与属性）
- `../git/v8/src/parsing/import-attributes.cc`（Import Attributes 的解析与键/类型校验）
- `../git/v8/src/interpreter/bytecode-generator.cc`（模块变量指令：模块变量读写与命名空间加载）
- `../git/v8/src/runtime/runtime-module.cc`（模块运行时入口）
- `../git/v8/include/v8-script.h`（宿主模块加载契约：`HostImportModuleDynamicallyCallback` 与 `v8::Module` API）
- `../git/v8/src/d8/d8.cc`（d8 的模块解析/加载回调实现：对照 `ModuleLoaderHook`）
- `../git/v8/src/builtins/builtins-async-module.cc`（TLA 模块求值结果包装为 Promise）
- `../git/brimstone/src/js/runtime/module/`

## 四、验收标准与执行命令

1. 单元测试覆盖：A<->B 循环实时绑定、`TLA` 上下游时序、`with { type: "json" }` 与 `with { type: "text" }`、未知 `type` 拒载、`load` 首次返回 I/O 失败不污染缓存二次成功加载。
2. 运行 `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
