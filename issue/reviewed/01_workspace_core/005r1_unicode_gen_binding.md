# 005r1 绑定 rejs_unicode 属性位与生成器并固化数据来源校验和

目标包: `rejs_unicode`
目标文件: `crate/rejs_unicode/src/{prop.rs,lib.rs}`, `crate/rejs_unicode/gen/{unicode_gen.py,README.md}`
前置依赖: `005`

## 一、背景与动机

对已归档的 `005` 做代码审查：生成器可复现（重新下载 UCD 17.0.0 并重跑 `gen/unicode_gen.py`，40 个产物与仓库逐字节一致），全部码点与 Python `unicodedata` 交叉比对 0 差异。留下三处会在后续演进中静默出错的弱点：`JS_WHITESPACE_BIT = 1 << 53` 是生成器 `BINARY_PROPERTY_LI` 长度的镜像魔数，Rust 侧没有任何编译期绑定；`gen/README.md` 记录了版本与下载 URL 但没有输入校验和；“表内索引来自可信生成数据”这一信任边界只在个别函数上写明。

## 二、核心设计与规范要求

1. **属性位与生成器绑定（`src/prop.rs`, `gen/unicode_gen.py`）**：
   - `JS_WHITESPACE_BIT` 改为由 `BinaryProperty` 枚举派生（如 `1u64 << (BinaryProperty::XidStart as u64 + 1)`），并用 `const` 断言把二元属性总数锁在 64 位以内。
   - 生成器侧同样断言属性数量与该位序一致：任一侧增删属性都在编译期或生成期报错，而不是静默漂移。
2. **数据来源固化（`gen/README.md`, `gen/unicode_gen.py`）**：
   - 记录全部输入文件（UCD 与 emoji 数据）的 sha256。
   - 生成器读取输入时校验；升级 Unicode 版本时必须有意识地更新校验和（提供显式开关用于重新生成校验和清单）。
3. **信任边界统一声明（`src/lib.rs`, `src/prop.rs`）**：
   - crate 文档写明：表内索引由 `gen/unicode_gen.py` 生成的可信数据给出，外层尺寸由 `const` 断言守住，内部索引不做运行时校验。
   - `general_category` 的文档写明返回值恒为具体类别，组合类别变体运行时不会返回。

## 三、相对参考路径

- `./crate/rejs_unicode/src/`
- `./crate/rejs_unicode/gen/`
- `./skill/rust.md`
- `../git/v8/src/strings/unicode.h`（Unicode 查询总接口：由 UCD 生成的查表数据如何对外暴露）
- `../git/v8/src/strings/unicode.cc`（生成的紧凑查表数据：位标志与索引表的常量写法）
- `../git/v8/src/strings/char-predicates.cc`（空白/行终结符位图：对照 `JS_WHITESPACE_BIT` 的语义来源）
- `../git/quickjs/unicode_gen.c`

## 四、验收标准与执行命令

1. `rg -n "<< 53" crate/rejs_unicode/src` 无命中，`JS_WHITESPACE_BIT` 由枚举派生且有 `const` 断言。
2. `gen/README.md` 含全部输入文件的 sha256；篡改任一输入后运行生成器会报错退出。
3. 重新运行生成器得到的 `ucd/*.bin`、`ucd/VERSION` 与生成的 `.rs` 同当前仓库逐字节一致。
4. `cargo +nightly clippy -p rejs_unicode --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths` 零告警，`cargo nextest run -p rejs_unicode` 全绿。

