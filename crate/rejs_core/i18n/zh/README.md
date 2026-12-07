[![crates.io](https://img.shields.io/crates/v/rejs_core.svg)](https://crates.io/crates/rejs_core) [![docs.rs](https://img.shields.io/docsrs/rejs_core)](https://docs.rs/rejs_core) [![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# rejs_core

rejs 引擎的底层原语。

提供 64 位 NaN 装箱值、驻留原子标识、源码区间与统一错误类型。crate 不依赖垃圾回收器与对象模型，堆引用只以 48 位裸地址传递。

## 值编码

`Value` 把一个机器字用于数字、布尔、`null`、`undefined`、符号与堆指针。所有非 `f64` 载荷位于负静默 NaN 空间，判断数字只需一次无符号比较。

- `Value::from_number`：能精确往返的整数以原生 `i32` 标签存储，其余走 IEEE-754。
- `Value::canonicalize_f64`：所有 NaN 归一为规范正 NaN，避免 x86_64 默认 NaN 与标签冲突。
- `Value::same_value` / `same_value_zero` / `strict_eq_primitive`：ECMAScript 相等语义；字符串与堆大整数由对象层解析。

## 原子驻留

`AtomId` 是 32 位整数句柄，属性查找只做整数比较：

- 第 31 位置位：`0..=2147483647` 的内联数组下标，零分配、零查表。
- 第 31 位清零且小于 `PREDEFINED_COUNT`：编译期预定义内建名与知名符号。
- 第 31 位清零且不小于 `PREDEFINED_COUNT`：运行时驻留槽位。

`AtomTable` 将 Latin1 与 UTF-16 载荷分开存放，并跨编码去重。驻留规范数字字符串与 `try_from_inline_index` 得到同一编号，数组下标键与同文本字符串键恒等。`2147483648..=4294967294` 驻留为带标记的条目，`as_array_index` 通过一次标志位检测取回数值，不会与位 31 碰撞。

符号、`#private` 名称与普通字符串分属独立命名空间。每个符号与每条 `#private` 声明各自唯一。符号和私有名支持标记清扫：存活原子的编号保持不变，被回收的槽位可复用，已失效的编号不得再使用。

```rust
use rejs_core::{AtomId, AtomTable, predefined};

let mut table = AtomTable::new();

let key = table.intern_latin1(b"length");
assert_eq!(Some(key), predefined::string_atom("length"));

let index = table.intern_latin1(b"123");
assert_eq!(index, AtomId::try_from_inline_index(123).unwrap());
assert_eq!(table.as_array_index(index), Some(123));

let high = table.intern_latin1(b"2147483648");
assert_eq!(table.as_array_index(high), Some(2_147_483_648));

let iterator = predefined::well_known_symbol("Symbol.iterator").unwrap();
assert_ne!(table.intern_latin1(b"Symbol.iterator"), iterator);
```

## 接口

### 值

- `Value`：NaN 装箱值，提供编码、解码、类型判定与相等比较。
- `HeapTag`：堆指针的单元种类标签。

### 原子

- `AtomId`：内联下标编码，`to_bits` / `from_bits` 序列化。
- `AtomTable`：`intern_latin1`、`intern_utf16`、`intern_symbol`、`intern_private`。
- `AtomTable::as_array_index`：还原数组下标。
- `AtomTable::atom_str` / `atom_kind`：只读文本视图与命名空间。
- `AtomTable::mark_atom` / `sweep_unmarked`：符号与私有名的生命周期回收。
- `predefined::string_atom` / `well_known_symbol` / `name_of`：编译期固定原子查询。

### 区间与错误

- `Span` / `SourceLoc`：字节区间与行列位置。
- `CoreError` / `JsErrorKind`：编译与运行时共用的错误载荷。
