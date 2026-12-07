# 035 实现无栈 JsGenerator 挂起恢复与 ES2025/2026 Iterator 全套助手

目标包: `rejs_vm`, `rejs_builtin`
目标文件: `crate/rejs_vm/src/generator.rs`, `crate/rejs_builtin/src/iterator.rs`
前置依赖: `019`, `021`, `024`

## 一、背景与动机

无栈生成器将当前激活帧寄存器切片保存到 GC 托管堆节点，避免为协程分配 OS 线程栈。同时对照 [../../compat_matrix.nt](../../compat_matrix.nt)，三大浏览器已联合落地完整的 `Iterator` 家族方法与 `Iterator.prototype[Symbol.dispose]`（这是 `using it = gen()` 能工作的前提！），以及 ES2025/2026 `includes`/`join`/`zip`/`zipKeyed`。

## 二、核心设计与规范要求

1. **无栈挂起恢复机 `JsGenerator`（`generator.rs`）**：
   - 状态机：`SuspendedStart`、`SuspendedYield`、`Executing`、`Completed`（防递归重入抛 `TypeError`）。
   - 挂起时将寄存器切片 `reg_li: Box<[Value]>`、`saved_pc: u32`、上下文 `env_li` 及活跃 `iter_cleanup_stack` 保存入 GC 托管节点（全扫描 Trace）；恢复时精确拷回 `reg_buf`。
   - 完整实现 `.next(val)`、`.return(val)`（触发 `finally` 完成态展开）、`.throw(err)` 与 `yield*` 委托。
2. **ES2025/2026 `Iterator` 构造器与全套助手（`iterator.rs`）**：
   - 全部内建迭代器统一继承 `%Iterator.prototype%`；严禁 `new Iterator()` 直接实例化（抽象类校验抛 `TypeError`）；设置 `%Iterator.prototype%[Symbol.toStringTag]` 与 `.constructor` 访问器。
   - **必须实现 `Iterator.prototype[Symbol.dispose]()`**：存在 `.return` 方法时调用释放底层资源，支撑 `using it = generator()`。
   - 静态方法：`Iterator.from`、`Iterator.concat`、**`Iterator.zip`**、**`Iterator.zipKeyed`**。
   - 原型惰性方法：`map`、`filter`、`take`、`drop`、`flatMap`；消费方法：`reduce`、`toArray`、`forEach`、`some`、`every`、`find`、**`includes`**、**`join`**（重入回调一律走 `HandleScope` 根保护；提前终止或抛错必调底层 `.return()`）。

## 三、相对参考路径

- `./crate/rejs_vm/src/`
- `./crate/rejs_builtin/src/`
- `./skill/rust.md`
- `../git/v8/src/objects/js-generator.h`（`JSGeneratorObject`：`continuation` 与挂起的寄存器文件）
- `../git/v8/src/objects/js-generator.tq`（生成器对象字段类型声明）
- `../git/v8/src/builtins/generator.tq`（`next`/`return`/`throw`：状态机校验与恢复/释放）
- `../git/v8/src/builtins/builtins-generator-gen.cc`（`ResumeGenerator`：恢复寄存器并按续点跳转）
- `../git/v8/src/interpreter/interpreter-generator.cc`（`SwitchOnGeneratorState`/`SuspendGenerator`/`ResumeGenerator` 字节码）
- `../git/v8/src/interpreter/bytecode-generator.cc`（`BuildSuspendPoint`/`BuildGeneratorPrologue`/`yield*` 委托降维）
- `../git/v8/src/objects/js-iterator-helpers.h`（迭代器助手对象的内部槽）
- `../git/v8/src/builtins/iterator-helpers.tq`（`%IteratorPrototype%`、`[Symbol.dispose]` 与 `map`/`filter`/`take`/`drop`/`flatMap`/`reduce`/`toArray` 等）
- `../git/v8/src/builtins/iterator.tq`（`Iterator.from`/`concat` 与惰性迭代器基类）
- `../git/v8/src/builtins/iterator-from.tq`（`Iterator.from` 的迭代器适配）
- `../git/v8/src/builtins/builtins-iterator-gen.cc`（迭代器助手的 CSA 辅助）
- `../git/v8/src/runtime/runtime-generator.cc`（生成器关闭等运行时辅助）
- `../git/hermes/lib/VM/JSGeneratorObject.cpp`
- `../git/brimstone/src/js/runtime/generator_object.rs`

## 四、验收标准与执行命令

1. 单元测试验证：`yield*` `.throw()`/`.return()` 穿透、`using it = gen()` 退出作用域自动关闭生成器、`new Iterator()` 抛 `TypeError`、`Iterator.{concat,zip,zipKeyed}`、`Iterator.prototype.{includes,join}` 与触发提前终止自动 `.return()`。
2. 运行 `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
