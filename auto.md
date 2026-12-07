# 全自动并发开发与审查闭环

> 适用范围：`reweb` 主控代理（正交拆卡、代码审查、修订拆卡与阶段门禁）。隔离工作树并发调度、写时复制构建隔离、自动合入、`clippy`/`nextest` 门禁校验与归档均已固化在 `./tool/` 脚本中。

---

## 一、核心状态机流程

```mermaid
flowchart TD
    CHECK{"todo / ing / done 是否全部清空?"} -- "是" --> HALT["停机: 全量收口"]
    CHECK -- "否, 优先处理 done" --> HAS_DONE{"issue/done 存在待审卡片?"}
    HAS_DONE -- "是" --> REVIEW["4. 主控代理 Code Review"]
    HAS_DONE -- "否" --> HAS_ING{"issue/ing 存在已认领卡片?"}
    HAS_ING -- "是 (冲突续跑或异常退回)" --> ING_HANDLE["解决冲突后 ./tool/issueDev.js --merge 或 --release 退回 todo"]
    ING_HANDLE -- "通过入 done" --> REVIEW
    ING_HANDLE -- "退回 todo" --> PLAN["2. 主控代理选取正交并发批"]
    HAS_ING -- "否" --> PLAN
    PLAN --> DEV["3. 认领入 issue/ing/ 并并发 claude 开发门禁 (./tool/issueDev.js <id...>)"]
    DEV -- "合并冲突 (保留在 ing)" --> RESOLVE["解决冲突"]
    RESOLVE --> MERGE["./tool/issueDev.js --merge <本批id...>"]
    MERGE --> DEV
    DEV -- "失败超限或需重拆" --> RELEASE["./tool/issueDev.js --release <id...>"]
    RELEASE --> PLAN
    DEV -- "全绿自动入 issue/done/ 并提交" --> REVIEW
    REVIEW -- "通过" --> PASS["./tool/issueReview.js <done_id...> (归档至 reviewed/)"]
    REVIEW -- "需修订" --> REWORK["主控代理在 todo 拆分修订卡 002r1_... 并归档原卡"]
    REWORK --> DEV
    PASS --> STAGE_END{"当前工期全部清空?"}
    STAGE_END -- "否" --> CHECK
    STAGE_END -- "是" --> FULL_GATE["5. 全量门禁 (./tool/issueGate.js --full)"]
    FULL_GATE -- "发现问题" --> PLAN
    FULL_GATE -- "全绿" --> CHECK
```

---

## 二、任务四态目录契约

| 目录 | 语义 | 迁入方式 | 下一步 |
|---|---|---|---|
| `issue/todo/<phase>/` | 待开发任务单与代码审查拆出的修订卡 | 规划写入或 `--release` 退回并提交 | `./tool/issueDev.js <id...>` |
| `issue/ing/<phase>/` | 已被认领正在并发开发、待解决合入冲突或待修门禁 | `./tool/issueDev.js` 认领并提交 `.git/reweb-batch.json` | 门禁全绿自动入 `done`；冲突修完跑 `--merge`；放弃跑 `--release` |
| `issue/done/<phase>/` | 已合并到 `main` 且通过自动化门禁，等待主控代理审查 | `./tool/issueDev.js` 全绿移入并自动提交 | 主控代理深度 Code Review |
| `issue/reviewed/<phase>/` | 代码审查通过并清理完 worktree/临时分支的终态归档 | `./tool/issueReview.js <done_id...>` | 计入已完成前置，解锁后续波次 |

卡片在四态目录之间流转时，`issueMove` 会同步改写各工期 README 里指向该卡的链接（含其他工期的“下游解锁”链接），归档时追加“已归档”标记，无需手工维护；`./tool/issueRefCheck.js` 可随时复核这些链接。

---

## 三、并发隔离与异常恢复契约

