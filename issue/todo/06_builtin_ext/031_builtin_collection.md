# 031 实现 Map、Set（含 ES2025 集合方法）与 Weak* 集合

目标包: `rejs_builtin`
目标文件: `crate/rejs_builtin/src/{map.rs,set.rs,weak.rs}`
前置依赖: `008`, `020`

## 一、背景与动机

`Map` 与 `Set` 必须保证 **插入顺序遍历** 与迭代期间就地删增元素的规范语义，同时 `miniblink132` 显式依赖 `JS_NewMap`。本单采用基于 `ihash` 的开放寻址索引表 + 紧凑有序条目数组（支持原地墓碑删除与迭代索引游标）实现 O(1) `SameValueZero` 存取，并完整落地 ES2025 `Set` 7 大集合运算与 ES2026 `Map.prototype.getOrInsert` 系列方法。

## 二、核心设计与规范要求

1. **`Map` 与 `Set` 紧凑保序表（`map.rs`, `set.rs`）**：
   - 数据布局：`entries: Vec<MapEntry { key, val, alive }>`（或空洞标记）配合 `buckets: Vec<u32>`（2 的幂开放寻址哈希槽，使用 `ihash::hash64` 混淆整数/浮点/指针/字符串内容 `SameValueZero` 键，`-0.0` 与 `+0.0` 归一同槽）。
   - `Map` 方法：`get`/`set`/`has`/`delete`/`clear`/`size`/`forEach`/`keys`/`values`/`entries`/`[Symbol.iterator]`、静态 **`Map.groupBy`**、以及 ES2026 **`getOrInsert(key, defaultVal)`** 与 **`getOrInsertComputed(key, callback)`**（避免两次哈希查询）。
   - `Set` 方法：`add`/`has`/`delete`/`clear`/`size`/`forEach`/`values`/`keys`/`entries`/`[Symbol.iterator]`、以及 ES2025 全部 7 个集合运算方法：**`union`、`intersection`、`difference`、`symmetricDifference`、`isSubsetOf`、`isSupersetOf`、`isDisjointFrom`**（完整支持 `Set-like` 类集合 duck-typing 协议 `{ size, has, keys }`）。
2. **弱集合与生命周期对象（`weak.rs`）**：
   - `WeakMap` / `WeakSet`：支持 `Object` 与非全局注册 `Symbol` 作为弱键（ES2023 Symbol-as-WeakMap-key 语义），绑定 `rejs_gc` 的 Ephemeron 标记队列；支持 `WeakMap.prototype.getOrInsert` / `getOrInsertComputed`。
   - `WeakRef`（`deref()` + 微任务轮次 Keep-Alive 保护）与 `FinalizationRegistry`（`register(target, heldValue, unregisterToken)`、`unregister(token)`，由 `JobQueue` 排程执行清理回调）。

## 三、相对参考路径

- `./crate/rejs_builtin/src/`
- `./skill/rust.md`
- `../git/quickjs/quickjs.c`
- `../git/hermes/lib/VM/JSMapImpl.cpp`

## 四、验收标准与执行命令

1. 单元测试验证：`Map` 百万次读写与迭代器遍历中途删除当前项安全推进、`Map.getOrInsertComputed` 只在缺省时调用一次回调、全部 7 个 `Set` 集合运算含自定义 `{ size, has, keys }` Set-like 对象、Symbol 作为 `WeakMap` 键（全局 `Symbol.for` 拒绝报错 `TypeError`）与 `FinalizationRegistry` 触发回收回调。
2. 运行 `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
