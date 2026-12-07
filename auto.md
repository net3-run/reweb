# 全自动并发开发与审查闭环

> 适用范围：`reweb` 主控代理（正交拆卡、代码审查、修订拆卡与阶段门禁）。隔离工作树并发调度、自动合入、`clippy`/`nextest` 门禁校验与归档均已固化在 `./tool/` 脚本中。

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
    DEV -- "全绿自动入 issue/done/" --> REVIEW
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
| `issue/todo/<phase>/` | 待开发任务单与代码审查拆出的修订卡 | 规划写入或 `--release` 退回 | `./tool/issueDev.js <id...>` |
| `issue/ing/<phase>/` | 已被认领正在并发开发、待解决合入冲突或待修门禁 | `./tool/issueDev.js` 认领时自动移入 | 门禁全绿自动入 `done`；冲突修完跑 `--merge`；放弃跑 `--release` |
| `issue/done/<phase>/` | 已合并到 `main` 且通过自动化门禁，等待主控代理审查 | `./tool/issueDev.js` 全绿自动移入 | 主控代理深度 Code Review |
| `issue/reviewed/<phase>/` | 代码审查通过并清理完 worktree/临时分支的终态归档 | `./tool/issueReview.js <done_id...>` | 计入已完成前置，解锁后续波次 |

---

## 三、正交派发、Code Review 与修订拆卡规则

1. **正交选卡**：对照 [issue/todo/README.md](issue/todo/README.md) 挑选 2–4 张前置依赖均已进入 `issue/reviewed/`、且修改的目标 Crate/文件互不重叠的卡片并发执行 `./tool/issueDev.js <id1> <id2> ...`。
2. **Code Review 红线**（对照 [skill/rust.md](skill/rust.md) 与 [clippy.toml](clippy.toml)）：
   - 严禁 `#[allow(...)]` 绕过警告、热路径 `dyn`、单线程包引入 `Arc`/`Mutex`/`RwLock`/`Atomic*`、任何 `std::collections::{HashMap,HashSet}`。
   - 严禁英文复数标识符（集合变量用 `_li` 后缀，枚举集合变体用 `XxxList`）；单源码文件 <= 800 行；公共接口极简无冗余 `pub use`；`unsafe` 块具备准确英文 `// SAFETY:` 不变式。
   - 检查时间/空间复杂度、是否存在冗余堆分配或二次遍历、单测是否置于 `tests/` 且真实覆盖边界而非废话断言。
3. **审查流转**：
   - 全部通过：执行 `./tool/issueReview.js <done_id...>` 归档至 `issue/reviewed/` 并销毁临时分支/worktree。
   - 发现问题需修订：主控代理在同工期目录下写入聚焦修订卡（命名 `<原编号>r<轮次>_<主题>.md`，例如 `002r1_value_nan_fix.md`），归档原卡后继续调用 `./tool/issueDev.js` 派发修订卡开发。

---

## 四、工具命令速查

| 命令 | 用途 | 常用参数 |
|---|---|---|
| `./tool/issueDev.js <id...>` | 认领入 `ing/`、并发 `claude -p` 开发、串行合并与跑门禁 | `--dry-run` `--merge` `--release` `--full` `--fast` `--no-gate` `--model <name>` `--effort <level>` `--max-retry <n>` `-v` |
| `./tool/issueGate.js` | 独立运行四段门禁（fmt+jslint / clippy+allow+800行 / features / nextest） | `--full` `--fast` `--base <ref>` |
| `./tool/issueReview.js <done_id...>` | 归档 `done/` -> `reviewed/`、清理 worktree/分支、同步 codegraph | `<done_id...>` |
| `./tool/issueWt.js <cmd>` | 底层工作树管理（`list` / `create` / `merge` / `clean` / `purge`） | `<slug...>` |
