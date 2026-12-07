# 002 实现 64-bit NaN-boxing 值表示与核心错误类型

目标包: `rejs_core`
目标文件: `crate/rejs_core/src/{lib.rs,value.rs,span.rs,error.rs}`
前置依赖: `001`

## 一、背景与动机

`Value` 是贯穿编译器、解释器、GC、对象系统与 JIT 的最热数据结构。QuickJS 的 64-bit `JSValue` 每次复制都需判断负标签并修改内存 `ref_count`，而 Hermes 的 `HermesValue` 未设独立 32-bit 有符号整数标签导致整数循环频繁以 `f64` 运算。`rejs` 采用 64-bit IEEE-754 NaN-boxing，在单一 `u64` 内同时保留原生 `f64` 与有符号 **`i32` 快速标签**，并彻底去除运行时引用计数。

## 二、核心设计与规范要求

1. 设计 `#[repr(transparent)] #[derive(Copy, Clone, Eq, PartialEq)] pub struct Value(u64);`，严格遵循 IEEE-754 Quiet NaN 空间编码（所有非 `f64` 值高 13 位固定为 `0xFFF8_0000_0000_0000` 空间或正静默 NaN `0x7FF8_...`，确保任何合法 `f64` 经 `canonicalize_f64` 规约到唯一 `CANONICAL_NAN = 0x7FF8_0000_0000_0000` 后绝不与标签空间重叠）：
   - `is_f64()`：单条无符号整数比较即可判定（`bits <= MAX_F64_ENCODED` 或偏移减法判断）。
   - 标签位（3-bit tag 位于 `[50:48]`，低 48 位载荷）：
     - `Tag::I32`：低 32 位为有符号 `i32`（`as_i32()` 零指令零分支强转）。
     - `Tag::Immediate`：二级子标签区分 `Undefined`、`Null`、`False`、`True`、`Empty`（TDZ/未初始化槽）、`Exception`（异常哨兵）。
     - `Tag::Symbol`：低 32 位为 `SymbolId(u32)`。
     - `Tag::SmallBigInt`：低 48 位有符号定长整数 fast-path（覆盖 `[-2^47, 2^47-1]`）。
     - `Tag::Str`：48-bit 8 字节对齐 `GcPtr`（指向 `JsStr`）。
     - `Tag::Obj`：48-bit 8 字节对齐 `GcPtr`（指向 `JsObj`，含函数/数组/正则/Promise 等，实现 `is_ptr()` 单条位掩码判别）。
     - `Tag::HeapBigInt` / `Tag::Env`：内部 GC 堆单元引用。
2. 提供零分支或单周期热路径方法：`from_f64(f64)`（`-0.0` 按需求保留 IEEE 位型，整数算术结果优先归一化为 `I32` 或按需构造 `from_number`）、`from_i32(i32)`、`from_bool(bool)`（位运算无分支构造）、`as_f64_unchecked()`、`as_i32()`、`to_number_f64()`、`is_heap_ptr()`、`gc_ptr_raw()`、`with_gc_ptr(ptr)`。
3. 实现 ECMA-262 抽象操作基础原语：`to_boolean(Value) -> bool`（`undefined`/`null`/`false`/`+0.0`/`-0.0`/`NaN`/`0i32` 返回 `false`；字符串长度为 0 判定留接口钩子）、`same_value(a, b)`、`same_value_zero(a, b)`、`strict_eq_primitive(a, b)`。
4. 在 `span.rs` 定义 `Span { start: u32, len: u32 }` 与 `SourceLoc { line: u32, col: u32 }`；在 `error.rs` 用 `thiserror` 定义统一 `JsErrorKind`（`Syntax`/`Reference`/`Type`/`Range`/`Uri`/`Internal`/`Interrupt`/`MemoryLimit`）及 `CoreError`。
5. 通过 `const { assert!(size_of::<Value>() == 8) }` 在编译期锁定大小，并验证所有标签在 ARM64 48-bit 虚拟地址与高地址指针（含 macOS 用户态地址空间）下无截断冲突。

## 三、相对参考路径

- `./crate/rejs_core/src/`
- `./skill/rust.md`
- `../git/hermes/include/hermes/VM/HermesValue.h`
- `../git/quickjs/quickjs.h`

## 四、验收标准与执行命令

1. 为 `Value` 编写详尽测试：边界浮点（`NaN`、`-0.0`、`+Inf`、`-Inf`、次正规数、`f64::MAX`）、`i32::MIN..=i32::MAX`、48-bit 高低端对齐指针往返、`same_value(-0.0, 0.0) == false`、`same_value(NaN, NaN) == true`。
2. 运行 `./sh/clippy.sh` 零告警。
3. 运行 `./test.sh` 全绿通过。
