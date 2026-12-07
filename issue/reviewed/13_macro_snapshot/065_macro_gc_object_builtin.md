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
- `../git/v8/src/torque/torque-compiler.cc`（编译期 DSL 编译器主流程：对照过程宏的编译期职责划分）
- `../git/v8/src/torque/implementation-visitor.h`（从声明生成代码的访问器骨架）
- `../git/v8/src/torque/instance-type-generator.cc`（由类声明批量生成类型判别代码 = 对照 `#[js_object]` 偏移常量生成）
- `../git/v8/src/torque/layout-loader.cc`（类布局（字段偏移）的加载与校验）
- `../git/v8/src/objects/objects-body-descriptors-inl.h`（逐类型的 GC 描述符：遍历指针字段 = 对照 `#[derive(GcTrace)]`）
- `../git/v8/src/objects/instance-type-checker.h`（批量生成的类型判别器 = 对照 `match_u32!`）
- `../git/v8/src/objects/object-macros.h`（类声明宏：统一生成样板）
- `../git/v8/src/objects/object-list-macros.h`（对象清单宏：一处声明多处展开的 DSL）
- `../git/v8/src/interpreter/bytecodes.h`（`BYTECODE_LIST` 宏 DSL：单清单生成枚举/元数据/访求值）
- `../git/brimstone/src/brimstone_macros/src/`

## 四、验收标准与执行命令

1. 通过 `cargo add -p rejs_macro proc-macro2 quote syn`（完整特性按需开启），确认无运行期依赖泄漏至引擎 crate。
2. 编写展开与 `trybuild` / 单元测试：验证 `#[derive(GcTrace)]` 拒绝隐式 `String`/`Vec` 字段、正确访问标记字段、`#[js_object]` 偏移常量准确、`match_u32!` 匹配全分支等价。
3. `./sh/clippy.sh` 与 `./test.sh` 全绿通过。

