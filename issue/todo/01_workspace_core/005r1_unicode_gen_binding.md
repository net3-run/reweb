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
