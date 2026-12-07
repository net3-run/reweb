# 028 实现 Realm 原型快速引导、globalThis 与可选扩展注册入口

目标包: `rejs_builtin`
目标文件: `crate/rejs_builtin/src/{lib.rs,global.rs,init.rs}`
前置依赖: `023`, `024`, `025`, `026`, `027`

## 一、背景与动机

在多标签页、多 iframe 与多测试上下文（如 test262 每个用例新建一个 Realm）中，上下文创建时间直接决定冷启动与测试吞吐。本单实现 `install_builtin(&mut Vm, realm_id)`，一次初始化内建构造器、原型与属性描述符表，并将全局创建耗时压至 **< 50 µs**，同时为 `rejs_wasm`、`rejs_temporal`、`rejs_intl` 预留轻量静态插件式注册钩子。

## 二、核心设计与规范要求

1. **快路径 Realm 初始化（`init.rs`）**：
   - 将全部内建原生函数元信息与常量属性编码为编译期 `const` 静态描述数组（借鉴 QuickJS `JSCFunctionListEntry` 静态表思想，零临时 `String` 分配）。
   - 按拓扑顺序创建原型对象并直接登记到 `Realm` 固定槽位表（`Object.prototype` -> `Function.prototype` -> 其余所有构造器与原型），同步设置 `is_std_array_proto`、`Shape` 与不可写/不可配置属性标志。
   - 预留可选快速空上下文分支（对应 `miniblink132` 的 `JS_SetIsEmptyContext`，允许按需跳过非必要内建对象）。
2. **`globalThis` 与核心全局属性（`global.rs`）**：
   - 挂载 `globalThis`、`undefined`、`NaN`、`Infinity`、`eval`、`isNaN`、`isFinite`、`parseInt`、`parseFloat`、`encodeURI*`/`decodeURI*`、`Object`、`Function`、`Array`、`String`、`Number`、`Boolean`、`Symbol`、`Math`、`JSON`、`Error` 等全部核心全局属性。
   - 挂载轻量可插拔 `console`（默认输出至标准输出或用户注入的 `ConsoleSink` 回调，支持 `log`/`warn`/`error`/`info`/`debug`/`assert`/`time`/`timeEnd`，便于 `miniblink132` / Tauri 宿主重定向日志）。
3. **扩展内建包注册契约（`lib.rs`）**：
   - 提供公开无锁入口 `install_builtin(vm: &mut Vm, realm: RealmId)` 与原生函数注册辅助宏/结构体，供 `030`..`034`（扩展内建）以及 L5 可选包（`rejs_wasm`、`rejs_temporal`、`rejs_intl`）在各自的 `install_*` 中零耦合挂载到目标 `Realm`。

## 三、相对参考路径

- `./crate/rejs_builtin/src/`
- `./skill/rust.md`
- `../git/quickjs/quickjs.c`

## 四、验收标准与执行命令

1. 单元测试验证：连续创建 1000 个独立 `Realm` 测得平均创建时间 < 50 µs、两 `Realm` 原型相互隔离（修改 Realm A 的 `Array.prototype` 不影响 Realm B）、自定义 `ConsoleSink` 准确捕获 `console.log` 参数。
2. 运行 `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
