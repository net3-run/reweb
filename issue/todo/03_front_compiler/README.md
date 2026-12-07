# 工期 03：手写 ES2026 词法语法前端、寄存器字节码与预编译快照

零第三方解析/编译依赖，手写 256 查表 SIMD DFA 词法器、SoA 扁平 Arena AST 与递归下降 + Pratt ES2026 解析器，设计 `Wide16` 前缀寄存器字节码 ISA、寄存器 `JsEnv`、不相交异常区间表、`FeedbackSlot` 布局规划、线性扫描寄存器分配与严格校验零拷贝 `.rjsb` 格式。

- 波次：第 2 波（与 [02_gc_object](../02_gc_object/README.md)、[029_regex_engine](../06_builtin_ext/029_regex_engine.md) 并行）
- 涉及包：`rejs_parse`、`rejs_bc`
- 前置工期：[01_workspace_core](../01_workspace_core/README.md)、[065_macro_gc_object_builtin](../../reviewed/13_macro_snapshot/065_macro_gc_object_builtin.md)（**已归档**）
- 下游解锁：[04_vm_ic](../04_vm_ic/README.md)、[066_parse_preparse_lazy](../13_macro_snapshot/066_parse_preparse_lazy.md)

## 任务清单

- [012_parse_lexer_dfa.md](012_parse_lexer_dfa.md) 实现手写 256 查表 SIMD DFA 词法器（ES2026、Hashbang、CR/模板、`#private` 与正则重扫）（包：`rejs_parse`；前置 `003`, `004`, `005`, `065`）
- [013_parse_arena_ast.md](013_parse_arena_ast.md) 实现 SoA 扁平 Arena AST（含 `using`/`await using`、`#private` 与 Import Attributes）（包：`rejs_parse`；前置 `012`）
- [014_parse_expr_stmt.md](014_parse_expr_stmt.md) 实现递归下降 + Pratt 解析器、ASI、Cover Grammar 与 ES2026 规则（包：`rejs_parse`；前置 `013`）
- [015_bc_isa_scope_ir.md](015_bc_isa_scope_ir.md) 设计 `Wide16` 寄存器字节码 ISA、寄存器 `JsEnv`、`FeedbackSlot` 与静态作用域分析（包：`rejs_bc`；前置 `003`, `014`）
- [016_bc_compiler_regalloc.md](016_bc_compiler_regalloc.md) 实现字节码编译、`EndFinally` 完成态降维、线性扫描分配与指令融合（包：`rejs_bc`；前置 `015`）
- [017_bc_snapshot_rjsb.md](017_bc_snapshot_rjsb.md) 实现零拷贝可映射 `.rjsb` 预编译格式、对齐解码与严格字节码校验器（包：`rejs_bc`；前置 `016`）

## 出口验收

1. 解析大型 JS bundle 与构建全特性字节码零 AST 节点堆分散分配且单文件均 <= 800 行，损坏 `.rjsb` 在校验器内 100% 拦截无 UB。
2. `./sh/clippy.sh` 与 `./test.sh` 全绿通过。

## 导航

- [上一工期：02](../02_gc_object/README.md) | [返回工期总览](../README.md) | [下一工期：04](../04_vm_ic/README.md)
