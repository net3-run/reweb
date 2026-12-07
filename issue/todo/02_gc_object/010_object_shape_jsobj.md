# 010 实现变长内联槽 JsObj、ValidityCell Shape、拦截器与特殊细胞

目标包: `rejs_object`
目标文件: `crate/rejs_object/src/{shape.rs,obj.rs,prop.rs,interceptor.rs,bigint.rs,special.rs}`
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

## 三、相对参考路径

- `./crate/rejs_object/src/`
- `./skill/rust.md`
- `../git/brimstone/src/js/runtime/shape.rs`
- `../git/brimstone/src/js/runtime/common_shapes.rs`
- `../git/brimstone/src/js/runtime/object_value.rs`
- `../git/hermes/lib/VM/HiddenClass.cpp`

## 四、验收标准与执行命令

1. 编译期校验 `const { assert!(size_of::<JsObj>() == 32) }` 且 4 槽普通对象总布局精确 64 字节。
2. 单元测试覆盖：同构转移收敛、Slack Tracking 7 次实例化收缩、`FieldRepr` 跟踪、`ValidityCell` 多级原型失效（不误伤无关原型）、`AccessorPair` 读写、`DictPropMap` 插入序与 `#private`、`preventExtensions` 迁移独立 `ShapeId`、7 钩子 `ExoticInterceptor` 读写删枚举、以及 `JsBigInt` 大数边界测试。
3. 运行 `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
