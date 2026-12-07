# 027 实现直构流式 SIMD JSON 与 ES2025 JSON.rawJSON / context.source

目标包: `rejs_builtin`
目标文件: `crate/rejs_builtin/src/{json_parse.rs,json_stringify.rs}`
前置依赖: `010`, `024`, `025`

## 一、背景与动机

无论 `serde_json` 还是 `../git/brimstone` 的中间 `JSONValue` AST 都会造成“解析 -> 中间树分配 -> 二次拷贝构建 JS 对象”的双重损耗。本单采用手写 SIMD 状态机**单遍扫描并直接依托 `Shape` 转移树在新生代原地构造成 `JsObj`/`JsArray`/`JsStr`**（严禁构建中间 JSON AST！），同时完整覆盖三浏览器已实现的 **ES2025 JSON Source Text Access（`JSON.rawJSON`、`JSON.isRawJSON` 与 `reviver` `context.source`）**。

## 二、核心设计与规范要求

1. **直构流式 SIMD `JSON.parse`（`json_parse.rs`）**：
   - 字符串扫尾使用 `fearless_simd`/`memchr2(b'"', b'\\')`；无转义纯 ASCII 串零中间缓冲直入 `JsStr` 并顺带驻留为对象属性 `AtomId`；同构对象数组命中 `Shape` 转移缓存，免除键哈希重算。
   - **安全规则**：`{"__proto__": ...}` 必须按普通自有数据属性定义，绝不触发原型链修改；最大嵌套深度限制防爆栈；解析中若存在 `reviver`，遵循 `HandleScope` 根保护重入调用。
   - **ES2025 `reviver(key, value, context)`**：向 `reviver` 传入第 3 参数 `context`——当且仅当该节点为原始值（数字/字符串/布尔/`null`）且未被祖先篡改替换时 `context` 带有不可篡改 `{ source: <原始 JSON 切片> }`，对象/数组或人工造值时 `context = {}` 空白对象！
2. **高速写出型 `JSON.stringify` 与 ES2025 `rawJSON`（`json_stringify.rs`）**：
   - 单一可复用缓冲 `StringBuilder` + `itoa`/`zmij` + SIMD 扫描可直拷 ASCII 切片。
   - **ES2025 `JSON.rawJSON(text)` & `JSON.isRawJSON(val)`**：校验 `text` 为合法单个 JSON 原始值（拒绝对象/数组/前导尾随空白/空串 -> 抛 `SyntaxError`），生成带内部 `%RawJSON%` 标记与 `null`-proto 的冻结 `{ rawJSON: text }` 对象；`JSON.stringify` 遇到 `rawJSON` 时跳过引号与转义**原样直出 `rawJSON` 切片**。
   - 完整支持 `toJSON`、`replacer`（函数/属性白名单）、`space` 缩进、循环引用抛 `TypeError`、`BigInt` 抛 `TypeError`、`Proxy` 与跳过 `undefined`/`function`/`symbol`。

## 三、相对参考路径

- `./crate/rejs_builtin/src/`
- `./skill/rust.md`
- `../git/v8/src/json/json-parser.h`（流式 JSON 解析器类结构）
- `../git/v8/src/json/json-parser.cc`（单遍扫描直接构造 JS 对象/数组/字符串，含 `reviver` 的 `context.source`）
- `../git/v8/src/json/json-common-inl.h`（JSON 扫描共享谓词：空白/数字/字符串跳过）
- `../git/v8/src/json/json-stringifier.cc`（`JsonStringifier`：分隔符/缩进/循环检测与 `rawJSON` 原样直出）
- `../git/v8/src/json/json-stringifier.h`（序列化器状态栈）
- `../git/v8/src/builtins/builtins-json.cc`（`JsonParse`/`JsonRawJson`/`JsonIsRawJson`/`JsonStringify` 内建）
- `../git/v8/src/objects/js-raw-json.h`（`JSRawJson` 内部槽）
- `../git/brimstone/src/js/runtime/intrinsics/json_object.rs`
- `../git/hermes/lib/VM/JSLib/JSON.cpp`

## 四、验收标准与执行命令

1. 单元测试覆盖：10 MB 大 JSON 数组单遍直构与序列化（零中间 AST 分配）、`__proto__` 数据属性、`JSON.rawJSON("12345678901234567890")` 保留大整型精度与非法输入抛 `SyntaxError`、`JSON.isRawJSON`、`reviver` 第 3 参数 `context.source`（原始值 vs 对象区分）、孤立代理项与循环引用报错。
2. 运行 `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
