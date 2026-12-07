# 034 实现 Proxy 与 Reflect 薄 JS 绑定

目标包: `rejs_builtin`
目标文件: `crate/rejs_builtin/src/{proxy.rs,reflect.rs}`
前置依赖: `020`, `023`

## 一、背景与动机

ECMA-262 的 `JsProxy` 细胞与 13 项内部 MOP 方法及陷阱/不变量分发引擎分别已于 `010`（`rejs_object::special`）与 `020`（`rejs_vm::{mop, proxy_ops}`）无环落地。本单仅在 `rejs_builtin` 提供轻薄、遵守 `HandleScope` 根保护的 `Proxy` 构造器、`Proxy.revocable` 与 13 个 `Reflect.*` 静态方法绑定，彻底消除循环依赖与逻辑重复。

## 二、核心设计与规范要求

1. **`Proxy` 构造与撤销（`proxy.rs`）**：
   - 实现 `new Proxy(target, handler)`（禁止不带 `new` 直接调用，校验两者为 `Object`）与 `Proxy.revocable(target, handler)` 返回 `{ proxy, revoke }` 闭包；全部对象操作直接委托 `020` 的 `rejs_vm::{mop, proxy_ops}`。
2. **`Reflect` 命名空间对象（`reflect.rs`）**：
   - 实现全部 13 个静态方法：`apply`/`construct`/`defineProperty`/`deleteProperty`/`get`/`getOwnPropertyDescriptor`/`getPrototypeOf`/`has`/`isExtensible`/`ownKeys`/`preventExtensions`/`set`/`setPrototypeOf`，直接调用 `rejs_vm::mop` 统一入口并遵循 `HandleScope` 根保护，零重复校验逻辑。

## 三、相对参考路径

- `./crate/rejs_builtin/src/`
- `./skill/rust.md`
- `../git/v8/src/builtins/proxy-constructor.tq`（`Proxy(target, handler)` 构造）
- `../git/v8/src/builtins/proxy-revocable.tq`（`Proxy.revocable`：`revoke` 闭包）
- `../git/v8/src/builtins/proxy-revoke.tq`（撤销后各陷阱的 `TypeError`）
- `../git/v8/src/builtins/proxy-get-property.tq`（`[[Get]]` 陷阱分发与 receiver 传递）
- `../git/v8/src/builtins/proxy-set-property.tq`（`[[Set]]` 陷阱与布尔结果处理）
- `../git/v8/src/builtins/proxy-has-property.tq`（`has` 陷阱）
- `../git/v8/src/builtins/proxy-delete-property.tq`（`deleteProperty` 陷阱）
- `../git/v8/src/builtins/proxy-get-prototype-of.tq`（`getPrototypeOf` 陷阱与不变量校验入口）
- `../git/v8/src/builtins/proxy-set-prototype-of.tq`（`setPrototypeOf` 陷阱）
- `../git/v8/src/builtins/proxy-is-extensible.tq`（`isExtensible`/`preventExtensions` 陷阱）
- `../git/v8/src/builtins/reflect.tq`（`Reflect.*` 静态方法）
- `../git/v8/src/builtins/builtins-reflect.cc`（Reflect 的 C++ 内建）
- `../git/v8/src/objects/objects.cc`（`JSProxy`：不变量校验与 revoked 检查）
- `../git/v8/src/runtime/runtime-proxy.cc`（Proxy 的 `ownKeys`/`getOwnPropertyDescriptor` 运行时实现）
- `../git/hermes/lib/VM/JSProxy.cpp`
- `../git/quickjs/quickjs.c`

## 四、验收标准与执行命令

1. 单元测试验证：Vue 3 风格响应式嵌套 Proxy + `Reflect.get/set(receiver)`、`Proxy.revocable().revoke()` 拦截、13 项不变量 `TypeError` 检验、回调期间触发 GC 无悬垂、以及 `typeof new Proxy(() => {}, {}) === "function"`。
2. 运行 `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
