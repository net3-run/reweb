# 017 实现零拷贝可映射 .rjsb 预编译格式与严格字节码校验器

目标包: `rejs_bc`
目标文件: `crate/rejs_bc/src/{snapshot.rs,str_pack.rs}`
前置依赖: `016`

## 一、背景与动机

`.rjsb`（`rejs` Bytecode Bundle）是支撑 `rejsc` 离线预编译与零拷贝 `mmap` 加载的核心二进制容器。为彻底保证运行期 VM 执行 `get_unchecked` 无 UB 且不违背 `[workspace.lints.clippy]` 的 `cast_ptr_alignment = "deny"`，本单明确全部段对齐规范、CRC32 完整性校验及严格静态字节码验证器（彻底剥离超出编译期字节码边界的 QuickJS `JS_WriteObject` 兼容述求）。

## 二、核心设计与规范要求

1. **`.rjsb` 小端序与严格对齐二进制布局（`snapshot.rs`）**：
   - `Header`（64B）：Magic `b"RJSB"`、Format Version、Target Feature Flag、Entry Func Idx、Func Count、String Table Offset、Const Pool Offset、Payload **CRC32（使用 `crc32fast`）**。
   - **显式段对齐**：`Utf16Storage` 强制 2B 对齐填充，`FuncMetaTable`、`IdentHashTable` 与 `LiteralConstPool` 强制 **8B 对齐填充**；读取头部与元数据表统一采用 `from_le_bytes` / 对齐切片解码，严格满足 `cast_ptr_alignment = "deny"`。
   - `StringTable` 继承 `../git/hermes/doc/Strings.md`：RLE `StringKind`、`IdentHashTable` 预计算 64-bit `ihash` 摘要、`SmallStrEntry`/`OverflowStrEntry` 与 `Latin1Storage`/`Utf16Storage`。
2. **字符串包含与重叠压缩打包（`str_pack.rs`）**：
   - 贪心子串包含与前后缀重叠合并，按频次重排高频字符串至单字节索引区。
3. **零拷贝安全加载与全量字节码校验器（`ModuleBundle::from_slice(buf: &'a [u8]) -> Result<BorrowedBundle<'a>>`，禁复数命名 `from_bytes`）**：
   - 单次遍历校验：Magic、版本、CRC32、全表边界与对齐；
   - **字节码指令级校验（VM `get_unchecked` 零安全漏洞前提）**：
     - 校验全部指令（含 `Wide16`）与末尾必为终止控制流指令（`Return`/`Throw`/`Jmp*`），绝不滑出 `bytecode.len()`；
     - 校验所有分支与异常处理器偏移精确落在**有效指令首字节边界**（严禁跳进 `Wide16` 或指令中间！）；
     - 校验所有 `reg < reg_count`、`atom_idx < atom_count`、`const_idx < const_count`、`feedback_slot < feedback_count`。

## 三、相对参考路径

- `./crate/rejs_bc/src/`
- `./skill/rust.md`
- `../git/v8/src/snapshot/code-serializer.h`（`CodeSerializer`/`SerializedCodeData`：缓存数据格式接口）
- `../git/v8/src/snapshot/code-serializer.cc`（Magic/版本哈希/源码哈希/校验和与 `SanityCheck`：对照 `.rjsb` Header 与 CRC32）
- `../git/v8/src/sandbox/bytecode-verifier.cc`（反序列化字节码的指令级校验：操作数范围与终止性检查）
- `../git/v8/src/sandbox/bytecode-verifier.h`（`BytecodeVerifier::Verify` 接口与不变量）
- `../git/v8/src/interpreter/bytecode-array-writer.cc`（发射完成后调用 `BytecodeVerifier::Verify` 的接法）
- `../git/v8/src/snapshot/snapshot-data.h`（快照段头：magic/长度/校验和字段布局）
- `../git/v8/src/objects/bytecode-array.h`（需序列化的 `BytecodeArray` 字段清单：常量池/处理器表/帧大小）
- `../git/hermes/doc/Design.md`
- `../git/hermes/doc/Strings.md`

## 四、验收标准与执行命令

1. 运行 `cargo add -p rejs_bc crc32fast` 并更新依赖。
2. 单元测试覆盖：序列化 -> 零拷贝加载往返一致、含非对齐长度字符串/常量时 `Utf16Storage` 与 `FuncMetaTable` 仍严格满足 2B/8B 对齐、损坏/跳入指令中间/越界 `reg`/`atom_idx`/无结尾终止指令样本 100% 校验拒绝无 panic/UB。
3. 运行 `./sh/clippy.sh` 与 `./test.sh` 全绿通过。
