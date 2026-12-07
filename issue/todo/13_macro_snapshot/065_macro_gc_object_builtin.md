# 065 实现 rejs_macro 零-dyn GC/对象/内建过程宏与 match_u32!

目标包: `rejs_macro`
目标文件: `crate/rejs_macro/Cargo.toml`, `crate/rejs_macro/src/{lib.rs,gc_trace.rs,js_object.rs,js_builtin.rs,match_u32.rs}`
前置依赖: `001r1`

## 一、背景与动机

`../git/brimstone` 的 `brimstone_macros`（`match_u32!`）与声明宏极大简化了字节码/对象样板代码，但依赖了 `dyn VirtualObject` 虚表（违反 `skill/rust.md` 禁止热路径 `dyn` 红线）。本单在独立纯编译期过程宏包 `rejs_macro` 中实现零 `dyn` 过程宏，静态生成 `GcTrace`、尾部变长内联槽偏移及 `const` 内建函数描述符表，从源头保证全仓库代码整洁高效、单文件可控。

## 二、核心设计与规范要求

1. **`#[derive(GcTrace)]`（`gc_trace.rs`）**：
   - 自动扫描结构体/枚举字段中的 `GcPtr<T>`/`Value` 并生成静态无虚表 `trace(&self, tracer: &mut Tracer)` 方法。
   - **编译期安全断言**：自动生成 `const { assert!(!core::mem::needs_drop::<Self>()) }`（针对受 Nursery 管理且未声明 `#[gc(allow_finalizer)]` 的单元），编译器直接拦截一切潜在 Nursery 析构泄漏！
2. **`#[js_object]`（`js_object.rs`）**：
   - 为带固定头 + 尾部负载 + 末尾可变内联槽 `[Value; N]` 的子类生成 `#[repr(C)]` 校验、内联槽起止偏移常量与零开销安全强转辅助方法。
3. **`#[js_builtin]`（`js_builtin.rs`）**：
   - 标注内建方法块，编译期零堆分配展开为静态 `const` 函数/访问器/长度描述数组，供 `rejs_builtin`/`rejs_wasm`/`rejs_temporal`/`rejs_intl` 复用。
4. **`match_u32!`（`match_u32.rs`）**：
   - 参照 `../git/brimstone/src/brimstone_macros/src/match_u32.rs`，在词法器/正则码点流上把静态字符/转义组合字面量展开为单指令 `u32` / `u64` 位比较分支，提升解码吞吐。

## 三、相对参考路径

- `./crate/rejs_macro/src/`
- `./skill/rust.md`
- `../git/brimstone/src/brimstone_macros/src/`

## 四、验收标准与执行命令

1. 通过 `cargo add -p rejs_macro proc-macro2 quote syn`（完整特性按需开启），确认无运行期依赖泄漏至引擎 crate。
2. 编写展开与 `trybuild` / 单元测试：验证 `#[derive(GcTrace)]` 拒绝隐式 `String`/`Vec` 字段、正确访问标记字段、`#[js_object]` 偏移常量准确、`match_u32!` 匹配全分支等价。
3. `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
