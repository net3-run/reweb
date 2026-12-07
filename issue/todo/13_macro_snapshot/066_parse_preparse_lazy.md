# 066 实现 V8 风格 Pre-Parser 懒跳过与首次调用按需编译

目标包: `rejs_parse`, `rejs_bc`, `rejs_vm`
目标文件: `crate/rejs_parse/src/preparse.rs`, `crate/rejs_bc/src/lazy.rs`, `crate/rejs_vm/src/lazy_compile.rs`
前置依赖: `014`, `016`, `018`

## 一、背景与动机

真实前端大型脚本与 [zoo.js.org](https://zoo.js.org/) **`CodeLoad`**（arm64 V8 **43,233** vs Hermes-v1 **6,671**）负载中，60%–80% 的顶层及嵌套函数定义在冷启动阶段根本不会被执行。`../git/brimstone` 全量急切 AST 解析与编译整个文件是冷启动慢于 V8 的主因。本单实现 V8 Pre-Parser：首遍仅快速校验括号配对与语法结构、记录被内层函数引用的自由变量摘要，跳过 AST 构建与寄存器字节码编译，待函数首次真实被调用时再按源区间惰性编译！

## 二、核心设计与规范要求

1. **轻量单遍 Pre-Parser（`rejs_parse/src/preparse.rs`）**：
   - 对非 IIFE（`(function(){...})()` 保持急切解析！）且嵌套深度 >= 1 的普通函数体/方法/箭头函数块启用快速跳过：仅追踪括号/引号/模板/正则上下文与语法合法性，**零 Arena 节点分配、零指令生成**。
   - 记录轻量 **`PreParseScopeData`**（`src_span`、`param_atom_li`、`declared_local_li`、`escaped_var_li`、是否含 `eval`/`with`/`arguments`）。
   - 正则/除法消歧与 `"use strict"` 序言仍保证 100% 与全解析器一致。
2. **惰性字节码存根与首次调用编译（`rejs_bc/src/lazy.rs`, `rejs_vm/src/lazy_compile.rs`）**：
   - 生成轻量 `LazyFunctionData { source_ref, scope_data }` 绑定到未编译闭包函数头。
   - 仅当函数首次被 `Call` / `Construct` 执行（或 `Function.prototype.toString()` 无需触发编译，仅读 `source_ref`！）时，触发局部按需解析 + 字节码编译并原子级（单线程写指针）替换为完整 `FunctionCode`。

## 三、相对参考路径

- `./crate/rejs_parse/src/`
- `./crate/rejs_bc/src/`
- `./crate/rejs_vm/src/`
- `./skill/rust.md`
- `../git/v8/src/parsing/preparser.cc`（`PreParser`：仅做语法校验的轻量扫描与内层函数变量记录）
- `../git/v8/src/parsing/preparser.h`（`PreParser` 接口与函数特征记录）
- `../git/v8/src/parsing/preparse-data.cc`（预解析数据：内层函数使用的变量字节流编码）
- `../git/v8/src/parsing/preparse-data.h`（预解析数据访问接口）
- `../git/v8/src/parsing/preparse-data-impl.h`（预解析数据的字节读写实现）
- `../git/v8/src/parsing/preparser-logger.h`（函数特征记录接口）
- `../git/v8/src/parsing/parsing.cc`（带预解析数据的全量解析与跳过）
- `../git/v8/src/parsing/parser.cc`（惰性顶层函数的 `SkipFunction` 与 `produced_preparse_data`）
- `../git/v8/src/ast/scopes.cc`（预解析阶段的变量解析与预解析数据保存）
- `../git/v8/src/objects/shared-function-info.h`（未编译数据：惰性函数的源码区间与预解析数据槽）
- `../git/v8/src/codegen/compiler.cc`（惰性编译触发：首次调用时解析+编译并回填）
- `../git/v8/src/codegen/compilation-cache.cc`（编译缓存的键与查找）

## 四、验收标准与执行命令

1. 单元测试与微基准验证：包含 5,000 个未调用冷函数的大脚本在开启 Pre-Parser 后解析编译时间下降 `>= 70%`，且首次调用各冷函数（含嵌套闭包自由变量、Early Error 延迟抛错正确性、`eval` 逃逸）与急切模式语义 100% 一致。
2. `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
