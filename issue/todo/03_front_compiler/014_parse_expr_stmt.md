# 014 实现递归下降 + Pratt 解析器、ASI 与 Cover Grammar

目标包: `rejs_parse`
目标文件: `crate/rejs_parse/src/{parser.rs,expr.rs,stmt.rs,class.rs,pattern.rs,module.rs}`
前置依赖: `013`

## 一、背景与动机

JavaScript 语法存在诸多上下文敏感难题：自动分号插入（ASI）、括号内箭头函数参数列表 vs 括号表达式（CoverParenthesizedExpressionAndArrowParameterList）、数组/对象字面量 vs 解构赋值左值（Cover Grammar）、`async` 与 `await`/`yield` 上下文关键字、以及严格的 Early Error 检查。本单将解析器按职责拆分为 6 个内聚模块文件（单文件 <= 800 行），完整实现 ES2023+ 主体语法。

## 二、核心设计与规范要求

1. **Pratt 运算符优先级解析器（`expr.rs`）**：
   - 精确实现 18 级优先级与右结合（`**`、`=`、`?:`），区分严格指数左值禁止一元运算符（`-2 ** 2` 抛 `SyntaxError`）。
   - 正确解析可选链 `a?.b?.[c]?.(x)` 及短路传播语义（同时禁止带标签模板跟在可选链后 ``a?.b`x` ``）。
   - 解析括号表达式后前瞻 `=>` 触发 Cover Grammar 重解释为 `ArrowFunc`（严格校验剩余参数后置、重复形参、非法解构等 Early Error）。
2. **解构与模式匹配（`pattern.rs`）**：
   - `parse_assignment_target` 将已解析的 `ObjectLit`/`ArrayLit` 无回溯或 O(N) 线性重映射为 `Pat`（用于 `([a, b = 1] = x)`、`for ({k} of list)`）。
3. **语句、作用域、ASI 与显式资源管理（`stmt.rs`）**：
   - 精准实现 ECMA-262 三条 ASI 规则（换行遇受限产生式 `return`/`throw`/`break`/`continue`/`++`/`--`/`yield`、块结束 `}` 或 EOF、非法 token 前换行）。
   - 支持 ES2026 显式资源管理语法：`using x = expr` 与 `await using x = expr`（含 `for (using x of list)` / `for await (await using x of list)`），块顶层位置校验（非块顶层抛 `SyntaxError`）与 ASI 边界（`using` 后禁止换行接标识）。
   - 严格区分函数声明/块级函数/`let`/`const`/`class`、`for..in`/`for..of`/`for await..of` 头部消歧、`switch`/`try-catch-finally`（含 ES2019 无绑定 `catch {}`）。
   - 解析 `"use strict"` 指令序言并检查 `with`/八进制/保留字/`eval`/`arguments` 绑定等早期错误。
4. **类与私有成员（`class.rs`）**：
   - 支持 `class extends`、方法、getter/setter、计算属性名、公共实例/静态字段、`#private` 字段/方法/getter/setter（收集类作用域私有符号表校验未声明私有访问）、`static { ... }` 静态初始化块、以及 `#x in obj` 品牌检查。
5. **ES Module 与 Import Attributes（`module.rs`）**：
   - 支持全部 `import` / `export` 变体（默认、命名、命名空间 `* as ns`、重导出 `export * from`、`export { a as default }`）、ES2025 **Import Attributes**（`import data from "./x.json" with { type: "json" }` 与 `import("./x.json", { with: { type: "json" } })`）以及模块顶层 `await` 标记。
6. 维护递归深度上限 `MAX_PARSE_DEPTH`（如 512），恶意深嵌套源码返回结构化 `SyntaxError` 而绝不栈溢出。

## 三、相对参考路径

- `./crate/rejs_parse/src/`
- `./skill/rust.md`
- `../git/quickjs/quickjs.c`
- `../git/hermes/lib/Parser/JSParserImpl.cpp`

## 四、验收标准与执行命令

1. 单元测试覆盖：ASI 全分支、箭头函数 Cover Grammar 与嵌套默认解构、`class` `#private` 静态块、ESM 全导出组合、深度 10000 层嵌套括号安全报错不崩栈、Early Errors（如重复 `let`、非法 `break`/`continue`、`await` 在同步函数内）。
2. 运行 `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
