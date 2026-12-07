# 059 构建 rejs_bench 统一评测 Trait、parity 指纹与多引擎特征适配器

目标包: `rejs_bench`
目标文件: `bench/rejs_bench/Cargo.toml`, `bench/rejs_bench/build.rs`, `bench/rejs_bench/src/{lib.rs,base.rs,parity.rs,engine/mod.rs,engine/rejs.rs,engine/quickjs.rs,engine/hermes.rs,engine/boa.rs,engine/v8.rs}`
前置依赖: `028`

## 一、背景与动机

按照 `./skill/bench.md`，基准对照库严禁污染主库 `rejs` 的依赖树，且必须使用统一 `EngineBench` Trait 在同机同频同输入条件下跑横向对比，并生成确定性结果指纹 `parity` 防止因某引擎提前报错或跑偏导致虚假加速比。同时通过条件 Cargo Feature（`bench-quickjs`、`bench-quickjs-ng`、`bench-hermes`、`bench-boa`、`bench-v8`）支持单引擎独立编测或全量对比。

## 二、核心设计与规范要求

1. **统一评测 Trait 与配置（`base.rs`）**：
   - 定义 `pub trait EngineBench`：`const NAME: &'static str;`、`fn new() -> Result<Self>`、`fn eval(&mut self, name: &str, src: &str) -> Result<BenchVal>`、`fn eval_bytecode(&mut self, bin: &[u8]) -> Result<BenchVal>`（可选能力）、`fn compile(&mut self, src: &str) -> Result<Vec<u8>>`、`fn memory_rss_kb(&self) -> u64`。
   - 统一预热轮次、迭代计时（`std::time::Instant` 排除休眠）、最小值/中位数/P99 与几何平均加速比计算。
2. **确定性等效指纹（`parity.rs`）**：
   - 所有实现运行相同基准脚本当中抽取标准输出哈希 + 返回值 `ihash::hash64` 校验和 `parity`；任意两个引擎结果不一致时立即中止汇报错误。
3. **五引擎特征隔离适配器（`engine/*.rs`, `build.rs`）**：
   - `rejs`：同时注册 `rejs-interp`（关闭 JIT）、`rejs-jit`（默认 JIT）两套被测配置。
   - `bench-quickjs` / `bench-quickjs-ng`：在 `build.rs` 直接通过 `cc` 编译 `../git/quickjs/` 或 `../git/quickjs-ng/` C 源码（`-O3` 同编译器同优化等级，保证公平）。
   - `bench-hermes`：通过预编译 `libhermesvm` 静态库（或 `hermes` CLI 子进程/C++ JSI 桩对标 `../git/hermes`）。
   - `bench-boa`：通过本地路径/版本可选引入 `boa_engine` 对标 Rust 竞品。
   - `bench-v8`：通过本地 `d8`/Node 或 `v8` 桩收集参考基线。
4. 全部依赖使用 `cargo add` 添加，结构化结果用 `sonic-rs` 输出 JSON（`--json`），兼容 `./skill/bench.md`。

## 三、相对参考路径

- `./bench/rejs_bench/`
- `./skill/bench.md`
- `./skill/rust.md`
- `../git/quickjs/`
- `../git/quickjs-ng/`
- `../git/hermes/`

## 四、验收标准与执行命令

1. 验证 `cargo check -p rejs_bench` 与 `cargo check -p rejs_bench --features bench-quickjs` 均编译通过，且 `rejs` 自身 `Cargo.toml` 零任何基准库污染。
2. 单元测试运行 `parity` 校验：同一段 JS 在 `rejs-interp`、`rejs-jit` 与 `quickjs` 下指纹 100% 一致。
3. `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
