# 017 实现零拷贝可映射 .rjsb 预编译格式与字符串前缀去重打包

目标包: `rejs_bc`
目标文件: `crate/rejs_bc/src/{snapshot.rs,str_pack.rs}`
前置依赖: `016`

## 一、背景与动机

Hermes 能够实现极快冷启动与极低内存占用，关键在于 HBC（Hermes Bytecode）将只读字节码与字符串常量直接序列化为按对齐布局的扁平二进制镜像，VM 运行时可直接 `mmap` 只读引用而无需反序列化拷贝。本单为 `rejs_bc` 设计 `.rjsb`（`rejs` Bytecode Bundle）零拷贝二进制格式，同时支撑 `rejsc` 离线预编译与 QuickJS `JS_WriteObject` / `JS_ReadObject` 兼容需求。

## 二、核心设计与规范要求

1. **`.rjsb` 文件二进制布局（小端序，`wire` 格式对齐）**：
   - `Header`（64 字节固定头）：Magic `b"RJSB"`、Format Version、Target Feature Flags、Entry Function Index、Function Count、String Table Offset、Const Buffer Offset、Source File Name Span、Payload CRC32 校验和。
   - `FuncMetaTable`：定长函数头数组（字节码起止偏移、寄存器数、参数数、环境槽数、PIC 槽数、异常表偏移、Flags）。
   - `StringTable`（参照 Hermes `../git/hermes/doc/Strings.md`）：
     - `StringKind` RLE 游程编码（区分 `Literal`、`Ident`、`Predefined`）。
     - `IdentHashTable`：非预定义标识符预先写入 64-bit `ihash` 摘要，VM 加载模块时直接用预计算哈希插入 `AtomTable` 而无需逐字节扫描或立即缺页读入整段字符数据。
     - `SmallStrEntry(u32)`（1 bit `is_utf16` + 23 bit `offset` + 8 bit `len`）与 `OverflowStrEntry(u32, u32)`。
     - 连续 `Latin1Storage` 与 `Utf16Storage`。
   - `LiteralConstPool`：紧凑存放编译期折叠的浮点数组/对象字面量模板、RegExp 预编译模式与 BigInt 字面量。
2. **字符串包含与重叠去重打包（`str_pack.rs`）**：
   - 参考 Hermes Tarhio-Ukkonen 贪心重叠算法与后缀排序：识别子串包含（如 `"foobar"` 包含 `"bar"`）与前缀-后缀重叠（`"splitpea"` + `"peasoup"` -> `"splitpeasoup"`），在 `O(N log N)` 时间内大幅压缩静态包体积，并按引用频次排序使前 256 个高频字符串落入单字节索引区。
3. **零拷贝安全验证解码（`snapshot.rs`）**：
   - `ModuleBundle::from_bytes(buf: &'a [u8]) -> Result<BorrowedBundle<'a>>`（支持外部 `'static` / `mmap` 切片或 `OwnedBundle(Vec<u8>)`）：一次遍历校验 Magic、版本号、CRC32（可选快路径）、全部表偏移不越界、指令解码边界与跳转目标合法性，拒绝恶意篡改字节码引发 VM 未定义行为。

## 三、相对参考路径

- `./crate/rejs_bc/src/`
- `./skill/rust.md`
- `../git/hermes/doc/Design.md`
- `../git/hermes/doc/Strings.md`
- `../git/quickjs/quickjs.c`

## 四、验收标准与执行命令

1. 单元测试覆盖：序列化 -> 零拷贝加载往返一致、字符串包含/重叠压缩率验证、损坏/越界/截断字节码 fuzz 样本全部安全返回错误且零 panic。
2. 运行 `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
