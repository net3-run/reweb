# 053 实现 validate、Module、Instance 与 Top-16 零分配 TypedFunc 跳板

目标包: `rejs_wasm`
目标文件: `crate/rejs_wasm/src/{module.rs,instance.rs,trampoline.rs}`
前置依赖: `052`

## 一、背景与动机

在高频 JS <-> Wasm 小函数调用（如图形变换、逐点计算、parser 步进）中，`wasmtime::Func::call(&mut store, &[Val], &mut [Val])` 的动态切片装箱会产生大量冗余分发开销。本单对最常见的 Top-16 Wasm 函数签名在实例化时直接特化为 **`wasmtime::TypedFunc` 零分配原生寄存器直调跳板**，同时完整支持 `WebAssembly.validate`、`Module`（静态元数据检查）与 `Instance`（导入链接与 Trap 转换）。

## 二、核心设计与规范要求

1. **`WebAssembly.validate(bytes)` 与 `WebAssembly.Module`（`module.rs`）**：
   - 接收任意 `ArrayBuffer` / `TypedArray` / `DataView`（校验 detached），调用 `wasmtime::Module::validate` / `from_binary`（非法字节码抛 `WebAssembly.CompileError`）。
   - 实现静态方法：`Module.exports(mod)`（返回 `{ name, kind }[]`）、`Module.imports(mod)`（返回 `{ module, name, kind }[]`）、`Module.customSections(mod, name)`（扫描原始 Wasm 段头提取匹配的 custom section `ArrayBuffer[]`）。
2. **`WebAssembly.Instance(module, importObject?)`（`instance.rs`）**：
   - 严格按规范解析并校验 `importObject` 中的函数（若 `v128` 跨界则按规范抛 `TypeError`）、`Memory`、`Table`、`Global`（支持数字与 `BigInt` 自动包装为不可变 `Global` 导入），缺失或类型不匹配抛 `WebAssembly.LinkError`。
   - 为每个导入的 JS 函数构造轻量无锁 Host Closure，在 Wasm 调用 JS 时将参数转换入 `Vm` 栈帧执行；若 JS 抛出异常，安全捕获并作为异常传出 Wasm 而不吞掉 JS 原生错误对象（区分普通 Wasm Trap -> `WebAssembly.RuntimeError`）。
   - 将 `instance.exports` 构建为冻结/不可配置导出命名空间对象，缓存导出函数包装对象确保多次读取引用相同。
3. **Top-16 零分配 `TypedFunc` 跳板（`trampoline.rs`）**：
   - 在 `Instance` 实例化导出函数时探测其签名，命中高频热签名集合——如 `() -> ()`、`() -> i32`、`(i32) -> ()`、`(i32) -> i32`、`(i32, i32) -> i32`、`(i32, i32, i32) -> i32`、`(i32, i32, i32, i32) -> i32`、`(f64) -> f64`、`(f64, f64) -> f64`、`(i64) -> i64` 等——直接通过 `func.typed::<P, R>(&store)` 绑定为 `WasmExportSlot::Typed*` 枚举变体；JS 调用时直接从参数切片转换基本类型并以原生机器调用进入 `TypedFunc::call`，**零堆分配、零 `Vec<Val>`**。
   - 其余罕见或超过 4 个参数/多返回值（`multi-value` 返回 JS 数组）签名统一使用栈上 `[wasmtime::Val; 16]` 固定缓冲回退（仅 `> 16` 参数才退化临时数组）。

## 三、相对参考路径

- `./crate/rejs_wasm/src/`
- `./skill/rust.md`

## 四、验收标准与执行命令

1. 单元测试验证：`validate` 非法魔数返回 `false`、`Module` 解析报错抛 `CompileError`、导入类型不匹配抛 `LinkError`、Wasm `unreachable`/除以 0/越界内存抛 `RuntimeError`、JS 导入函数抛自定义 `TypeError` 完整穿透还原、`TypedFunc` 与多返回值（返回 JS `Array`）及 `i64` <-> `BigInt` 互转。
2. 运行 `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
