# 027 实现手写 SIMD 单遍 JSON.parse 与高速 JSON.stringify

目标包: `rejs_builtin`
目标文件: `crate/rejs_builtin/src/{json_parse.rs,json_stringify.rs}`
前置依赖: `010`, `024`, `025`

## 一、背景与动机

严禁在 `rejs_builtin` 中引入 `serde_json` 解析 JS 对象（`serde_json` 会构造中间 Rust `Value` 再二次拷贝转为 JS 堆对象，且难以精准复现 ECMA-262 的 `__proto__` 特殊属性、`reviver` 上下文与 `JSON.stringify` 的 `toJSON`/代理/循环引用检查）。本单手写单遍状态机配合 `fearless_simd`/`memchr` 直接在 GC 新生代构造 `JsObj`/`JsArray`/`JsStr`，并用局部属性键 Shape 转移缓存消除同类 JSON 对象数组（如 `[{id, name}, ...]`）的重复哈希查找。

## 二、核心设计与规范要求

1. **手写 SIMD 单遍 `JSON.parse`（`json_parse.rs`）**：
   - 字符串扫描用 `memchr2(b'"', b'\\')` / `fearless_simd` 一次定位闭合引号与反斜杠；无转义字符串直接按 Latin1/UTF-16 零中间缓冲写入新生代 `JsStr`（并对高频键名直接驻留为 `AtomId`）。
   - 解析对象数组时自动命中 `Shape` 转移边缓存（第 2 个同类对象直接沿转移树步进填槽，免去全部键哈希计算）。
   - **安全语义**：`JSON.parse('{"__proto__": {"x": 1}}')` 必须定义为普通自有数据属性 `__proto__` 而非修改原型链（防止原型污染漏洞）；数字走 `rejs_core::num` 精确解析；支持可选 `reviver` 慢路径后序遍历（仅当 `reviver` 是函数时才启用）。
   - 对深嵌套括号设定 `MAX_JSON_DEPTH`（如 512）防爆栈。
2. **直接写出型 `JSON.stringify`（`json_stringify.rs`）**：
   - 用单一可复用字节缓冲 `StringBuilder`（Latin1 优先，遇到非 Latin1 升级 UTF-16），`i32`/`f64` 直接调用 `itoa`/`zmij` 格式化写入。
   - 字符串转义扫描用 SIMD 一次检测需转义字节（`< 0x20`、`"`、`\`、孤立代理项需输出 `\uXXXX`）；无特殊字符整段 `memcpy`。
   - 完整支持 `toJSON(key)`、`replacer`（函数或属性白名单数组）、`space` 缩进、循环引用抛 `TypeError`、`BigInt` 抛 `TypeError`、`Proxy` 枚举与跳过 `undefined`/`function`/`symbol` 属性。

## 三、相对参考路径

- `./crate/rejs_builtin/src/`
- `./skill/rust.md`
- `../git/quickjs/quickjs.c`
- `../git/hermes/lib/VM/JSLib/JSON.cpp`

## 四、验收标准与执行命令

1. 单元测试覆盖：10 MB 大 JSON 数组解析与序列化（包含深嵌套边界、`__proto__` 数据属性验证、`toJSON`、孤立代理项转义 `"\uD800"` -> `"\\ud800"`、循环对象报错、`reviver` 修改返回值）。
2. 运行 `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