1. **构建缓存隔离**：每个并发 worktree 通过 APFS 写时复制（`cp -cR`，Linux 回退 `--reflink=auto`）拥有完全独立的 `target/` 目录，彻底杜绝多 `cargo` 进程争抢 `.cargo-lock` 与 `build-std` 编译污染；仅 `node_modules`/`.codegraph`/`sh`/`skill` 使用只读软链；参考仓库 `../git`（v8 / brimstone / quickjs 等）不软链，开发提示词以绝对路径下发，卡片里以 `../git/` 开头的路径一律按该绝对目录解析。
2. **互斥锁与批次恢复**：运行期间持有 `.git/reweb-dev.lock` 防止多调度器并发写 `main`，并将 `pre_merge_sha` 持久化到 `.git/reweb-batch.json`。若因 Ctrl-C（自动清理活跃 `claude` 子进程与锁）或合并冲突中断，解决冲突后执行 `./tool/issueDev.js --merge <本批id...>` 即可精确恢复合并前基线完成门禁，或执行 `--release <id...>` 销毁工作树/分支并将卡片退回 `issue/todo/`；若仅 `Cargo.lock` 冲突，脚本自动按 `ours + cargo generate-lockfile` 解决并提交。
3. **只读全量门禁（`--full`）**：Gate 1 扫描全部仓库 `.js`（`oxlint`）与 `cargo +nightly fmt --all -- --check`；Gate 2 全仓扫描 `#![allow(`/`#[allow(` 与 `> 800` 行 `.rs` 文件并只读运行 `cargo +nightly clippy --workspace --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`（绝不运行会改写源码的 `--fix`）；Gate 3 验证 `rejs` 与 `rejs_capi` 的 `--no-default-features`（零 JIT iOS 基线）与 `--all-features`；Gate 4 运行 `./test.sh`。

---

## 四、正交派发、Code Review 与修订拆卡规则

1. **正交选卡**：对照 [issue/todo/README.md](issue/todo/README.md) 挑选 2–4 张前置依赖均已进入 `issue/reviewed/`、且修改的目标 Crate/文件互不重叠的卡片并发执行 `./tool/issueDev.js <id1> <id2> ...`（含 `--dry-run`）。派发前会自动校验卡片的外部参考路径与 Markdown 链接，失效即拒绝认领（`ERR_ISSUE_REF_BAD`）。
2. **Code Review 红线**（对照 [skill/rust.md](skill/rust.md) 与 [clippy.toml](clippy.toml)）：
   - 严禁 `#[allow(...)]` / `#![allow(...)]` 绕过警告、热路径 `dyn`、单线程包引入 `Arc`/`Mutex`/`RwLock`/`Atomic*`、任何 `std::collections::{HashMap,HashSet}`。
   - 严禁英文复数标识符（集合变量用 `_li` 后缀，枚举集合变体用 `XxxList`；ECMA-262 规定的 JS 属性名字符串如 `keys`/`values`/`getOwnPropertyNames` 不在此列）；单源码文件 <= 800 行；公共接口极简无冗余 `pub use`；`unsafe` 块具备准确英文 `// SAFETY:` 不变式。
   - 依赖只允许最新稳定版：`Cargo.toml` 里不得出现 `@版本` 解析出的 `=`/`<` 锁定或降级（`cargo add` 默认写入的 caret 版本即可）。
   - 检查时间/空间复杂度、是否存在冗余堆分配或二次遍历、单测是否置于 `tests/` 且真实覆盖边界而非废话断言。
3. **审查流转**：
   - 全部通过：执行 `./tool/issueReview.js <done_id...>` 归档至 `issue/reviewed/` 并销毁临时分支/worktree。
   - 发现问题需修订：主控代理在同工期目录下写入聚焦修订卡（命名 `<原编号>r<轮次>_<主题>.md`，例如 `002r1_value_nan_fix.md`），归档原卡后继续调用 `./tool/issueDev.js` 派发修订卡开发。

---

## 五、工具命令速查

| 命令 | 用途 | 常用参数 |
|---|---|---|
| `./tool/issueDev.js <id...>` | 认领入 `ing/`、并发 `claude -p` 开发、串行合并与跑门禁 | `--dry-run` `--merge` `--release` `--full` `--fast` `--no-gate` `--model <name>` `--effort <level>` `--max-retry <n>` `-v` |
| `./tool/issueGate.js` | 独立运行四段只读门禁（fmt+jslint / clippy+allow+800行 / features / nextest） | `--full` `--fast` `--base <ref>` |
| `./tool/issueReview.js <done_id...>` | 归档 `done/` -> `reviewed/`、清理 worktree/分支、同步 codegraph | `<done_id...>` `--no-commit` |
| `./tool/issueWt.js <cmd>` | 底层工作树管理（`list` / `create` / `merge` / `clean` / `purge`） | `<slug...>` |
| `./tool/issueRefCheck.js` | 校验卡片与 README 的参考路径和链接：`../git/` 引用及链接失效即报错，尚未创建的本地 `./` 路径记为 pending | `[issue_dir_or_file...]` `-v` `-s` |
| `./miri.sh -p <crate>` | Miri 校验（从仓库外目录调用，绕开 `.cargo/config.toml` 的 `build-std`） | 其余参数透传给 `cargo miri test` |
