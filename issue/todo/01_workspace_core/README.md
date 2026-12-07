# 工期 01：工作区脚手架、核心原语与编译期 Unicode 表

搭建 16 包工作区骨架与静态 Clippy 门禁，完成 64-bit NaN-box `Value(f64+i32)`、`AtomId+phf` 驻留器、ECMA-262 数字转换/SIMD 工具以及零运行时依赖的 `rejs_unicode` 两级 Trie 表。

- 波次：第 1 波（核心关键路径起点）
- 涉及包：`工作区根`、`rejs_core`、`rejs_unicode`
- 前置工期：无
- 下游解锁：[02_gc_object](../02_gc_object/README.md)、[03_front_compiler](../03_front_compiler/README.md)、[029_regex_engine](../06_builtin_ext/029_regex_engine.md)

## 任务清单

- [001_workspace_scaffold.md](001_workspace_scaffold.md) 初始化 16 包工作区、lint 门禁与单线程约束（包：`工作区根`；前置 无）
- [002_core_value_nanbox.md](002_core_value_nanbox.md) 实现 64-bit NaN-boxing 值表示（含原生 `i32` 标签）与核心错误类型（包：`rejs_core`；前置 `001`）
- [003_core_atom_interner.md](003_core_atom_interner.md) 实现 `AtomId` 驻留表、位 31 整数索引编码与编译期 `phf` 预定义表（包：`rejs_core`；前置 `002`）
- [004_core_num_simd_util.md](004_core_num_simd_util.md) 实现基于 `zmij`/`itoa` 与手写 DFA 的 ECMA 数字解析格式化及 SIMD 字符串原语（包：`rejs_core`；前置 `002`）
- [005_unicode_trie_table.md](005_unicode_trie_table.md) 生成零运行时依赖两级 Trie `rejs_unicode` 表（包：`rejs_unicode`；前置 `001`）

## 出口验收

1. `cargo metadata --no-deps --format-version 1` 精确包含 16 个成员，目录名、crate 名与文件名零英文复数。
2. `./sh/clippy.sh` 与 `./test.sh` 全绿通过；`Value`、原子表、数字转换与 Unicode 查询具备完备单元测试。

## 导航

- [返回工期总览](../README.md) | [任务总览首页](../../index.md) | [下一工期：02](../02_gc_object/README.md)
