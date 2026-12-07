# 022 实现 %eval% 身份直/间接求值、Function 分离解析、全局 TDZ 与 with

目标包: `rejs_vm`
目标文件: `crate/rejs_vm/src/{eval.rs,global_env.rs}`
前置依赖: `020`, `021`

## 一、背景与动机

规范合规（test262）要求精准处理直接 `eval` 的运行时 `%eval%` 身份校验、`eval?.()` 可选调用降级、`new Function` 形参注入隔离、多段 `<script>` 增量全球词法遮蔽与 `GlobalPic` 协同失效、以及零冷路径税的 `with` 语句。

## 二、核心设计与规范要求

1. **直接 `eval` vs 间接 `eval`（`eval.rs`）**：
   - `EvalDirect` 指令在运行时**必须先校验被调 `eval` 绑定等于当前执行 Realm 的 `%eval%` 内建函数对象**——若被局部变量遮蔽则当场走普通函数调用，不触发直接 `eval`！
   - 按 ECMA-262 规范，可选调用 `eval?.("...")`、`window.eval(...)`、`(0, eval)(...)` 均强制走全局作用域**间接 `eval`**。
   - 严格直接 `eval` 隔离新环境；非严格直接 `eval` 支持向最近变量环境动态扩展绑定（结合 `015` 自底向上传播强制祖先使用命名 `JsEnv`）；非字符串实参原样返回。
2. **安全隔离解析的 `new Function(p1, ..., body)`（`eval.rs`）**：
   - 将所有形参文本以 `,` 拼接并单独验证 `FormalParameters` 语法后再独立解析 `FunctionBody`——**严禁直接整串拼接文本解析**（彻底杜绝 `new Function("a){", "}")` 语法逃逸漏洞！）。
3. **全局词法环境与 `with` 慢路径（`global_env.rs`）**：
   - `Realm::lexical_env` 存放全局 `let`/`const`/`class`（含 TDZ 与重复声明报错），多段顶层 `<script>` 共享并增量扩张时必须递增 `lexical_epoch` 失效关联 `GlobalPic`。
   - `with(obj)` 压入可选动态作用域链表并遵守 `Symbol.unscopables`，未含 `with` 函数 `has_dynamic_scope == false` 零开销。

## 三、相对参考路径

- `./crate/rejs_vm/src/`
- `./skill/rust.md`
- `../git/v8/src/runtime/runtime-compiler.cc`（`Runtime_ResolvePossiblyDirectEval`：`%eval%` 身份校验与直接/间接求值分派）
- `../git/v8/src/interpreter/bytecode-generator.cc`（`BuildCall`：直接 `eval` 调用点发射 `ResolvePossiblyDirectEval` 运行时调用）
- `../git/v8/src/codegen/compiler.cc`（`Compiler::GetFunctionFromEval`/`GetFunctionFromString`：eval 与 `Function` 构造器的编译入口）
- `../git/v8/src/parsing/parsing.cc`（`ParseFunction`：形参与函数体分离解析）
- `../git/v8/src/builtins/builtins-function.cc`（`BUILTIN(FunctionConstructor)`：形参拼接后单独解析）
- `../git/v8/src/objects/contexts.cc`（`Context::Lookup`：`with` 扩展、eval 声明、脚本上下文与 `unscopables` 处理）
- `../git/v8/src/ast/scopes.cc`（`DeclarationScope` 对 eval/函数/脚本的变量解析与 `ScopeInfo` 回放）
- `../git/v8/src/ast/scopes.h`（`Scope` 树与 eval/with 标记）
- `../git/v8/src/objects/scope-info.h`（`ScopeInfo::HasContextExtension`：动态作用域判定）
- `../git/v8/src/init/bootstrapper.cc`（脚本上下文与全局词法绑定的建立）
- `../git/hermes/lib/VM/Operations.cpp`
- `../git/quickjs/quickjs.c`

## 四、验收标准与执行命令

1. 单元测试验证：`{ let eval = fn; eval("1") }` 走普通调用而非直接 `eval`、`eval?.("x")` 走间接 `eval`、`new Function("a){", "}")` 准确抛 `SyntaxError`、两段 `<script>` `let` 遮蔽全局变量并失效 `GlobalPic`、`with` + `Symbol.unscopables`。
2. 运行 `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
