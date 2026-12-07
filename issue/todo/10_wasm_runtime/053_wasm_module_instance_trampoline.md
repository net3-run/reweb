# 053 实现 Module/customSections、JS String Builtins 与 Top-16 TypedFunc 跳板

目标包: `rejs_wasm`
目标文件: `crate/rejs_wasm/src/{module.rs,instance.rs,trampoline.rs}`
前置依赖: `052`

## 一、背景与动机

在高频 JS <-> Wasm 小函数调用中，`TypedFunc` 寄存器直调跳板能消除全部 `Vec<Val>` 分配；同时必须修补两项标准兼容性问题：① `wasmtime::Module` 本身不保留原始 Wasm custom sections，导致 `Module.customSections` 必须依托编译时的轻量单遍 LEB128 `section_id == 0` 扫描器；② 三浏览器共同支持的 **`JS String Builtins`（`{ builtins: ["js-string"], importedStringConstants }`）** 以及 `TypedFunc` 对缺省实参补 `undefined` 与 `i64` 拒绝 `Number`（必须抛 `TypeError`）的精确规范细节。

## 二、核心设计与规范要求

1. **`WebAssembly.validate`、`Module` 与 `customSections`（`module.rs`）**：
   - 校验并构造 `Module`（非法字节抛 `CompileError`）；实现 `Module.exports`、`Module.imports`。
   - **单遍 `section_id == 0` 扫描器**：编译 `Module` 时顺带执行轻量化 LEB128 段头线性扫描，**仅记录自定义段（`id == 0`）的 `(name, slice)`**，供 `Module.customSections(mod, name)` 零重新解析返回 `ArrayBuffer[]`。
2. **`Instance` 与 ES/Wasm `JS String Builtins`（`instance.rs`）**：
   - 解析 `compile`/`instantiate`/`Module` 可选参数 `{ builtins?: ["js-string"], importedStringConstants?: string }`：**在 `rejs_wasm` 内以轻量 Rust Host Import 合成 `wasm:js-string`（`test`/`compare`/`equals`/`fromCharCode`/`fromCodePoint`/`charCodeAt`/`codePointAt`/`length`/`concat`/`substring`/`fromCharCodeArray`/`intoCharCodeArray`）与字符串常量导入模块**，使 `wasm2js`/Kotlin/WasmGC 文字列操作免胶水直跑！
   - 完整实现 `importObject` 链接与 `instance.exports` 缓存，Wasm 调用 JS 导入异常无缝穿透，Wasm 内部 Trap 转 `RuntimeError`。
3. **Top-16 零分配 `TypedFunc` 跳板与严格类型检查（`trampoline.rs`）**：
   - 特化高频 16 组签名直接绑定 `func.typed::<P, R>`（零 `Vec<Val>`），其余通过 `[wasmtime::Val; 16]` 固定缓冲；多返回值产出 JS `Array`。
   - 严格类型转换：JS 传入缺失参数按 `ToNumber`/`ToBigInt` 对 `undefined` 规则（如 `i32`/`f64` 转 `0`/`NaN`、`i64` 转 `BigInt(undefined)` 直接抛 **`TypeError`**！）；向期望 `i64` 的参数传 JS `Number` 严格抛 `TypeError`。

## 三、相对参考路径

- `./crate/rejs_wasm/src/`
- `./skill/rust.md`
- `./issue/compat_matrix.nt`
- `../git/v8/src/wasm/wasm-js.cc`（`WebAssembly.validate`/`Module`/`Instance`：`customSections`/`imports`/`exports` 与编译选项 `builtins`/`importedStringConstants`）
- `../git/v8/src/wasm/wasm-module.cc`（`WasmModuleObject`：源码引用与自定义段存储）
- `../git/v8/src/wasm/module-decoder.cc`（模块解码入口：编译时顺带记录自定义段）
- `../git/v8/src/wasm/module-decoder-impl.h`（逐段解码：自定义段的名称/区间记录与跳过）
- `../git/v8/src/wasm/well-known-imports.h`（`WellKnownImport`：编译期内建导入的识别与分类）
- `../git/v8/src/wasm/well-known-imports.cc`（按模块名/字段名匹配 `wasm:js-string` 的策略）
- `../git/v8/src/builtins/wasm-strings.tq`（`wasm:js-string` 内建的具体实现）
- `../git/v8/src/builtins/wasm-to-js.tq`（Wasm 调用 JS 导入函数的包装：异常穿透与参数转换）
- `../git/v8/src/builtins/js-to-wasm.tq`（JS 调用 Wasm 导出函数的包装：实参转换与返回值）
- `../git/v8/src/wasm/wasm-linkage.h`（Wasm 调用约定：按类型分配 GP/FP 寄存器与栈槽 = 对照 Top-16 TypedFunc）
- `../git/v8/src/wasm/wasm-export-wrapper-cache.h`（按签名缓存的导出包装）
- `../git/v8/src/wasm/wasm-import-wrapper-cache.h`（导入包装缓存）
- `../git/v8/src/wasm/module-instantiate.cc`（导入对象链接与导出对象构造）

## 四、验收标准与执行命令

1. 单元测试验证：`Module.customSections` 匹配自定义段名与顺序、**`JS String Builtins`（含 `wasm:js-string` 拼接/长度/子串与常量字符串模块）端到端执行**、Wasm 调用缺失 `i64` 参数或传 `Number(42)` 严格抛 `TypeError`、`TypedFunc` 与 multi-value 返回 `Array`。
2. `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
