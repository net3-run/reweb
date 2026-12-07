# 034 实现全部 13 个 Proxy 陷阱与 Reflect 静态方法

目标包: `rejs_builtin`
目标文件: `crate/rejs_builtin/src/{proxy.rs,reflect.rs}`
前置依赖: `023`

## 一、背景与动机

现代前端响应式框架（Vue 3、MobX、测试框架 Mock、断言库）重度依赖 `Proxy` 与 `Reflect`。本单在 VM 对象分发慢路径中完整接入 `JsProxy`（与 `miniblink132` 的 DOM `ExoticInterceptor` 正交并存）并严格检查全部 ECMA-262 代理不变量（Invariant Checks），避免破坏不可配置/不可扩展对象的基本契约。

## 二、核心设计与规范要求

1. **`JsProxy` 数据结构与全部 13 个内部陷阱（`proxy.rs`）**：
   - `JsProxy { target: Option<Value>, handler: Option<Value> }`（撤销 `Proxy.revocable()` 后两字段置 `None`，后续任何操作立即抛 `TypeError`）。
   - 完整实现 13 个内部方法与对应的不变量校验：
     - `getPrototypeOf` / `setPrototypeOf` / `isExtensible` / `preventExtensions`
     - `getOwnPropertyDescriptor` / `defineOwnProperty` / `has` / `get` / `set` / `deleteProperty` / `ownKeys`
     - `apply`（仅当 `target` 可调用时代理本身才判定 `typeof === "function"`）与 `construct`（仅当 `target` 为构造器时可 `new`）。
   - `receiver` 正确透传（`Reflect.get(proxy, key, receiver)` 与原型链上命中 `Proxy` 时传入原始接收者）。
2. **`Reflect` 命名空间对象（`reflect.rs`）**：
   - 实现全部 13 个 `Reflect.*` 静态方法（`apply`/`construct`/`defineProperty`/`deleteProperty`/`get`/`getOwnPropertyDescriptor`/`getPrototypeOf`/`has`/`isExtensible`/`ownKeys`/`preventExtensions`/`set`/`setPrototypeOf`），直接复用底层通用对象内部操作函数，避免与 `Proxy` 默认转发分支代码重复。

## 三、相对参考路径

- `./crate/rejs_builtin/src/`
- `./skill/rust.md`
- `../git/quickjs/quickjs.c`
- `../git/hermes/lib/VM/JSProxy.cpp`

## 四、验收标准与执行命令

1. 单元测试验证：Vue 风格深层响应式 Proxy getter/setter + `Reflect.get/set(target, key, receiver)`、`Proxy.revocable().revoke()` 拦截、全部不变量报错用例（如不可配置只读属性 `get` 返回不同值抛 `TypeError`、`ownKeys` 遗漏不可配置键报错）、以及 `typeof new Proxy(() => {}, {}) === "function"`。
2. 运行 `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
