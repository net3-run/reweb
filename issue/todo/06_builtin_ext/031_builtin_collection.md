# 031 实现 Map、Set（7 集合运算+getOrInsert）与 Weak* 集合

目标包: `rejs_builtin`
目标文件: `crate/rejs_builtin/src/{map.rs,set.rs,weak.rs}`
前置依赖: `008`, `020`, `023`

## 一、背景与动机

`Map` 与 `Set` 必须保证 **插入顺序遍历** 与迭代中途增删元素的准确推进；同时补全 ES2025 `Set` 7 大集合运算、ES2026 `Map`/`WeakMap` `getOrInsert` 与 `getOrInsertComputed`，以及完整的 ES2023 非注册 `Symbol` 弱键覆盖（不仅 `WeakMap`/`WeakSet`，`WeakRef` 目标与 `FinalizationRegistry` 注册对象及 `unregisterToken` 同样必须接受非注册 `Symbol`！）。

## 二、核心设计与规范要求

1. **`Map` 与 `Set` 紧凑保序表（`map.rs`, `set.rs`）**：
   - 数据布局（禁用英文复数命名）：**`entry_li: Vec<MapEntry { key, val, alive }>`** 配合 **`bucket_li: Vec<u32>`**（2 的幂开放寻址，`ihash::hash64` 混淆 `SameValueZero` 键，`-0.0` 与 `+0.0` 归一同槽），受 GC 扫描；在回调重入 `vm.call`（`forEach`/`getOrInsertComputed`/`Set` 协议迭代器）时使用 `HandleScope` 根保护。
   - `Map`：静态 **`Map.groupBy`**、常规读写与 ES2026 **`getOrInsert(key, defaultVal)`** / **`getOrInsertComputed(key, callback)`**。
   - `Set`：常规读写与 ES2025 全部 7 个集合运算方法：**`union`、`intersection`、`difference`、`symmetricDifference`、`isSubsetOf`、`isSupersetOf`、`isDisjointFrom`**（完整支持 `Set-like` `{ size, has, keys }` duck-typing）。
2. **全覆盖非注册 Symbol 的 `Weak*` 集合（`weak.rs`）**：
   - `WeakMap` / `WeakSet`（含 `WeakMap.prototype.getOrInsert`/`getOrInsertComputed`）：接受对象与非全局注册 `Symbol`（拒绝 `Symbol.for` 全局符号抛 `TypeError`）。
   - `WeakRef(target)`（`deref()` + `KeepDuringJob`）与 `FinalizationRegistry(cleanup)`（`register(target, heldValue, unregisterToken)`、`unregister(token)`）：**`target` 与 `unregisterToken` 同等允许非全局注册 `Symbol`**；与 `008` `rejs_gc` 对接（微任务回调清理调度由 `036` 完整联调）。

## 三、相对参考路径

- `./crate/rejs_builtin/src/`
- `./skill/rust.md`
- `../git/v8/src/builtins/collections.tq`（`Map`/`Set` 构造器与原型方法：插入顺序遍历、`forEach` 重入语义）
- `../git/v8/src/builtins/map-groupby.tq`（`Map.groupBy` 与 `getOrInsert`/`getOrInsertComputed`）
- `../git/v8/src/builtins/set-union.tq`（`union` 与 Set-like 适配框架）
- `../git/v8/src/builtins/set-intersection.tq`（`intersection`）
- `../git/v8/src/builtins/set-difference.tq`（`difference`）
- `../git/v8/src/builtins/set-symmetric-difference.tq`（`symmetricDifference`）
- `../git/v8/src/builtins/set-is-subset-of.tq`（`isSubsetOf`）
- `../git/v8/src/builtins/set-is-superset-of.tq`（`isSupersetOf`）
- `../git/v8/src/builtins/set-is-disjoint-from.tq`（`isDisjointFrom`）
- `../git/v8/src/objects/ordered-hash-table.cc`（`OrderedHashMap`/`OrderedHashSet`：链式寻址、重哈希与收缩）
- `../git/v8/src/objects/js-collection.h`（`JSMap`/`JSSet` 布局）
- `../git/v8/src/builtins/builtins-collections-gen.cc`（集合查表 CSA 快路径）
- `../git/v8/src/builtins/builtins-weak-refs.cc`（`WeakMap`/`WeakSet`/`WeakRef`/`FinalizationRegistry` 的 C++ 内建）
- `../git/v8/src/builtins/weak-ref.tq`（`WeakRef.prototype.deref`/`FinalizationRegistry` 原型方法）
- `../git/v8/src/objects/js-weak-refs.cc`（弱集合内部槽与可作弱键类型的判定）
- `../git/v8/src/objects/hash-table.h`（`EphemeronHashTable` 定义）
- `../git/brimstone/src/js/runtime/intrinsics/{map_prototype.rs,set_prototype.rs,weak_map_prototype.rs,weak_ref_object.rs}`
- `../git/hermes/lib/VM/JSMapImpl.cpp`

## 四、验收标准与执行命令

1. 单元测试验证：`Map` 百万次读写与遍历中删增当前游标不乱序、`getOrInsertComputed` 回调期间触发 GC 不悬垂、`Set` 7 运算含 Set-like、`WeakMap`/`WeakRef`/`FinalizationRegistry` 对非全局 `Symbol` 与 `Symbol.for` 合法/报错语义（完整微任务轮次验证并在 `036` 补充）。
2. 运行 `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
