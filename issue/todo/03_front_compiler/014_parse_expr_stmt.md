# 014 实现递归下降 + Pratt 解析器、ASI 与 Cover Grammar

目标包: `rejs_parse`
目标文件: `crate/rejs_parse/src/{parser.rs,expr.rs,stmt.rs,class.rs,pattern.rs,module.rs}`
前置依赖: `013`

## 一、背景与动机

JavaScript 解析面临上下文关键字、ASI、Cover Grammar 与深度嵌套防爆栈等诸多精确规范约束。本单将 ES2026 解析器按职责拆分为 6 个 <= 800 行高内聚模块，确保 Cover Grammar、ES2026 显式资源管理、`Import Attributes`、私有成员检查与 Early Errors 全部精准无误，并适配各平台线程栈上限。

## 二、核心设计与规范要求

1. **Pratt 解析器与 Cover Grammar（`expr.rs`, `pattern.rs`）**：
   - 18 级运算符优先级、右结合与指数左值禁用一元（`-2 ** 2` 抛 `SyntaxError`）、可选链禁跟标签模板。
   - `parse_assignment_target` 线性将 `ObjectLit`/`ArrayLit` 转为 `Pat`；精确追踪 `CoverInitializedName`（`({ a = 1 })` 未转化为赋值/箭头参数则必报 `SyntaxError`）；禁止 `([a]) = [1]`、`async [no LT] (...) =>` 与 `=>` 前 `[no LT]` 违反规则。
2. **语句、ASI 与精确 ES2026 `using`/`await using`（`stmt.rs`）**：
   - 精准实现 ECMA-262 三条 ASI 规则与 `for (async of ...)` 禁制。
   - **`using` / `await using` 精确规则**：合法作用域为 **`Block`、`Module` 顶层、`FunctionBody`、`ClassStaticBlock` 与 `switch` `CaseClause`**（禁止于 `Script` 顶层、单语句分支 `if (c) using x = y`、`for-in` 与 `export using`）；仅限 `BindingIdentifier`（禁解构）且普通声明必带初始化器（`for (using x of y)` 除外）；上下文关键字语义（`for (using of y)`、`using = 1`、`using\nx = 1` 合法作普通标识符）；`await [no LT] using [no LT] BindingIdentifier`。
3. **类与私有成员（`class.rs`）**：
   - 完整支持 `#private` 字段/方法/访问器、`static {}`（内禁 `await`/`yield`）、`#x in obj` 品牌检查；Early Errors 拦截 `#constructor`、未声明 `#x`、`(#x) in obj` 与 `delete obj.#x`。
4. **ES Module 与 Import Attributes（`module.rs`）**：
   - 支持 `import ... from "..." [no LT] with { type: "json" | "text" }`、**重导出 `export ... from "..." [no LT] with { ... }`**（`with` 前严格 `[no LT]`）、动态 `import(x, { with: ... })`（重复属性键抛 `SyntaxError`）与 `Module` 顶层 `await` 标记（严格区别参数默认值内禁 `await`/`yield`）。
5. **递归安全与 Annex B 边界**：
   - 考虑 Debug 构建栈帧体积（2–4 KiB）与 Windows 默认 1 MiB 栈限制，锁定 **`MAX_PARSE_DEPTH = 256`** 并为冷报错路径标 **`#[inline(never)]`**；同步对齐 `issue/index.md` 的 Annex B 取舍清单。

## 三、相对参考路径

- `./crate/rejs_parse/src/`
- `./skill/rust.md`
- `../git/brimstone/src/js/parser/parser.rs`
- `../git/hermes/lib/Parser/JSParserImpl.cpp`

## 四、验收标准与执行命令

1. 单元测试覆盖：`using`/`await using` 全合法/非法位置与 `using of y`、`export ... with { ... }`、CoverInitializedName 残留报错、`async function f(x = await 1)` / `delete obj.#x` / `(#x) in obj` Early Error、10000 层嵌套安全返错。
2. 运行 `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
