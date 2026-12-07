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
   - 定义基于**静态函数指针 + opaque 上下文结构体**的 `ConsoleSink`（**严禁 `Box<dyn ConsoleSink>`！**），实现 `console.{log,warn,error,info,debug,assert,time,timeEnd}` 与全局 `print` 绑定（方便独立 JSShell 与 `zoo.js.org` 跑分套件统一调用）；可选扩展对齐 V8 `Console`（`dir`、`trace` 复用 `021` 栈解码、`group`/`groupCollapsed`/`groupEnd`、`count`/`countReset`、`timeLog`、`clear`）。
3. **注册 `BuiltinHookTable` 与 L5 可选扩展入口（`lib.rs`）**：
   - 提供公开入口 `install_builtin(vm: &mut Vm, realm: RealmId)`：同时注册 `rejs_vm::BuiltinHookTable` 所需钩子（如供 `038` `with { type: "json" }` 模块加载器回调的 `json_parse_module`——这是 rejs 自有扩展，V8 只实现 import attributes 而无 JSON/文本模块，对应机制为 `SyntheticModule`；保留该钩子是为了彻底避免 `rejs_vm -> rejs_builtin` 反向依赖！）与 `global` 挂载函数，供 `030`..`034`、`rejs_wasm`/`rejs_temporal`/`rejs_intl` 独立复用。

## 三、相对参考路径

- `./crate/rejs_builtin/src/`
- `./skill/rust.md`
- `../git/v8/src/init/bootstrapper.cc`（`Genesis`：原型拓扑创建、内建函数安装、空上下文与 Realm 隔离）
- `../git/v8/src/init/bootstrapper.h`（`Genesis` 构造签名：全量/快照/空上下文来源）
- `../git/v8/src/builtins/builtins-definitions.h`（`BUILTIN_LIST` 宏：全量内建的名称/参数个数/实现类型静态描述表）
- `../git/v8/src/builtins/builtins.cc`（按名称/索引查内建）
- `../git/v8/src/builtins/builtins.h`（`Builtins` 接口）
- `../git/v8/src/builtins/builtins-descriptors.h`（内建描述符结构：对照 `#[js_builtin]` 生成的 `const` 描述表）
- `../git/v8/src/roots/roots.h`（根对象清单：预定义字符串/符号/`undefined` 等 O(1) 固定槽）
- `../git/v8/src/objects/contexts.h`（`NATIVE_CONTEXT_FIELDS`：每 Realm 内建对象/原型/Protector 的固定槽）
- `../git/v8/src/objects/templates.h`（`FunctionTemplateInfo`/`ObjectTemplateInfo`：原生函数与类的静态模板）
- `../git/v8/src/objects/templates.cc`（模板实例化为 JS 函数/对象的流程）
- `../git/v8/src/builtins/builtins-console.cc`（`console.*` 到 Console 委托的静态分派）
- `../git/v8/src/builtins/console.tq`（`console` 各方法的 Torque 包装）
- `../git/v8/src/init/setup-isolate-full.cc`（无快照时的全量内建装配路径）
- `../git/v8/src/execution/protectors.cc`（Protector 单元的初始状态设置）
- `../git/brimstone/src/js/runtime/intrinsic_builder.rs`
- `../git/brimstone/src/js/runtime/realm.rs`

## 四、验收标准与执行命令

1. 单元测试覆盖：连续创建 1000 个独立 `Realm` 耗时统计与相互隔离验证（修改 Realm A 原型不影响 Realm B）、`BuiltinHookTable::json_parse_module` 可从 `rejs_vm` 侧无环调用、自定义 `ConsoleSink`（零 `dyn`）准确接收 `console.log` 输出。
2. 运行 `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