## Dev Execution Report
- Runner: claude CLI (default, effort=high)
- Branch: issue/065_macro_gc_object_builtin
- Elapsed: 1419.4s
- Log: /tmp/reweb/log/dev-065_macro_gc_object_builtin-20261207-060759.log
- Gates (L1-diff): Gate 1 (fmt + oxlint), Gate 2 (clippy + no-allow + <=800 lines), Gate 3 (feature matrix), Gate 4 (nextest)
- Diff: Cargo.lock                                         |   127 +;  crate/rejs_core/src/error.rs                       |    98 +-;  crate/rejs_core/src/lib.rs                         |    18 +-;  crate/rejs_core/src/span.rs                        |    73 +;  crate/rejs_core/src/value.rs                       |   470 +;  crate/rejs_core/tests/span_error.rs                |    69 +;  crate/rejs_core/tests/value.rs                     |   241 +;  crate/rejs_macro/Cargo.toml                        |     8 +;  crate/rejs_macro/README.mdt                        |     3 +;  crate/rejs_macro/i18n/zh/README.md                 |   117 +;  crate/rejs_macro/src/gc_trace.rs                   |   353 +;  crate/rejs_macro/src/js_builtin.rs                 |   373 +;  crate/rejs_macro/src/js_object.rs                  |   206 +;  crate/rejs_macro/src/lib.rs                        |    81 +-;  crate/rejs_macro/src/match_u32.rs                  |    94 +;  crate/rejs_macro/tests/gc_trace.rs                 |   329 +;  crate/rejs_macro/tests/js_builtin.rs               |   104 +;  crate/rejs_macro/tests/js_object.rs                |   173 +;  crate/rejs_macro/tests/match_u32.rs                |    81 +;  crate/rejs_macro/tests/ui.rs                       |     9 +;  .../tests/ui/gc_trace_rejects_conflicting_mark.rs  |    29 +;  .../ui/gc_trace_rejects_conflicting_mark.stderr    |     5 +;  .../tests/ui/gc_trace_rejects_hidden_ptr.rs        |    23 +;  .../tests/ui/gc_trace_rejects_hidden_ptr.stderr    |     5 +;  .../rejs_macro/tests/ui/gc_trace_rejects_string.rs |    21 +;  .../tests/ui/gc_trace_rejects_string.stderr        |     5 +;  .../ui/gc_trace_requires_generic_annotation.rs     |    20 +;  .../ui/gc_trace_requires_generic_annotation.stderr |     5 +;  .../tests/ui/js_builtin_rejects_borrowed_return.rs |    11 +;  .../ui/js_builtin_rejects_borrowed_return.stderr   |     5 +;  .../rejs_macro/tests/ui/js_builtin_rejects_cfg.rs  |    12 +;  .../tests/ui/js_builtin_rejects_cfg.stderr         |     5 +;  .../tests/ui/js_object_requires_array_tail.rs      |    10 +;  .../tests/ui/js_object_requires_array_tail.stderr  |     5 +;  .../tests/ui/js_object_requires_repr_c.rs          |    13 +;  .../tests/ui/js_object_requires_repr_c.stderr      |     5 +;  crate/rejs_unicode/README.md                       |    73 +;  crate/rejs_unicode/README.mdt                      |     3 +;  crate/rejs_unicode/examples/basic.rs               |    21 +;  crate/rejs_unicode/gen/README.md                   |    45 +;  crate/rejs_unicode/gen/unicode_gen.py              |   907 ++;  crate/rejs_unicode/i18n/zh/README.md               |    62 +;  crate/rejs_unicode/src/case.rs                     |   212 +;  crate/rejs_unicode/src/lib.rs                      |    28 +;  crate/rejs_unicode/src/norm.rs                     |   159 +;  crate/rejs_unicode/src/prop.rs                     |   490 +;  crate/rejs_unicode/src/prop_name.rs                |   120 +;  crate/rejs_unicode/src/script_name.rs              |   185 +;  crate/rejs_unicode/src/table.rs                    |   191 +;  crate/rejs_unicode/tests/case.rs                   |   110 +;  crate/rejs_unicode/tests/normalize.rs              |    68 +;  crate/rejs_unicode/tests/property.rs               |   211 +;  crate/rejs_unicode/ucd/VERSION                     |     1 +;  crate/rejs_unicode/ucd/case_data.bin               |   Bin 0 -> 36668 bytes;  crate/rejs_unicode/ucd/case_index.bin              |   Bin 0 -> 8704 bytes;  crate/rejs_unicode/ucd/case_page.bin               |   Bin 0 -> 14848 bytes;  crate/rejs_unicode/ucd/ccc_index.bin               |   Bin 0 -> 8704 bytes;  crate/rejs_unicode/ucd/ccc_page.bin                |   Bin 0 -> 17664 bytes;  crate/rejs_unicode/ucd/compose_data.bin            |   Bin 0 -> 9256 bytes;  crate/rejs_unicode/ucd/compose_index.bin           |   Bin 0 -> 8704 bytes;  crate/rejs_unicode/ucd/compose_page.bin            |   Bin 0 -> 13824 bytes;  crate/rejs_unicode/ucd/flag_index.bin              |   Bin 0 -> 69632 bytes;  crate/rejs_unicode/ucd/flag_page.bin               |   Bin 0 -> 184832 bytes;  crate/rejs_unicode/ucd/fold_data.bin               |   Bin 0 -> 17904 bytes;  crate/rejs_unicode/ucd/fold_index.bin              |   Bin 0 -> 8704 bytes;  crate/rejs_unicode/ucd/fold_len.bin                |     1 +;  crate/rejs_unicode/ucd/fold_off.bin                |   Bin 0 -> 5928 bytes;  crate/rejs_unicode/ucd/fold_page.bin               |   Bin 0 -> 14848 bytes;  crate/rejs_unicode/ucd/gc_index.bin                |   Bin 0 -> 8704 bytes;  crate/rejs_unicode/ucd/gc_page.bin                 | 13319 +++++++++++++++++++;  crate/rejs_unicode/ucd/nfd_data.bin                |   Bin 0 -> 21104 bytes;  crate/rejs_unicode/ucd/nfd_index.bin               |   Bin 0 -> 8704 bytes;  crate/rejs_unicode/ucd/nfd_page.bin                |   Bin 0 -> 19968 bytes;  crate/rejs_unicode/ucd/nfkd_data.bin               |   Bin 0 -> 41956 bytes;  crate/rejs_unicode/ucd/nfkd_index.bin              |   Bin 0 -> 8704 bytes;  crate/rejs_unicode/ucd/nfkd_page.bin               |   Bin 0 -> 34816 bytes;  crate/rejs_unicode/ucd/script_index.bin            |   Bin 0 -> 8704 bytes;  crate/rejs_unicode/ucd/script_page.bin             |   Bin 0 -> 42240 bytes;  crate/rejs_unicode/ucd/scx_data.bin                |     1 +;  crate/rejs_unicode/ucd/scx_index.bin               |   Bin 0 -> 8704 bytes;  crate/rejs_unicode/ucd/scx_len.bin                 |   Bin 0 -> 119 bytes;  crate/rejs_unicode/ucd/scx_off.bin                 |   Bin 0 -> 476 bytes;  crate/rejs_unicode/ucd/scx_page.bin                |   Bin 0 -> 19968 bytes;  crate/rejs_unicode/ucd/string_prop_meta.bin        |   Bin 0 -> 112 bytes;  crate/rejs_unicode/ucd/string_prop_range.bin       |   Bin 0 -> 1280 bytes;  crate/rejs_unicode/ucd/string_prop_seq.bin         |   Bin 0 -> 111648 bytes;  crate/rejs_unicode/ucd/ucanon_data.bin             |   Bin 0 -> 13828 bytes;  crate/rejs_unicode/ucd/ucanon_index.bin            |   Bin 0 -> 8704 bytes;  crate/rejs_unicode/ucd/ucanon_len.bin              |     1 +;  crate/rejs_unicode/ucd/ucanon_off.bin              |   Bin 0 -> 4576 bytes;  crate/rejs_unicode/ucd/ucanon_page.bin             |   Bin 0 -> 10752 bytes;  91 files changed, 19407 insertions(+), 7 deletions(-)
