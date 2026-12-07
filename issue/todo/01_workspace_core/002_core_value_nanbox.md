# 002 实现负 qNaN 空间 64-bit NaN-boxing 值表示与核心错误类型

目标包: `rejs_core`
目标文件: `crate/rejs_core/src/{lib.rs,value.rs,span.rs,error.rs}`
前置依赖: `001r1`

## 一、背景与动机

`Value` 是贯穿编译器、解释器、GC、对象系统、Tier-2/Tier-3 JIT 与 C ABI 的最热数据结构。QuickJS 的 64-bit `JSValue` 每次复制都需修改引用计数，而 Hermes 未设独立有符号 `i32` 标签；同时注意 IEEE-754 `+0.0` 的全零位型（`0x0000_0000_0000_0000`）禁止使用 `NonZeroU64` 原位直存。`rejs` 采用 `#[repr(transparent)] pub struct Value(u64);` 并保留原生 IEEE-754 `f64` 位型零取反直进浮点寄存器（热路径以 `Value::EMPTY` 哨兵代替 `Option<Value>`），将全部非 `f64` 标签严格锁定在**负静默 NaN 空间**，从根源消除正/负 NaN 空间混用及 x86_64 `-f64::NAN` 硬件输出（`0xFFF8_0000_0000_0000`）与指针标签的碰撞风险。

## 二、核心设计与规范要求

1. 定义 `#[repr(transparent)] #[derive(Copy, Clone)] pub struct Value(u64);`（**严禁 `#[derive(Eq, PartialEq)]`**，显式提供 `bits_eq`/`same_value`/`same_value_zero`/`strict_eq_primitive`，确保 `I32(42)` vs `F64(42.0)` 与 `NaN` 不致误用；全热路径使用 `Value::EMPTY` 哨兵代替 `Option<Value>`）：
   - 全部 `f64` 入口（包括算术结果与类型化数组读取）必经 `canonicalize_f64` 将所有正/负 NaN（含 x86_64 `0.0 / 0.0` 产出的 `0xFFF8_0000_0000_0000`）归一为正静默 `CANONICAL_NAN = 0x7FF8_0000_0000_0000`，同时无损保留 `+0.0`（`0x0000_0000_0000_0000`）、`-0.0`（`0x8000_0000_0000_0000`）至 `-Inf`（`0xFFF0_0000_0000_0000`）。
   - `is_f64()` 退化为**单条无符号比较**：`self.0 < 0xFFF8_0000_0000_0000`。
   - 全部标签独占高 16 位 `0xFFF8..=0xFFFF`（8 个 48-bit 载荷空间）：
     - `0xFFF8` (`Immediate`)：**保留 payload `0`（即 `0xFFF8_0000_0000_0000`）为毒哨兵**以捕获遗漏规范化的 x86_64 NaN；子标签 `1=Empty`、`2=Null`、`3=Undefined`（使 `is_nullish()` 单次位与比较 `(bits & !1) == (TAG_IMM | 2)`）、`4=False`、`5=True`（`from_bool(b)` 无分支 `(TAG_IMM | 4) | (b as u64)`）、`6=Exception`。
     - `0xFFF9` (`I32`)：高 16 位 `[47:32]` 强制清零，低 32 位存有符号 `i32`。
     - `0xFFFA` (`Symbol`)：低 32 位存 `SymbolId(u32)`（其生命周期在 `003`/`008` 由 `AtomTable` + GC 标记清扫管理，支持 ES2023 非注册 Symbol 弱键）。
     - `0xFFFB` (`SmallBigInt`)：低 48 位二补码定长整数（覆盖 `[-2^47, 2^47 - 1]`，`((bits as i64) << 16) >> 16` 解码；`SmallBigInt(0)` 强制不落入堆）。
     - `0xFFFC` (`Str`)：48-bit 8 字节对齐 `GcPtr<JsStr>`。
     - `0xFFFD` (`Obj`)：48-bit 8 字节对齐 `GcPtr<JsObj>`。
     - `0xFFFE` (`HeapBigInt`)：48-bit 8 字节对齐 `GcPtr<JsBigInt>`（绝对值保证超出 `SmallBigInt` 范围）。
     - `0xFFFF` (`Cell`)：内部 GC 单元指针（`JsEnv`/`Upvalue`/`AccessorPair`/`PropStore`/`ElemStore`/`Promise`/`RegExp` 等），实现 **`is_heap_ptr()` 单条无符号比较 `bits >= 0xFFFC_0000_0000_0000`**。
2. 指针编解码遵循 Miri Strict Provenance 与高地址安全协议：使用 `ptr.expose_provenance()` 与 `core::ptr::with_exposed_provenance_mut(bits & 0x0000_FFFF_FFFF_FFFF)`；对所有堆地址加 `debug_assert_eq!(addr & !0x0000_FFFF_FFFF_FFF8, 0)`（LA57/ARM64 LVA 低地址约束由 `rejs_gc` 段分配器在 `006` 强制保障）。
3. 提供零分支热路径：`from_number(f)`（`let i = f as i32; (i as f64).to_bits() == f.to_bits()` 自动排除 `-0.0`）、`from_i32`、`from_bool`、`as_f64_unchecked`、`as_i32`、`to_number_f64`；实现基础抽象操作：`to_boolean`（**显式覆盖 `SmallBigInt(0) -> false`** 与 `undefined`/`null`/`false`/`+0.0`/`-0.0`/`NaN`/`0i32`）、`same_value`、`same_value_zero`、`strict_eq_primitive`。
4. 在 `span.rs` 定义 `Span { start: u32, len: u32 }` 与 `SourceLoc { line: u32, col: u32 }`；在 `error.rs` 用 `thiserror` 定义统一 `JsErrorKind`（`Error`/`Eval`/`Syntax`/`Reference`/`Type`/`Range`/`Uri`/`Aggregate`/`Suppressed`/`Internal`/`Interrupt`/`MemoryLimit`）及 `CoreError`。

## 三、相对参考路径

- `./crate/rejs_core/src/`
- `./skill/rust.md`
- `../git/brimstone/src/js/runtime/value.rs`
- `../git/hermes/include/hermes/VM/HermesValue.h`

## 四、验收标准与执行命令

1. 编译期 `const { assert!(size_of::<Value>() == 8) }` 通过。
2. 单元测试覆盖：`+0.0`（全零位型）与 `-0.0` 精确往返、`SmallBigInt` 边界（`-2^47`, `2^47-1`, `SmallBigInt(0)` 的 `to_boolean == false`）、跨表示等价（`same_value(I32(0), F64(-0.0)) == false`、`same_value(I32(42), F64(42.0)) == true`、`strict_eq_primitive(I32(0), SmallBigInt(0)) == false`）、x86_64 `0xFFF8_0000_0000_0000` 与负 sNaN 规范化、以及 Miri Strict Provenance 指针往返。
3. 运行 `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
