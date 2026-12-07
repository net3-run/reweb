# 010 实现变长内联槽 JsObj、ValidityCell Shape、拦截器与特殊细胞

目标包: `rejs_object`
目标文件: `crate/rejs_object/src/{shape.rs,obj.rs,prop.rs,interceptor.rs,bigint.rs,special.rs,value_op.rs}`
前置依赖: `003`, `007`, `008`, `009`

## 一、背景与动机

属性访问密度、对象布局紧致度以及特殊内建对象分层决定了我们能否直面 V8 性能并保持全工作区严格无环依赖。吸收 V8 隐藏类与 `../git/brimstone/src/js/runtime/{shape.rs,object_value.rs}` 经验，我们在 `rejs_object` 中同时完成四项高杠杆升级：
1. `JsObj` 严格压为 **32B 基头 + 尾部变长内联槽（`0..=32` 槽，常规 4 槽对象精确 64B 单缓存行）+ V8 Slack Tracking**，绝不因内嵌枚举负载把普通对象撑大到 128B。
2. 在 `Shape` 上记录 **`FieldRepr`（`Smi`/`F64`/`Tagged`/`ConstFunc`）** 与 **`ValidityCell` 细粒度级联原型链守卫** + `CommonShape` 池 + `NoElementsProtector`（直接服务 Tier-2/Tier-3 JIT 拆箱与内联调用）。
3. 补齐 Blink DOM 全部 **7 个 `ExoticInterceptor` 钩子**（含之前遗漏的 `indexed_set`/`name_delete`/`name_own_keys`）。
4. 将 **`JsBigInt`（含多精度核心算术）**、**`JsProxy`**、**`JsPromise`** 与 **`JsRegExp`** 堆细胞下沉至 `rejs_object`（L2），彻底消除后续 `rejs_vm`（L4）与 `rejs_builtin`（L4）之间的循环依赖！

## 二、核心设计与规范要求

1. **紧致 `JsObj` 尾部变长布局（零 `dyn`、零 `ObjPayload` 膨胀）**：
   - Base `JsObj` 精确 **32 字节**（`#[repr(C)]`）：
     - `header: GcHeader`（高 16 位直接存 `flag: ObjFlag`：`is_callable`/`is_constructor`/`is_html_dda`/`is_std_array_proto` 等，禁用复数 `flags`）
     - `shape_id: ShapeId`（4B）
     - `aux: u32`（4B，`JsArray` 直接存 `len: u32`，普通对象作内联槽容量或扩展字段）
     - `overflow: Option<GcPtr<PropStore>>`（8B，GC 托管溢出数组或插入序 `DictPropMap`，彻底消灭脱离 GC 托管的裸 `*mut Value`！）
     - `elem: Option<GcPtr<ElemStore>>`（8B，GC 托管索引元素存储）
   - 紧接其后按类型或构造点尾部变长布局：普通对象默认 `inline_slot: [Value; 4]`（`32 + 32 = 64B` 单缓存行），经 V8 **Slack Tracking** 预估最多可配 `0..=32` 内联槽并在创建 7 次实例后自动收缩冗余槽；特殊子类（`JsFunc`/`JsTypedArray`/`JsMap`/`JsProxy`/`JsPromise`/`JsGenerator`/`JsExoticObj`）以 `#[repr(C)] { base: JsObj, ... }` 扩展尾部负载，普通对象 **0 负载税**。
2. **V8 级隐藏类 `Shape` 与 `ValidityCell` 生命周期**：
   - `Shape`（统一受 GC 生命周期托管）：含 `id: ShapeId`、`parent`、`proto: Option<GcPtr<JsObj>>`（在 `nursery_shape_proto_li` 登记并在 Minor GC 更新转发地址、Major GC 弱剪枝死转移边与死原型并回收 `ShapeId`）、`prop_count`、`inline_cap`、`FieldRepr` 描述表（`Smi`/`F64`/`Tagged`/`ConstFunc`）、**不可缓存不变式位（`is_extensible`/`is_dict`/`is_proxy`/`has_interceptor` —— 任何 `preventExtensions`/冻结/挂拦截器必须迁移至新 `ShapeId`！）**。
   - **精细原型链守卫 `ValidityCell`**：取代误伤全引擎的全局 `proto_epoch`，每个作为原型的对象维护 1:1 可变 `Shape` 与惰性分配的 `ValidityCell` + 弱子原型链；修改某原型时仅置脏其依赖子树 `ValidityCell.valid = false` 并分配新单元（直接支持 Tier-3 `rejs_opt` 订阅依赖与 Lazy Deopt）；同时提供 `CommonShape` 预建常见系统形状池与 `NoElementsProtector`。
   - `prop.rs` 定义 `PropAttr`（`WRITABLE`/`ENUMERABLE`/`CONFIGURABLE`/`ACCESSOR`/`PRIVATE` 支持 `#private` 字段）、`CellKind::AccessorPair`（24B：`GcHeader + getter + setter`）、以及保留插入序的 `DictPropMap`（删除末属性可回退 `parent`，删除非末属性转字典模式）。
