# 013 实现 SoA 扁平 Arena AST 数据结构

目标包: `rejs_parse`
目标文件: `crate/rejs_parse/src/{ast.rs,arena.rs}`
前置依赖: `012`

## 一、背景与动机

传统 `Box<Expr>` 树形 AST 存在大量堆分配与指针跳跃。`rejs_parse` 采用连续 SoA 扁平 Arena AST：节点紧致定长、大载荷旁表存放、源码范围 `Span` 拆分到平行数组 `expr_span_li` / `stmt_span_li`，既把主节点体积稳稳压在 16–24B 以内以倍增缓存密度，又一次全量容纳 ES2026 全部语法节点。

## 二、核心设计与规范要求

1. 定义强类型 32-bit 索引句柄：`ExprId(u32)`、`StmtId(u32)`、`PatId(u32)`、`PropId(u32)`、`ClassMemberId(u32)`、`AttrId(u32)`、`FuncId(u32)`、`IdxRange { start: u32, len: u32 }`。
2. **SoA `Span` 分离与节点旁表化**：
   - `expr_span_li: Vec<Span>` 与 `stmt_span_li: Vec<Span>` 与节点数组平行按同索引存储（释放 8 字节出热遍历结构），通过编译期锁定 `const { assert!(size_of::<Expr>() <= 24 && size_of::<Stmt>() <= 24) }`。
   - `f64`/函数体/类体/正则细节与 `ImportAttribute` 切片存入旁表，通过 32-bit ID 引用。
3. 节点完备覆盖 ES2026 语法：
   - `Expr`：字面量、`Ident`、`PrivateIdent`（`#x`）、`PrivateIn`（`#x in obj`）、`This`、`Super`、`NewTarget`、`ImportMeta`、`ArrayLit`、`ObjectLit`、`Unary`、`Update`、`Binary`、`Logical`、`Assign`、`Cond`、`Call`、`New`、`Member`、`OptionalChain`、`Await`、`Yield`、`ArrowFunc`、`FuncExpr`、`ClassExpr`、`Seq`、`Spread`、`DynamicImport { spec: ExprId, opt: Option<ExprId> }`（支持 ES2025 `import(x, { with })`）。
   - `Stmt`：`Block`、`Empty`、`Expr`、`VarDecl`（`Var`/`Let`/`Const`/**`Using`/`AwaitUsing`**）、`If`、`While`、`DoWhile`、`For`、`ForIn`、`ForOf`（含 `for await`）、`Switch`、`Break`/`Continue`、`Return`、`Throw`、`Try`、`With`、`Labeled`、`Debugger`、`FuncDecl`、`ClassDecl`、`ImportDecl`（含 `attr_range: IdxRange`）、`ExportDecl`（含重导出 `attr_range`）。
   - `ClassMember`（旁表）：字段/方法/getter/setter/`StaticBlock(IdxRange)`、`is_static`/`is_private`。
   - `Pat`：`Ident`、`AssignDefault`、`ObjectPat`、`ArrayPat`。
4. 提供零拷贝字符串切片索引与递归安全 `ScratchStack`（防止嵌套字面量推送交错）。

## 三、相对参考路径

- `./crate/rejs_parse/src/`
- `./skill/rust.md`
- `../git/v8/src/ast/ast.h`（`AstNode`/`Expression`/`Statement` 继承体系与位置字段）
- `../git/v8/src/ast/ast.cc`（`AstNodeFactory`：Arena 分配节点构造与属性位域）
- `../git/v8/src/ast/ast-value-factory.h`（`AstValueFactory`：字面量旁表与内部化）
- `../git/v8/src/ast/ast-source-ranges.h`（与主节点分离的源码范围旁表：对照 `expr_span_li`）
- `../git/v8/src/ast/variables.h`（`Variable`/`VariableProxy`：绑定模式与赋值标记）
- `../git/v8/src/ast/modules.h`（`ImportDeclaration`/`ExportDeclaration` 与说明符结构）
- `../git/v8/src/ast/modules.cc`（模块声明 AST 构造）
- `../git/v8/src/zone/zone.h`（`Zone` 线性 Arena 分配器）
- `../git/brimstone/src/js/parser/ast.rs`
- `../git/hermes/include/hermes/AST/`

## 四、验收标准与执行命令

1. 编译期断言 `size_of::<Expr>() <= 24` 与 `size_of::<Stmt>() <= 24` 成立。
2. 单元测试构建 `using`/`await using`、`#priv in obj`、`static {}`、`import/export ... with { type: "json" }`、复杂解构 AST，验证 `expr_span_li` 与 `IdxRange` 往返遍历正确。
3. 运行 `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
