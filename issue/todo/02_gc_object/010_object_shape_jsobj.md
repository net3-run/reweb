# 010 实现隐藏类 Shape 转移树、4 内联槽 JsObj 与拦截器

目标包: `rejs_object`
目标文件: `crate/rejs_object/src/{shape.rs,obj.rs,prop.rs,interceptor.rs}`
前置依赖: `003`, `007`, `009`

## 一、背景与动机

属性访问与对象创建决定了面向对象及框架类 JS 代码的性能上限。QuickJS 虽有 `JSShape`，但每次属性访问仍需遍历或哈希查找，缺少隐藏类转换缓存和原型失效计数；Hermes 的 `HiddenClass` 配合静态槽位偏移则能把常见读写压到 1-2 次指针解引用。`rejs_object` 设计带内联槽的 `JsObj`、`Shape` 转移树（含删除退化字典模式与原型 epoch）、以及满足 Blink DOM 包装需求的 `ExoticInterceptor` 钩子。

## 二、核心设计与规范要求

1. **隐藏类 `Shape` 与 `ShapeTable`**：
   - `#[repr(transparent)] pub struct ShapeId(u32);`
   - `Shape` 节点包含：`id: ShapeId`、`parent: Option<ShapeId>`、`proto: Option<GcPtr<JsObj>>`、`prop_count: u16`、`is_dict: bool`、`has_getter_setter: bool`、`proto_epoch: u32`、`transition_map: SmallEdgeList`（`(AtomId, PropAttr) -> ShapeId` 前向转移边缓存）。
   - 小对象（`prop_count <= 8`）直接在 `Shape` 紧凑描述符表线性扫描或按 `AtomId` 命中；`prop_count > 8` 自动懒构建 `ihash` 槽位索引表，查询 O(1)。
   - 高频 `delete` 或动态加删超过阈值时退化为 **Dictionary Mode**（对象独占未共享 `Shape` 与开放寻址 `DictPropMap`，避免转移树内存膨胀）。
2. **紧凑 `JsObj` 布局**：
   - 首字段 `header: GcHeader`，后接 `shape_id: ShapeId`、`flags: ObjFlag`（`extensible`/`is_callable`/`is_constructor`/`is_html_dda`/`is_std_array_proto`/`has_interceptor`）、`inline_slot: [Value; 4]`（绝大多数小对象 0 额外溢出分配）、`overflow: *mut Value`（按需扩充的溢出槽或私有负载指针 `payload: ObjPayload`）。
   - `ObjPayload` 枚举（零 `dyn`）区分：`Plain`、`Func`、`Array`、`Map`、`Set`、`RegExp`、`Promise`、`Generator`、`Proxy`、`TypedArray`、`ArrayBuf`、`HostOpaque`。
3. **属性读写语义与原型链 Epoch**：
   - 定义 `PropAttr` 位标志（`WRITABLE`、`ENUMERABLE`、`CONFIGURABLE`、`ACCESSOR`、`NORMAL`），支持 `JS_DefineProperty` 全量描述符校验。
   - 当某对象被作为原型（`set_as_prototype`）且其属性发生增删改写时，自增全局/链式 `proto_epoch`，供 `rejs_vm` 的 PIC 实现 O(1) 负匹配校验与快速失效。
4. **Blink DOM 拦截器与扩展（`interceptor.rs`）**：
   - 支持挂载 `ExoticInterceptor`（`indexer`、`name_get`、`name_set`、`name_query` 四个 C 函数指针及各自 `userdata`，精准映射 `miniblink132` 的 `JS_SetIndexedOrNamePropertyFunction`）与独立 `HostOpaque { ptr, finalizer }`。
   - 提供对象快克隆 `clone_obj_shallow`（对应 `JS_CloneValue`）。

## 三、相对参考路径

- `./crate/rejs_object/src/`
- `./skill/rust.md`
- `../git/hermes/lib/VM/HiddenClass.cpp`
- `../git/hermes/lib/VM/DictPropertyMap.cpp`
- `../git/quickjs/quickjs.c`
- `../git/miniblink132/quickjs/quickjs.c`

## 四、验收标准与执行命令

1. 单元测试验证：`Shape` 相同顺序加属性共享同一 `ShapeId`（同构类收敛）、超过 8 属性 `ihash` 查找、重复 `delete` 自动切换字典模式、`proto_epoch` 变更可见性、`ExoticInterceptor` 拦截读写与 4 个内联槽零溢出分配。
2. 运行 `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