3. **完整 7 钩子 `ExoticInterceptor` 与宿主扩展（`interceptor.rs`）**：
   - 对接纯原生 `rejs_capi` 宿主（Blink DOM `DomNode`/`NodeList`/`Storage`/`Window` 等）：`indexed_get`、`indexed_set`、`name_get`、`name_set`、`name_query`、`name_delete`、`name_own_keys` 与每对象内部字段槽/宿主 `HostOpaque`；提供原生浅克隆 `clone_obj_shallow`。
4. **共享语言底层细胞与 `JsBigInt` 核心（`bigint.rs`, `special.rs`）**：
   - 在 `bigint.rs` 实现 `JsBigInt` GC 节点与完整多精度大整数算术（加减乘除模、位运算、位移、比较与 `SmallBigInt` 自动规范化归约）；在 `special.rs` 定义 `JsProxy`（`target`/`handler`）、`JsPromise`（状态/结果/反应链表指针）与 `JsRegExp`（编译码引用/`lastIndex`）数据结构，供上层 `rejs_vm` 与 `rejs_builtin` 无环共享。
5. **完整语义的值抽象操作（`value_op.rs`）**：
   - `rejs_core::Value::{same_value, same_value_zero, strict_eq_primitive, to_boolean}`（`002`）看不到堆内容：`Str`/`HeapBigInt` 只按指针比较，`Str` 恒为真。本单在 `rejs_object` 补齐 ECMA-262 的完整语义，`rejs_vm`/`rejs_builtin`/`rejs_jit` 一律调用本文件的版本，不得再用 core 版本比较堆值：
     - `strict_equals(a, b)`（IsStrictlyEqual）：类型不同为 `false`；数值委托 `strict_eq_primitive`；`Str` 走 `009` `JsStr::eq`（内容比较，跨编码一致）；`BigInt` 按数值比较，`SmallBigInt` 与 `HeapBigInt` 混合比较时结果一致；`Symbol` 按 `AtomId`；`Obj`/`Cell` 按指针。
     - `same_value(a, b)`（`Object.is`）与 `same_value_zero(a, b)`（`Map`/`Set`/`includes` 的键语义）：在 `strict_equals` 之上处理 `+0`/`-0` 与 `NaN`，`BigInt` 同样按数值。
     - `to_boolean(v)`：`Str` 长度为 0 为假；`BigInt` 数值为 0 为假（含 `SmallBigInt(0)`）；`Symbol`/`Cell` 恒真；`Obj` 恒真，但带 `is_html_dda` 标志的对象为假（对应 `document.all`，即 V8 的 `IsUndetectable`）；其余委托 core 版本。

## 三、相对参考路径

