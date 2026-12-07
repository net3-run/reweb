# rejs_gc

rejs 引擎的单线程分代垃圾回收器。

新生代采用 Bump 指针线性分配，Minor GC 直接把存活对象晋升到老生代；根句柄存放在永不搬移的固定页中，持久句柄带 32 位代际防 ABA。整个包无锁、无原子、无虚表、无哈希表。

## 堆头

每个受管单元以 8 字节 `GcHeader` 开头。

低位的第 0 位区分两种形态：置位时，其余位无损保存 8 字节对齐的转发地址；清零时，第 1–2 位是三色标记，第 3–7 位依次表示老生代、大对象、析构器、宿主指针与固定对象，第 8–15 位是 `CellKind`，第 16–47 位是含堆头的对齐总字节数，高 16 位留给字符串与对象子类内联标志。

转发只用一位标签，因此 64 位地址空间里任意 8 字节对齐地址都能完整编码，不会与正常堆头碰撞。

## 新生代与疏散

`Nursery` 默认 2 MiB，最大 4 MiB。原生平台通过 `mmap`（Windows 为 `VirtualAlloc`）预留区域，并校验地址落在 48 位 `Value` 载荷内；Miri 下改用 64 KiB 的 `std::alloc` 区域。

`alloc_fast` 只比较游标与区域末尾；超过 32 KiB 的对象直接进入老生代大对象路径。

一次 Minor GC 就是一趟 Cheney 疏散：扫描根、固定页句柄、持久句柄与记忆槽，把新生代存活对象直接复制到老生代，在新生代堆头写入 Bit-0 转发地址并就地更新引用。全部复制完成后才把游标归零。老生代超过软限额时，疏散仍会完整结束，再返回 `MemoryLimit`。

老生代对象写入新生代指针时调用 `Heap::write_barrier` 登记槽位，下一次 Minor GC 会扫描并更新该槽位。

## 根与句柄

`HandleScope` 的槽位来自 512 槽的固定页，页地址不会因扩容而移动；槽位带内部可变性，原生 C 句柄保存的指针在多次 GC 后仍可读写。退出作用域只移动水位指针，`EscapeHandleScope` 把一个返回值提升到父作用域。

`PersistentTable` 为跨作用域根分配带代际的槽位；释放后槽位可复用，但代际递增，旧句柄无法读写新占用者。

## 根扫描协议

`rejs_gc` 不依赖 `rejs_vm`。上层通过纯函数指针注册根：

```rust
use rejs_gc::{RootHook, Tracer};

fn scan_stack(tracer: &mut Tracer, _opaque: usize) {
  // 上层在这里用 tracer.trace_value_slot(&mut reg) 扫描寄存器栈、
  // Shape 原型表与 Symbol 原子根。
}

fn sweep_atom(_mark: bool, _opaque: usize) {
  // 标记开始与清扫开始时各调用一次，用于通知 AtomTable。
}

let hook = RootHook {
  scan_stack,
  sweep_atom,
  opaque: 0,
};
```

未注册根就直接触发 Minor GC 会在调试构建中触发断言，避免静默漏根。

## 使用

```rust
use rejs_core::{HeapTag, Value};
use rejs_gc::{CellKind, CellOps, GcHeader, Heap, RootHook, Tracer};

fn scan_stack(_tracer: &mut Tracer, _opaque: usize) {}
fn sweep_atom(_mark: bool, _opaque: usize) {}
fn trace_obj(_header: *mut GcHeader, _tracer: &mut Tracer) {}

fn example() -> rejs_gc::Result<()> {
  let heap = Heap::new()?;
  heap.set_root_hook(RootHook {
    scan_stack,
    sweep_atom,
    opaque: 0,
  });
  heap.register_cell_ops(
    CellKind::Obj,
    CellOps {
      trace: trace_obj,
      finalize: None,
    },
  );

  let scope = heap.handle_scope();
  let cell = heap.alloc_cell(CellKind::Obj, 16)?;
  let value = Value::from_heap_ptr(cell, HeapTag::Cell);
  let handle = scope.alloc(value);

  heap.collect_minor()?;

  // 句柄已原地更新为晋升后的地址。
  let moved = heap.handle_get(handle);
  assert_ne!(moved.to_bits(), value.to_bits());
  Ok(())
}
```

`CellOps` 表按 `CellKind` 索引，由对象层与虚拟机在启动时注册静态 `trace`/`finalize` 函数；`#[derive(GcTrace)]` 生成的追踪方法不需要虚表。

## 约束

本包不声明 `#[global_allocator]`，`rusty_alloc` 只由二进制入口启用；核心路径不使用任何哈希表，以满足 Miri 与单线程确定性要求。

按页卡片表与 BOT 由后续 007 接入；本阶段的老生代分配器只负责承接晋升对象与大对象，跨代写屏障使用最小记忆槽列表。
