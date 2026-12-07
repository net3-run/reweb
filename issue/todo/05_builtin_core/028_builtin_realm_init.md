# 028 实现 Realm 原型快速引导、BuiltinHookTable 与零-dyn ConsoleSink

目标包: `rejs_builtin`
目标文件: `crate/rejs_builtin/src/{lib.rs,global.rs,init.rs}`
前置依赖: `023`, `024`, `025`, `026`, `027`

## 一、背景与动机

在多测试上下文（如 test262）及未启用预烘焙快照（`--no-default-features`）的场景下，新建 `Realm` 的速度与扩展解耦高度依赖静态内建描述符表与无环 Hook 注册机制。本单以零 `dyn` 函数指针与 `#[js_builtin]` 静态描述符表引导全套内建并向 `rejs_vm` 注入 `BuiltinHookTable`（后续由 `068` 在此基础上生成 `< 50 µs` 编译期启动堆快照）。

## 二、核心设计与规范要求

1. **快路径 Realm 初始化与静态描述符（`init.rs`）**：
   - 利用 `065` `#[js_builtin]` 生成零堆分配 `const` 静态函数/属性描述表，按拓扑创建原型并写入 `Realm` 固定 `RealmIntrinsic` 槽位（`018`），同步标记 `NoElementsProtector` 与 `ValidityCell`。
   - 支持可选空上下文配置 `RealmOpt::empty`（彻底剥离 QuickJS `JS_SetIsEmptyContext` 命名，供宿主要求轻量纯作用域场景使用）。
2. **`globalThis`、全局符号与零-`dyn` `ConsoleSink`（`global.rs`）**：
   - 挂载全部 ES2026 核心全局对象与全局函数，确保 `Number.parseInt === globalThis.parseInt` / `Number.parseFloat === globalThis.parseFloat`。
   - 定义基于**静态函数指针 + opaque 上下文结构体**的 `ConsoleSink`（**严禁 `Box<dyn ConsoleSink>`！**），实现 `console.{log,warn,error,info,debug,assert,time,timeEnd}` 与全局 `print` 绑定（方便独立 JSShell 与 `zoo.js.org` 跑分套件统一调用）。
3. **注册 `BuiltinHookTable` 与 L5 可选扩展入口（`lib.rs`）**：
   - 提供公开入口 `install_builtin(vm: &mut Vm, realm: RealmId)`：同时注册 `rejs_vm::BuiltinHookTable` 所需钩子（如供 `038` `with { type: "json" }` 模块加载器回调的 `json_parse_module`，彻底避免 `rejs_vm -> rejs_builtin` 反向依赖！）与 `global` 挂载函数，供 `030`..`034`、`rejs_wasm`/`rejs_temporal`/`rejs_intl` 独立复用。

## 三、相对参考路径

- `./crate/rejs_builtin/src/`
- `./skill/rust.md`
- `../git/brimstone/src/js/runtime/intrinsic_builder.rs`
- `../git/brimstone/src/js/runtime/realm.rs`

## 四、验收标准与执行命令

1. 单元测试覆盖：连续创建 1000 个独立 `Realm` 耗时统计与相互隔离验证（修改 Realm A 原型不影响 Realm B）、`BuiltinHookTable::json_parse_module` 可从 `rejs_vm` 侧无环调用、自定义 `ConsoleSink`（零 `dyn`）准确接收 `console.log` 输出。
2. 运行 `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