## Dev Execution Report
- Runner: claude CLI (default, effort=high)
- Branch: issue/005r1_unicode_gen_binding
- Elapsed: 1939.0s
- Log: /tmp/reweb/log/dev-005r1_unicode_gen_binding-20261207-064436.log
- Gates (L1-diff): Gate 1 (fmt + oxlint), Gate 2 (clippy + no-allow + <=800 lines), Gate 3 (feature matrix), Gate 4 (nextest)
- Diff: Cargo.lock                                         | 127 +++-;  crate/rejs_core/Cargo.toml                         |   2 +;  crate/rejs_core/README.mdt                         |   3 +;  crate/rejs_core/examples/atom.rs                   |  37 ++;  crate/rejs_core/i18n/zh/README.md                  |  67 +++;  crate/rejs_core/src/atom.rs                        | 665 +++++++++++++++++++++;  crate/rejs_core/src/lib.rs                         |  10 +-;  crate/rejs_core/src/predefined.rs                  | 474 +++++++++++++++;  crate/rejs_core/tests/atom.rs                      | 460 ++++++++++++++;  crate/rejs_gc/Cargo.toml                           |  12 +;  crate/rejs_gc/README.mdt                           |   3 +;  crate/rejs_gc/examples/basic.rs                    |  41 ++;  crate/rejs_gc/i18n/zh/README.md                    | 101 ++++;  crate/rejs_gc/src/cell.rs                          | 398 ++++++++++++;  crate/rejs_gc/src/error.rs                         |  24 +-;  crate/rejs_gc/src/header.rs                        | 337 +++++++++++;  crate/rejs_gc/src/lib.rs                           | 312 ++++++++++;  crate/rejs_gc/src/nursery.rs                       | 402 +++++++++++++;  crate/rejs_gc/src/root.rs                          | 384 ++++++++++++;  crate/rejs_gc/tests/header.rs                      | 106 ++++;  crate/rejs_gc/tests/heap.rs                        | 182 ++++++;  crate/rejs_gc/tests/root.rs                        | 194 ++++++;  crate/rejs_gc/tests/trace.rs                       | 209 +++++++;  crate/rejs_macro/i18n/zh/README.md                 |   6 +-;  crate/rejs_macro/src/js_builtin.rs                 |  42 +-;  crate/rejs_macro/src/js_object.rs                  |  32 +-;  crate/rejs_macro/src/lib.rs                        |   8 +-;  crate/rejs_macro/tests/gc_trace.rs                 |  76 +--;  crate/rejs_macro/tests/js_builtin.rs               |  13 +;  crate/rejs_macro/tests/js_object.rs                |  29 +;  crate/rejs_macro/tests/match_u32.rs                |  16 +;  crate/rejs_macro/tests/ui/gc_trace_rejects_arc.rs  |  21 +;  .../tests/ui/gc_trace_rejects_arc.stderr           |   5 +;  crate/rejs_macro/tests/ui/gc_trace_rejects_rc.rs   |  21 +;  .../rejs_macro/tests/ui/gc_trace_rejects_rc.stderr |   5 +;  .../rejs_macro/tests/ui/gc_trace_rejects_union.rs  |  20 +;  .../tests/ui/gc_trace_rejects_union.stderr         |   5 +;  crate/rejs_macro/tests/ui/gc_trace_rejects_vec.rs  |  21 +;  .../tests/ui/gc_trace_rejects_vec.stderr           |   5 +;  .../tests/ui/js_builtin_rejects_duplicate_name.rs  |  16 +;  .../ui/js_builtin_rejects_duplicate_name.stderr    |   5 +;  .../tests/ui/js_builtin_rejects_empty_module.rs    |   6 +;  .../ui/js_builtin_rejects_empty_module.stderr      |   5 +;  .../ui/js_builtin_rejects_non_function_item.rs     |   9 +;  .../ui/js_builtin_rejects_non_function_item.stderr |   6 +;  .../ui/js_builtin_rejects_signature_mismatch.rs    |  16 +;  .../js_builtin_rejects_signature_mismatch.stderr   |   8 +;  .../tests/ui/js_object_rejects_duplicate_slot.rs   |  14 +;  .../ui/js_object_rejects_duplicate_slot.stderr     |   6 +;  .../ui/js_object_rejects_generic_zero_size_slot.rs |  14 +;  ...js_object_rejects_generic_zero_size_slot.stderr |  11 +;  .../tests/ui/js_object_rejects_non_tail_slot.rs    |  13 +;  .../ui/js_object_rejects_non_tail_slot.stderr      |   6 +;  .../tests/ui/js_object_rejects_packed.rs           |  12 +;  .../tests/ui/js_object_rejects_packed.stderr       |   5 +;  .../tests/ui/js_object_rejects_zero_size_slot.rs   |  12 +;  .../ui/js_object_rejects_zero_size_slot.stderr     |   5 +;  crate/rejs_unicode/gen/README.md                   |  31 +-;  crate/rejs_unicode/gen/unicode_gen.py              | 222 ++++++-;  crate/rejs_unicode/src/lib.rs                      |  12 +;  crate/rejs_unicode/src/prop.rs                     |  78 ++-;  crate/rejs_unicode/src/prop_name.rs                |  57 ++;  62 files changed, 5336 insertions(+), 108 deletions(-)
