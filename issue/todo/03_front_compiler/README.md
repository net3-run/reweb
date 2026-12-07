# 工期 03：手写词法语法前端、寄存器字节码与预编译快照

零第三方解析/编译依赖，手写 256 查表 SIMD DFA 词法器、扁平 Arena AST 与递归下降 + Pratt ES2023+ 解析器，设计紧凑寄存器字节码 ISA、静态作用域解析、线性扫描寄存器分配与 `.rjsb` 零拷贝预编译格式。

- 波次：第 2 波（与 [02_gc_object](../02_gc_object/README.md)、[029_regex_engine](../06_builtin_ext/029_regex_engine.md) 并行）
- 涉及包：`rejs_parse`、`rejs_bc`
- 前置工期：[01_workspace_core](../01_workspace_core/README.md)
- 下游解锁：[04_vm_ic](../04_vm_ic/README.md)

## 任务清单

- [012_parse_lexer_dfa.md](012_parse_lexer_dfa.md) 实现手写 256 查表 SIMD DFA 词法器（包：`rejs_parse`；前置 `004`, `005`）
- [013_parse_arena_ast.md](013_parse_arena_ast.md) 实现无堆指针扁平 Arena AST 数据结构（包：`rejs_parse`；前置 `012`）
- [014_parse_expr_stmt.md](014_parse_expr_stmt.md) 实现递归下降 + Pratt 解析器、ASI 与 Cover Grammar（包：`rejs_parse`；前置 `013`）
- [015_bc_isa_scope_ir.md](015_bc_isa_scope_ir.md) 设计寄存器字节码 ISA 与静态作用域绑定分析器（包：`rejs_bc`；前置 `003`, `014`）
- [016_bc_compiler_regalloc.md](016_bc_compiler_regalloc.md) 实现字节码编译、线性扫描寄存器分配、指令融合与反汇编（包：`rejs_bc`；前置 `015`）
- [017_bc_snapshot_rjsb.md](017_bc_snapshot_rjsb.md) 实现零拷贝可映射 `.rjsb` 预编译格式与字符串前缀去重打包（包：`rejs_bc`；前置 `016`）

## 出口验收

1. 解析常见大型脚本（如 `TypeScript` / `Acorn` / `Octane` 源码）零 AST 节点堆分散分配且单文件均 <= 800 行。
2. `./sh/clippy.sh` 与 `./test.sh` 全绿通过。

## 导航

- [上一工期：02](../02_gc_object/README.md) | [返回工期总览](../README.md) | [下一工期：04](../04_vm_ic/README.md)
