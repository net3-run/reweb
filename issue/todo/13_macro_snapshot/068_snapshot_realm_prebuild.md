# 068 实现 rejs_snapshot 编译期预序列化 Realm 启动堆快照

目标包: `rejs_snapshot`, `rejs_gc`
目标文件: `crate/rejs_snapshot/{Cargo.toml,build.rs,src/lib.rs}`, `crate/rejs_gc/src/snapshot.rs`
前置依赖: `028`, `078`

## 一、背景与动机

参照 V8 Startup Snapshot 与 `../git/brimstone/src/brimstone_serialized_heap/`：每次新建上下文都从头构造上百个 ES2026 内建对象、原型、`CommonShape`、预置 `AtomId` 与默认函数模板会消耗数百微秒。我们在编译期 `build.rs` 离线引导完整默认 `Realm`、执行两次压缩并分离写入 **`ReadOnlySpace`（不可变内建代码/形状/字符串只读零扫描共享区）** 与 **初始可变堆页 + 根偏移表**，运行时只需单次 `memcpy` + 线性指针重定位即可 **`< 50 µs`** 启动完整 JS 上下文（且完全不依赖 JIT，iOS `--no-default-features --features snapshot` 直接享有一致冷启动优势！）。

## 二、核心设计与规范要求

1. **编译期快照生成器（`rejs_snapshot/build.rs` & `rejs_gc/src/snapshot.rs`）**：
   - 在 `build.rs` 中启动标准 `Vm` + `install_builtin`（随特性兼容默认 `core` 及其它基础扩展模板），执行 2 轮老生代压缩并剪枝无用中间结构。
   - 把不变的系统 `Shape`、内置字面量、只读 `JsStr` 与内建原生函数模板归入 `ReadOnlySpace` 快照页；把其余初始原型与 `globalThis` 对象图序列化为可变初页 `init_mut_space.bin`、`ro_space.bin`、`root_offset.bin` 与静态函数指针重定位表（借鉴 `../git/brimstone/src/js/runtime/rust_vtables.rs` 的枚举 ID 映射表将跨进程随机 ASLR 函数地址映射为稳定确定索引！）。
2. **亚 50 微秒运行时装载（`snapshot.rs`）**：
   - 通过 `include_bytes!` 嵌入二进制切片；新建上下文时 `ro_space` 直接零拷贝只读共享，仅对 `init_mut_space` 执行对齐 `memcpy` 并线性扫重定位表加当前段基址 + 还原函数指针 ID，**耗时 `< 50 µs`**！
   - 若启动配置带有自定义分配器或开启 `snapshot == false`（如测试对比），保留无缝回退 `install_builtin`。

## 三、相对参考路径

- `./crate/rejs_snapshot/`
- `./crate/rejs_gc/src/`
- `./skill/rust.md`
- `../git/v8/src/snapshot/mksnapshot.cc`（`mksnapshot`：离线创建启动/上下文快照的入口）
- `../git/v8/src/snapshot/context-serializer.cc`（原生上下文（Realm）对象图的序列化）
- `../git/v8/src/snapshot/context-deserializer.cc`（按快照重建上下文）
- `../git/v8/src/snapshot/startup-serializer.cc`（根序列化、只读堆与可变堆的分离）
- `../git/v8/src/snapshot/startup-deserializer.cc`（重定位与只读堆共享）
- `../git/v8/src/snapshot/serializer.cc`（对象图遍历、回引与热对象排序）
- `../git/v8/src/snapshot/serializer.h`（序列化器状态与接口）
- `../git/v8/src/snapshot/deserializer.cc`（线性重定位与新对象后处理）
- `../git/v8/src/snapshot/read-only-serializer.cc`（只读堆序列化）
- `../git/v8/src/snapshot/read-only-deserializer.cc`（只读堆反序列化与多 isolate 共享）
- `../git/v8/src/snapshot/static-roots-gen.cc`（静态根生成：把只读根地址固化为编译期常量）
- `../git/v8/src/roots/static-roots.h`（静态根表：只读对象的固定地址）
- `../git/v8/src/snapshot/references.h`（外部引用编解码：函数指针到稳定索引的映射 = 对照重定位表）
- `../git/v8/src/codegen/external-reference-table.cc`（按名称/地址查外部引用索引）
- `../git/v8/src/snapshot/snapshot.cc`（`Snapshot`：头部校验、版本/特性哈希比对与校验和验证）
- `../git/v8/src/snapshot/snapshot-data.h`（快照数据段格式）
- `../git/v8/src/heap/read-only-spaces.cc`（只读页的共享与标记期跳过）
- `../git/v8/src/init/setup-isolate-deserialize.cc`（从快照还原 isolate 的流程）
- `../git/v8/src/init/bootstrapper.cc`（`Genesis` 的快照/全量两条构造路径）
- `../git/v8/test/unittests/snapshot/serialize-unittest.cc`（序列化往返与一致性测试样例）
- `../git/brimstone/src/brimstone_serialized_heap/`
- `../git/brimstone/src/js/runtime/gc/heap_serializer.rs`

## 四、验收标准与执行命令

1. 验证 `snapshot` 初始化出的 `Realm` 与动态 `install_builtin` 在全局对象集合、全部原型链、`CommonShape` 及测试262基础行为上语义 100% 等价（含经受 ASLR 多进程重启测试：两次运行不同虚拟地址均成功重定位且经 `gc-stress` 多轮 GC 零崩溃）。
2. 基准微测验证新建带全套 ES2026 内建 `Realm` 耗时 **`< 50 µs`**。
3. `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