- `./crate/rejs_object/src/`
- `./skill/rust.md`
- `../git/v8/src/objects/js-objects.h`（`JSObject` 头部布局：map/properties/elements 与内联属性槽）
- `../git/v8/src/objects/js-objects.cc`（`JSObject::AddProperty`/`MigrateToMap`/`DefineOwnPropertyIgnoreAttributes`）
- `../git/v8/src/objects/objects.cc`（`Object::BooleanValue` 按实例类型分派真值、`Object::StrictEquals`/`SameValue`/`SameValueZero`：对照 `value_op.rs`）
- `../git/v8/src/objects/string.cc`（`String::Equals`/`SlowEquals`：先比长度与哈希，再逐码元比较）
- `../git/v8/src/objects/bigint.h`（`BigInt::ToBoolean`：按是否为零判定真值）
- `../git/v8/src/objects/map.h`（隐藏类 `Map`：描述符、`instance_size`、slack tracking 计数 `kSlackTrackingCounterStart = 7`、`prototype_validity_cell`）
- `../git/v8/src/objects/map.cc`（`InobjectSlackTrackingStep`、`GetOrCreatePrototypeChainValidityCell`、`Map::SetPrototype`）
- `../git/v8/src/objects/map-inl.h`（`Map` 内联访问：实例大小随 slack 收缩的调整）
- `../git/v8/src/objects/transitions.cc`（`TransitionArray`：按属性名/描述符查找并插入转移边）
- `../git/v8/src/objects/descriptor-array.h`（`DescriptorArray`：键 + `PropertyDetails` + 值的三元组紧凑排布）
- `../git/v8/src/objects/property-details.h`（`PropertyDetails`/`PropertyKind`/`PropertyConstness`/`Representation`：对照 `PropAttr` 与 `FieldRepr`）
- `../git/v8/src/objects/map-updater.cc`（`MapUpdater`：字段表示泛化与映射废弃）
- `../git/v8/src/objects/property-array.h`（对象外属性数组：对照 `overflow: GcPtr<PropStore>`）
- `../git/v8/src/objects/dictionary.h`（字典模式 `NameDictionary`/`NumberDictionary`：对照 `DictPropMap`/`SparseDict`）
- `../git/v8/src/objects/prototype-info.h`（`PrototypeInfo` 原型用户弱链与 validity cell：对照级联原型守卫）
- `../git/v8/src/objects/property-cell.h`（`PropertyCell` 与 `PropertyCellType`：对照全局属性单元与 `ConstFunc`）
- `../git/v8/src/objects/contexts.h`（`Context` 槽位布局与 `PREVIOUS_INDEX`/`EXTENSION_INDEX`：对照 `JsEnv`）
- `../git/v8/src/objects/struct.h`（`AccessorPair`：getter/setter 双槽细胞）
- `../git/v8/src/objects/js-proxy.h`（`JSProxy`：`target`/`handler` 内部槽）
- `../git/v8/src/objects/js-promise.h`（`JSPromise`：状态位与 `reactions_or_result`）
- `../git/v8/src/objects/js-regexp.h`（`JSRegExp`：`data`/`source`/`flags`/`last_index`）
- `../git/v8/src/bigint/bigint.h`（BigInt 内部表示：符号位 + limb 数组）
- `../git/v8/src/bigint/mul-karatsuba.cc`（大数乘法分治算法）
- `../git/v8/src/bigint/div-burnikel.cc`（大数除法/取模算法）
- `../git/v8/src/objects/bigint.cc`（`BigInt` 规范算术入口与 `AsIntN`/`AsUintN`）
- `../git/v8/src/objects/api-callbacks.h`（`InterceptorInfo`：拦截器各钩子函数指针与标志）
- `../git/v8/src/objects/js-interceptor-map.h`（携带拦截器的 Map：对照 `has_interceptor` 不可缓存位）
- `../git/v8/src/objects/embedder-data-slot.h`（内部字段槽的值/对齐指针编码：对照 `HostOpaque`）
- `../git/brimstone/src/js/runtime/shape.rs`
- `../git/brimstone/src/js/runtime/common_shapes.rs`
- `../git/brimstone/src/js/runtime/object_value.rs`
- `../git/hermes/lib/VM/HiddenClass.cpp`

## 四、验收标准与执行命令

1. 编译期校验 `const { assert!(size_of::<JsObj>() == 32) }` 且 4 槽普通对象总布局精确 64 字节。
2. 单元测试覆盖：同构转移收敛、Slack Tracking 7 次实例化收缩、`FieldRepr` 跟踪、`ValidityCell` 多级原型失效（不误伤无关原型）、`AccessorPair` 读写、`DictPropMap` 插入序与 `#private`、`preventExtensions` 迁移独立 `ShapeId`、7 钩子 `ExoticInterceptor` 读写删枚举、以及 `JsBigInt` 大数边界测试。
3. 单元测试覆盖 `value_op.rs`：两个内容相同但不同 cell 的字符串 `strict_equals` 为真，跨编码（Latin1 与 UTF-16）同内容字符串相等；`BigInt` 按数值比较，经堆路径算出的 `2^60 - 2^60 + 5` 归一为 `SmallBigInt(5)` 后与 `SmallBigInt(5)` 相等、与 `2^60` 不等；`same_value(+0, -0)` 为假而 `same_value_zero` 为真，`NaN` 在两种语义下都为真；`to_boolean` 对空串、`"0"`、`0n`、`HTMLDDA` 对象与普通对象的取值。
4. 运行 `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
