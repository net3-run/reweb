# rejs_macro

rejs 引擎的编译期过程宏包。

所有宏只展开为静态、单态化的代码：不引入 trait 对象，不做堆分配，也不增加运行时查表，从源头保证引擎热路径没有动态分发。

## GC 追踪

`#[derive(GcTrace)]` 为结构体与枚举生成零虚表的追踪方法。

`GcPtr<T>` 与 `Value` 字段自动追踪，数组字段逐元素追踪：

```rust
use rejs_macro::GcTrace;

#[derive(GcTrace)]
struct Node {
  head: GcPtr<u8>,
  tail: Value,
  slot_li: [Value; 4],
  count: u32,
}
```

其余字段默认忽略。类型里嵌入了 GC 指针（如 `Option<GcPtr<T>>`）时必须显式选择，否则编译报错，避免漏标导致对象被提前回收。类型别名不会展开，同样需要显式标注：

- `#[gc(trace)]`：该字段自身实现了追踪方法，直接追踪。适用于包装类型；数组字段逐元素追踪。
- `#[gc(skip)]`：明确不追踪。

泛型参数字段不会自动追踪，必须显式标注；零尺寸的 `PhantomData` 标记直接忽略。

```rust
#[derive(GcTrace)]
#[gc(crate = crate::gc)]
struct Holder<T> {
  ptr: GcPtr<u8>,
  #[gc(trace)]
  maybe: MaybePtr<u8>,
  #[gc(skip)]
  weak: WeakPtr<u8>,
  payload: T,
}
```

默认引用 `::rejs_gc`，用 `#[gc(crate = 路径)]` 指向其他 crate 或模块。

未被新生代管理、或需要析构函数（finalizer）的类型，用 `#[gc(allow_finalizer)]` 关闭编译期 `needs_drop` 断言。泛型类型在单态化时执行该断言。

## 对象布局

`#[js_object]` 校验 `#[repr(C)]` 布局，并为末尾的内联槽数组生成偏移常量与零开销视图。

```rust
use rejs_macro::js_object;

#[js_object]
#[repr(C)]
pub struct SlotObj<const N: usize> {
  pub tag: u32,
  pub slot_li: [Value; N],
}
```

槽字段默认为最后一个字段；也可用 `#[js(slot)]` 显式标注该末尾字段。槽元素须为非零尺寸类型（通常即 `Value`），零尺寸元素会让所有槽落到同一地址，宏在编译期直接拒绝。

生成的关联项：

- `INLINE_SLOT_START`、`INLINE_SLOT_END`：内联槽起止字节偏移。
- `INLINE_SLOT_SIZE`、`INLINE_SLOT_COUNT`、`SIZE`：槽宽、槽数与对象总大小。
- `inline_slot_li()`、`inline_slot_li_mut()`：对象的槽切片视图。
- `inline_slot_at()`、`inline_slot_at_mut()`：按下标取槽。
- `inline_slot_offset()`、`is_inline_slot_offset()`：编译期偏移查询。

## 内建方法表

`#[js_builtin]` 把内建方法块展开为静态常量表，不分配堆内存。

```rust
use rejs_macro::js_builtin;

#[js_builtin]
pub mod array {
  #[js(name = "push", length = 1, kind = method)]
  pub fn push(this: Value, arg_li: &[Value]) -> Value { /* ... */ }

  #[js(name = "length", kind = getter)]
  pub fn length(this: Value, _arg_li: &[Value]) -> Value { /* ... */ }
}
```

每个 `#[js(..)]` 函数生成一个 `BuiltinDesc` 常量，全部条目汇总到 `BUILTIN_LI`。`kind` 取 `function`、`method`、`getter`、`setter` 或 `constructor`，`length` 为声明长度，默认 0。未标注 `#[js]` 的函数保留为普通辅助函数。

同一块内的钩子必须使用同一签名，因为描述表存放的是同一种函数指针；返回值须为所有权类型或 `'static` 借用。同一张表内的 JS 名称必须唯一，getter 与 setter 也不能同名。表名可用 `table = 名称` 修改。

模块内只允许函数与 `use` 声明；未标注 `#[js]` 的函数作为普通辅助函数原样保留。生成的表是 `const`，可直接在常量上下文读取，如 `const LEN: usize = BUILTIN_LI.len();`。

`cfg` 条件需加在整个模块上；宏不支持逐函数的 `cfg`。

## 码点匹配

`match_u32!` 把匹配模式中的字符、字节与转义字面量改写为整数字面量。

```rust
use rejs_macro::match_u32;

enum Class {
  Lower,
  Other,
}

fn classify(code: u32) -> Class {
  match_u32!(match code {
    'a'..='z' => Class::Lower,
    _ => Class::Other,
  })
}
```

生成的是无后缀整数字面量，比较宽度由被匹配值的类型推断：`u32` 码点得到 32 位比较，打包的 `u64` 得到 64 位比较。范围模式与或模式一并改写，非字面量的范围端点保持原样；守卫表达式与分支体也保持原样。
