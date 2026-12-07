# 020 实现 ValidityCell 4-Way PIC 与 ECMA-262 MOP/Proxy 核

目标包: `rejs_vm`
目标文件: `crate/rejs_vm/src/{pic.rs,op_prop.rs,mop.rs,proxy_ops.rs}`
前置依赖: `019`

## 一、背景与动机

属性访问与对象元对象协议（MOP）是 OOP 负载（`Richards`/`DeltaBlue`/`Box2D`/`TypeScript`）的胜负手。本单在继承 4-Way 多态内联缓存的基础上落地两项决定性修正：① 用 `../git/brimstone` 的 **`ValidityCell` 细粒度级联原型守卫** + `Shape` 不可缓存不变式（将 `is_extensible`/`has_interceptor`/`is_proxy`/`is_dict` 锁在 `ShapeId` 转移上）修补全部 PIC 越界/失效/冻结绕过漏洞；② 把 ECMA-262 **13 个内部 MOP 方法与 `JsProxy` 陷阱不变量校验器**直接放在 `rejs_vm/src/{mop.rs,proxy_ops.rs}`（读取 `rejs_object::JsProxy`），彻底切断 `rejs_vm <-> rejs_builtin` 循环依赖。

## 二、核心设计与规范要求

1. **4-Way `ReadPicEntry`（彻底堵死 5 处语义漏洞）**：
   - 覆盖 `OwnInline`、`OwnOverflow`、`OwnAccessor`（补全之前缺失的自有 getter）、`ProtoInline(holder)`、`ProtoAccessor(holder)`、`NegativeNotFound` 与 `ConstructCache`（缓存 `new Foo()` 目标初始 `Shape`）。
   - **原型链精确失效**：采用 **`ValidityCell`**（每个 `Proto*`/`NegativeNotFound` 条目绑定持有者/接收者 `ValidityCell` 指针，单次布尔判断即校验整条原型链，绝不误伤无关原型；修改 `Object.setPrototypeOf` 自动更新 `ShapeId` 与级联脏单元）。
   - 遇到原型链含 `Proxy` 或 `ExoticInterceptor`，以及自身具备 `is_proxy`/`has_interceptor`/`is_dict` 的 `ShapeId` 时，**严禁写入任何 Read/Write PIC**，无条件直走慢路径 MOP。
2. **4-Way `WritePicEntry` & `GlobalPicEntry`**：
   - 覆写已有属性：校验 `shape_id` 可写非访问器；若写入槽位在 `overflow` 且为 `GcPtr`，必调写屏障。
   - **Transition Add-Cache**：必须校验目标源 `Shape` 为 **`is_extensible == true`**、所有祖先原型未含同名只读/setter（经 `ValidityCell` 护航）；若 `new_slot_idx >= inline_cap` 且 `overflow` 容量不足，转慢路径扩容后写入。
   - `GlobalPicEntry`：除 `global_epoch` 外，每次 `<script>` 向 `Realm::lexical_env` 新增/初始化全局 `let`/`const` 绑定时自增 `lexical_epoch` 且优先检查词法遮蔽。
   - 超 4 态（Megamorphic）接入固定大小全局二级小散列缓存加速，同时在 `op_prop.rs` 导出干净通用方法 `set_property_force`（禁止使用 QuickJS `JS_SetPropertyFocus` 命名）。
3. **ECMA-262 13 项 MOP 内部方法与 `JsProxy` 引擎（`mop.rs`, `proxy_ops.rs`）**：
   - 实现 `[[GetPrototypeOf]]`、`[[SetPrototypeOf]]`、`[[IsExtensible]]`、`[[PreventExtensions]]`、`[[GetOwnProperty]]`、`[[DefineOwnProperty]]`、`[[HasProperty]]`、`[[Get]]`、`[[Set]]`、`[[Delete]]`、`[[OwnPropertyKeys]]`、`[[Call]]`、`[[Construct]]`。
   - 完整路由 `JsProxy`（13 个陷阱分发、`revocable` 撤销检查与不可配置/不可扩展严格不变量校验）以及 `ExoticInterceptor`（Blink DOM 7 钩子分发），为上层 `034`（`Proxy`/`Reflect` JS 绑定）提供单一无环实现内核。

## 三、相对参考路径

- `./crate/rejs_vm/src/`
- `./skill/rust.md`
- `../git/v8/src/ic/ic.h`（`IC` 状态机：UNINITIALIZED -> MONOMORPHIC -> POLYMORPHIC -> MEGAMORPHIC）
- `../git/v8/src/ic/ic.cc`（`UpdatePolymorphicIC` 等：IC 状态迁移与反馈格写入）
- `../git/v8/src/ic/accessor-assembler.cc`（IC 处理器：内联槽/溢出槽读写、原型链 validity cell 检查、accessor 调用）
- `../git/v8/src/ic/handler-configuration.h`（`LoadHandler`/`StoreHandler` 位配置）
- `../git/v8/src/ic/keyed-store-generic.cc`（Megamorphic 键值存储的通用慢路径）
- `../git/v8/src/ic/stub-cache.h`（Megamorphic 桩缓存：主/次级哈希表）
- `../git/v8/src/objects/lookup.h`（`LookupIterator`：MOP 核心，`NOT_FOUND`/`INTERCEPTOR`/`ACCESSOR`/`DATA` 状态机）
- `../git/v8/src/objects/lookup.cc`（`LookupIterator::Next` 与可缓存判定）
- `../git/v8/src/objects/js-objects.cc`（`Object::GetProperty`/`SetProperty`/`AddDataProperty`）
- `../git/v8/src/objects/objects.cc`（`JSProxy` 13 陷阱分发与不变量校验）
- `../git/v8/src/objects/prototype-info.h`（原型对象的有效性单元与子原型弱链）
- `../git/v8/src/objects/map.cc`（`Map::GetOrCreatePrototypeChainValidityCell`：级联失效的登记）
- `../git/v8/src/execution/protectors.h`（Protector 单元种类：`NoElementsProtector` 等）
- `../git/v8/src/execution/protectors.cc`（Protector 的创建与失效）
- `../git/v8/src/objects/property-cell.h`（全局属性单元：对照 `GlobalPicEntry`）
- `../git/brimstone/src/js/runtime/bytecode/cache.rs`
- `../git/brimstone/src/js/runtime/proxy_object.rs`
- `../git/hermes/include/hermes/VM/PropertyCache.h`

## 四、验收标准与执行命令

1. 单元测试验证：1–4 态循环命中与 > 4 态 Megamorphic 正确性、`OwnAccessor` 与原型 `getter` `receiver` 传递、`Object.preventExtensions`/`freeze` 阻断 Add-Cache、原型 `Proxy`/DOM 拦截器禁用缓存、全局 `let x` 遮蔽失效 `GlobalPic`、以及全部 13 个 `JsProxy` 陷阱与不变量报错测试。
2. 运行 `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
