# 020 实现 4-Way 多态内联缓存（PIC）与原型负匹配属性访问

目标包: `rejs_vm`
目标文件: `crate/rejs_vm/src/{pic.rs,op_prop.rs}`
前置依赖: `019`

## 一、背景与动机

在面向对象代码与前端框架（如 React 组件树、`richards`/`deltablue`）中，属性访问占运行时总开销的 30%-50%。QuickJS 完全没有指令站点内联缓存；Hermes 仅提供单槽（Monomorphic）缓存，遇到 2-4 种形态（如不同 DOM 节点或 AST 节点）即频繁失效退化。本单在每个 `RuntimeCode` 上分配紧凑 **4-Way 多态内联缓存（PIC）**，并结合 Hermes 原型负匹配与 Shape 转换写缓存，使单态与常见多态访问全部收敛到 O(1) 槽位直读/直写。

## 二、核心设计与规范要求

1. **4-Way `ReadPicEntry`（4 个条目轮换缓存）**：
   - 每条缓存项保存：`shape_id: ShapeId`、`holder_proto_epoch: u32`、`slot_idx: u16`、`kind: PicReadKind`（`OwnInline`、`OwnOverflow`、`ProtoInline(depth)`、`ProtoAccessor`、`NegativeNotFound`）。
   - 借鉴 Hermes `negMatchClazz` 思想：当读取来自原型链上的方法（如 `arr.push` 或 `obj.toString`）或不存在的属性时，同时记录接收者自身 `shape_id` 与原型链 `proto_epoch`，下次命中时 **1 次比较接收者 Shape + 1 次全局原型 Epoch 整数比较** 即可跳过整条原型链遍历直取方法。
2. **4-Way `WritePicEntry`（覆盖写与转换写）**：
   - 覆盖已有可写数据属性：校验 `shape_id` 匹配 + 属性非只读/非访问器，直接写入 `inline_slot[slot]` 或 `overflow[slot]`（同时触发老生代写屏障）。
   - 新增属性（Transition Add-Cache）：缓存 `(src_shape_id, dst_shape_id, new_slot_idx)`，只要源 `ShapeId` 与原型 `proto_epoch` 未被破坏（原型无同名只读/setter），直接切换对象 `shape_id = dst_shape_id` 并写槽位，跳过重新查转移树。
3. **`GlobalPicEntry`**：
   - 缓存全局对象属性槽位与 `global_epoch`，加速未加限定的全局内建/函数访问（如 `Math`、`Object`、全局函数）。
4. **慢路径透明穿透**：
   - 遇到 `ExoticInterceptor`（Blink DOM 拦截器）、`Proxy`、`Accessor`（getter/setter）、不可写属性严格模式抛 `TypeError` 或超过 4 态（Megamorphic）时，无条件路由至完整 ECMA-262 `get_property_slow`/`set_property_slow`（可通过全局小哈希表可选加速 Megamorphic 站点），并维持 `set_property_force` 语义（供 `miniblink132` 的 `JS_SetPropertyFocus` 使用）。

## 三、相对参考路径

- `./crate/rejs_vm/src/`
- `./skill/rust.md`
- `../git/hermes/include/hermes/VM/PropertyCache.h`
- `../git/hermes/lib/VM/Interpreter.cpp`

## 四、验收标准与执行命令

1. 单元测试验证：1-态/2-态/4-态/8-态（Megamorphic）对象循环属性读写全命中与降级正确；在对象原型链中途 `Object.defineProperty(proto, 'x', { writable: false })` 或挂上 setter 后 `proto_epoch` 立即使缓存失效；新增属性转换写后对象共享同构 `ShapeId`。
2. 校验 PIC 命中率统计计数接口，在典型 4-态多态遍历场景命中率 >= 99%。
3. 运行 `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
