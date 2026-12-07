# 013 实现无堆指针扁平 Arena AST 数据结构

目标包: `rejs_parse`
目标文件: `crate/rejs_parse/src/{ast.rs,arena.rs}`
前置依赖: `012`

## 一、背景与动机

传统 `Box<Expr>` / `Vec<Stmt>` 树形 AST 会引发海量小堆分配、指针跳跃和递归析构耗时。参考 Hermes AST 内存池与现代 Rust 编译器架构，`rejs_parse` 设计紧凑扁平 Arena AST：所有节点分别连续存放在 `AstArena` 的定长数组内，父子节点间以 32-bit 索引句柄关联，整棵语法树析构为 O(1) 的缓冲区清零或释放，缓存命中率大幅提高。

## 二、核心设计与规范要求

1. 定义强类型 32-bit 索引句柄：`ExprId(u32)`、`StmtId(u32)`、`PatId(u32)`、`PropId(u32)`、`FuncId(u32)`、`IdxRange { start: u32, len: u32 }`（通过外部平铺索引缓冲 `Vec<ExprId>` / `Vec<StmtId>` 存储不定长参数与语句列表，节点本身保持定长且零内嵌 `Vec`/`Box`）。
2. 控制节点结构体体积（通过编译期 `const { assert!(size_of::<Expr>() <= 32) }` 锁死体积）：
   - `Expr`：覆盖字面量（`Null`/`Bool`/`I32`/`F64`/`Str`/`BigInt`/`RegExp`/`Template`）、`Ident`、`This`、`Super`、`NewTarget`、`ImportMeta`、`ArrayLit`、`ObjectLit`、`Unary`、`Update`、`Binary`、`Logical`、`Assign`、`Cond`、`Call`、`New`、`Member`、`OptionalChain`、`Await`、`Yield`、`ArrowFunc`、`FuncExpr`、`ClassExpr`、`Seq`、`Spread`、`DynamicImport`。
   - `Stmt`：覆盖 `Block`、`Empty`、`Expr`、`VarDecl`（`Var`/`Let`/`Const`）、`If`、`While`、`DoWhile`、`For`、`ForIn`、`ForOf`（含 `for await`）、`Switch`、`Break`/`Continue`、`Return`、`Throw`、`Try`、`With`、`Labeled`、`Debugger`、`FuncDecl`、`ClassDecl`、`ImportDecl`、`ExportDecl`。
   - `Pat`：`Ident`、`AssignDefault`、`ObjectPat`（属性+rest）、`ArrayPat`（元素+空洞+rest）。
3. 实现字符串/符号零拷贝存储：标识符与非转义字符串直接引用源代码切片范围或进入编译期临时 `AtomId` 索引，避免 AST 构造阶段大量分配 `String`。
4. 节点切片构造提供批量 `push_slice` 接口（先写入临时 scratch 栈再一次拷贝至 Arena 索引列表，避免递归解析交叉追加破坏连续性）。

## 三、相对参考路径

- `./crate/rejs_parse/src/`
- `./skill/rust.md`
- `../git/hermes/include/hermes/AST/`
- `../git/boa/core/ast/`

## 四、验收标准与执行命令

1. 编译期断言 `size_of::<Expr>() <= 32` 与 `size_of::<Stmt>() <= 32` 成立。
2. 单元测试构建典型函数、类、解构与模块 AST 树，验证 Arena `IdxRange` 往返遍历与 scratch 嵌套推入无错位。
3. 运行 `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
