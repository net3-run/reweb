# 工期 01：工作区脚手架、核心原语与编译期 Unicode 表

搭建 19 包 V8 对标工作区骨架与精确静态 Clippy 门禁，完成基于 `Value(u64)` 负静默 NaN 空间的 64-bit NaN-boxing、大小索引隔离的 `AtomId+phf` 驻留器、完整 ECMA-262 数字转换/SIMD 工具（含 `xsum`/`half`/`ryu-js`）以及涵盖 `/v` 与规范化的两级 Trie `rejs_unicode` 表。

- 波次：第 1 波（核心关键路径起点）
- 涉及包：`工作区根`、`rejs_core`、`rejs_unicode`、`rejs_macro`（`065` 并行）
- 前置工期：无
- 下游解锁：[02_gc_object](../02_gc_object/README.md)、[03_front_compiler](../03_front_compiler/README.md)、[029_regex_engine](../06_builtin_ext/029_regex_engine.md)、[065_macro_gc_object_builtin](../../reviewed/13_macro_snapshot/065_macro_gc_object_builtin.md)（**已归档**）

## 任务清单

- [../../reviewed/01_workspace_core/001_workspace_scaffold.md](../../reviewed/01_workspace_core/001_workspace_scaffold.md) 初始化 16 包工作区、lint 门禁与单线程约束（**已归档**）
- [../../reviewed/01_workspace_core/001r1_workspace_v8_cleanup.md](../../reviewed/01_workspace_core/001r1_workspace_v8_cleanup.md) 修订工作区为 19 包 V8 架构并清除 `qjs-compat`（包：`工作区根`、`rejs`、`rejs_capi` 等；前置 `001` 已归档）（**已归档**）
- [../../reviewed/01_workspace_core/002_core_value_nanbox.md](../../reviewed/01_workspace_core/002_core_value_nanbox.md) 实现负 qNaN 空间 `Value(u64)` NaN-boxing 与核心错误类型（包：`rejs_core`；前置 `001r1`）（**已归档**）
- [../../reviewed/01_workspace_core/003_core_atom_interner.md](../../reviewed/01_workspace_core/003_core_atom_interner.md) 实现高低数组索引隔离的 `AtomId` 驻留表与 `phf` 预定义表（包：`rejs_core`；前置 `002`）（**已归档**）
- [004_core_num_simd_util.md](004_core_num_simd_util.md) 实现 ECMA 数字解析格式化（`zmij`/`itoa`，`ryu-js` 仅作 dev 差分预言机，进制转换移植 V8 `DoubleToRadixStringView`）及 SIMD 字符串原语（包：`rejs_core`；前置 `002`）
- [../../reviewed/01_workspace_core/005_unicode_trie_table.md](../../reviewed/01_workspace_core/005_unicode_trie_table.md) 生成零运行时依赖两级 Trie `rejs_unicode` 表（含 `/v` 字符串属性与规范化表）（包：`rejs_unicode`；前置 `001r1`）（**已归档**）
- [../../reviewed/01_workspace_core/005r1_unicode_gen_binding.md](../../reviewed/01_workspace_core/005r1_unicode_gen_binding.md) 绑定 `rejs_unicode` 属性位与生成器并固化数据来源校验和（审查拆卡；包：`rejs_unicode`；前置 `005`）（**已归档**）

## 出口验收

1. `cargo metadata --no-deps --format-version 1` 精确包含 19 个成员，零 `qjs-compat` 残留，目录名、crate 名与标识符零英文复数。
2. `./sh/clippy.sh` 与 `./test.sh` 全绿通过；`Value`、原子表、数字转换（含二进制 `MIN_VALUE` 1077 字节）与 Unicode 查询具备完备单元测试。

## 导航

- [返回工期总览](../README.md) | [任务总览首页](../../index.md) | [下一工期：02](../02_gc_object/README.md)
