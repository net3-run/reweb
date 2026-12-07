# 022 实现直接/间接 eval、Function、全局 TDZ 与隔离慢路径 with

目标包: `rejs_vm`
目标文件: `crate/rejs_vm/src/{eval.rs,global_env.rs}`
前置依赖: `020`, `021`

## 一、背景与动机

日常前端代码、模板引擎与测试套件（含 test262）高频依赖 `eval(...)`（区分 direct eval 与 indirect eval）、`new Function(...)` 以及全局顶层 `let`/`const`/`class` 的 TDZ 词法环境；部分老脚本也偶用 `with (obj)`。本单补全这些动态作用域与顶层执行语义，确保未使用 `eval`/`with` 的普通代码零额外开销。

## 二、核心设计与规范要求

1. **直接 `eval` vs 间接 `eval`（`eval.rs`）**：
   - 编译期仅当标识符字面名称为 `eval` 且以直接调用形式 `eval(...)` 出现时，发射 `EvalDirect` 指令（携带当前静态作用域链描述符与严格模式继承标志）；其余如 `(0, eval)(...)`、`window.eval(...)` 或变量别名 `const e = eval; e(...)` 均走全局作用域的间接 `eval`。
   - 严格直接 `eval` 在独立词法/变量环境执行，不得向调用者泄露 `var`/`function`；非严格直接 `eval` 按规范向最近变量作用域注入绑定。
   - 非字符串实参传入 `eval(x)` 时按规范原样返回 `x`。
2. **动态 `new Function(p1, ..., body)`**：
   - 将参数与函数体源码合并并在全局严格/非严格模式下解析编译为匿名函数字节码，支持多参数拆分字符串与 SyntaxError 早期校验。
3. **全局词法环境与 TDZ（`global_env.rs`）**：
   - 区分全局 `var`/函数声明（挂载到 `globalThis` 且不可配置）与全局 `let`/`const`/`class`（存放于 `Realm::lexical_env`，遵循 TDZ，重定义冲突报错如 `SyntaxError`）。
   - `Script` 多段连续 `eval` 共享并增量扩展同一 `Realm` 全局词法环境（与浏览器多 `<script>` 标签语义一致）。
4. **隔离慢路径 `with` 语句**：
   - 将 `with(obj)` 的动态对象压入当前 `CallFrame` 可选动态作用域链表，配合 `Symbol.unscopables` 过滤属性查询；完全不使用 `with` 的函数 `has_dynamic_scope == false`，零任何分支开销。

## 三、相对参考路径

- `./crate/rejs_vm/src/`
- `./skill/rust.md`
- `../git/quickjs/quickjs.c`
- `../git/hermes/lib/VM/Operations.cpp`

## 四、验收标准与执行命令

1. 单元测试验证：direct eval 访问局部变量 vs indirect eval 仅访问全局、非严格/严格 `eval` 隔离、连续两段脚本 `let a = 1;` 与后续 `let a = 2;` 冲突检测及 `ReferenceError` TDZ 拦截、`with` 配合 `Symbol.unscopables` 行为。
2. 运行 `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
