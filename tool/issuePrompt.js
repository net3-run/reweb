import { join } from 'node:path'
import read from '@1-/read'
import { REF_GIT_DIR, ROOT } from './lib/repo.js'

const LOG_TAIL_CHAR = 8000,
  RULE_REL_LI = [
    'AGENTS.md',
    'clippy.toml',
    'skill/rust.md',
    'skill/doc.md',
    'skill/js.md',
    'issue/index.md'
  ],
  ruleBlock = (work_root, is_worktree) => {
    const line_li = [
      '先阅读以下架构与研发规范（不可跳过）：',
      ...RULE_REL_LI.map((rel) => '- ' + join(work_root, rel)),
      '- 竞品与参考实现只读源码目录：' +
        REF_GIT_DIR +
        '（含 v8 / brimstone / quickjs / quickjs-ng / hermes / boa / firefox；miniblink132 仅作 Blink/Chromium 原生嵌入原语参考，严禁实现 QuickJS `JS_*` 兼容层）。',
      '- 任务卡“相对参考路径”里的 ./ 路径相对当前工作树根目录，../git/ 一律指向上面的参考源码目录（工作树内没有同名相对路径）；../git/v8/ 条目是 V8 主干（16.1.0 候选）源码对照，动手前必须先读对应文件。',
      '- ./search.sh 只索引本仓库；查 V8 等参考仓库用 codegraph explore -p ' +
        join(REF_GIT_DIR, 'v8') +
        ' "<符号名>"，或 rg "<符号名>" ' +
        join(REF_GIT_DIR, 'v8', 'src') +
        '。',
      '- 需要 Miri 时统一用 ./miri.sh -p <crate>（不要直接 cargo miri，仓库启用了 build-std）；ihash 硬件层是 aese 内联汇编，Miri 用例路径不得经过哈希表。',
      '',
      '硬性约束：',
      '- 定位既有符号优先运行 ./search.sh "<符号或问题>"。',
      '- 添加任何依赖一律使用 cargo add / cargo add -D，严禁手工编辑 Cargo.toml 依赖版本。',
      '- 第三方 crate 一律取最新稳定版：cargo add 不带版本号（默认即最新），严禁 @版本 / = / < 锁定或降级；卡片里的版本号只是核实快照，以实际解析到的版本为准，用 cargo info <crate> 复核特性清单。',
      '- 严禁添加 #[allow(...)] / #![allow(...)]、热路径 dyn、单线程引擎包 Arc/Weak/Mutex/RwLock/parking_lot/Atomic*、以及任何 std::collections::{HashMap,HashSet}（统一使用 ihash）。',
      '- 严禁英文复数命名（crate 名、文件夹、文件名、函数、变量、字段禁用复数，集合用 _li 后缀，枚举集合变体用 XxxList）。',
      '- 严禁引入第三方 JS 解析器/正则库/JSON 库/JS-JIT（必须手写确定性状态机与汇编器）；WebAssembly 仅限 rejs_wasm 使用最小化 wasmtime，Temporal/Intl 仅限 rejs_temporal/rejs_intl。',
      '- 单源码文件 <= 800 行，代码注释用英文，公共导出极简且禁用通配二次导出。',
      '- 集成测试放到对应 crate 的 tests/ 目录，严禁弱化断言或写常量==常量的废话测试。',
      '- 仅修改本任务卡片目标包与目标文件，严禁修改无关文件与移动 issue/ 目录下的文件。'
    ]
    if (is_worktree) {
      line_li.push(
        '- 当前在并发隔离工作树 (' +
          work_root +
          ') 开发（各工作树拥有独立的 target/ 写时复制目录）：如本任务修改工作区根请验证 `cargo +nightly clippy --workspace --tests --all-features` 与 `./test.sh`；如仅修改单个子包，完成局部自检（`cargo +nightly fmt --check` / `cargo +nightly clippy -p <crate> --tests --all-targets -- -D warnings -W clippy::absolute_paths` / `cargo nextest run -p <crate>`）即可，勿运行慢速全仓 bench。'
      )
    } else {
      line_li.push(
        '- 修复后请在工作区根目录运行 fmt / clippy / 对应单元测试验证。'
      )
    }
    line_li.push(
      '- 严禁执行 git commit 或 git push（交由外层调度脚本统一提交与合入）。'
    )
    return line_li.join('\n')
  },
  tailSlice = (text, max_len) =>
    text.length <= max_len
      ? text
      : '...(truncated)...\n' + text.slice(text.length - max_len)

export const issuePromptBuild = async (issue_path, work_root = ROOT) => {
    const issue_body = await read(issue_path)
    return [
      '请作为 rejs 引擎核心研发工程师严格按照规范实现以下任务卡片，做到零警告、零遗漏、可独立验证通过。',
      '',
      '工作区根目录：' + work_root,
      '目标卡片路径：' + issue_path,
      '',
      ruleBlock(work_root, work_root !== ROOT),
      '',
      '--- 任务卡片正文 ---',
      issue_body
    ].join('\n')
  },
  issueFixPromptBuild = async (
    issue_path_or_li,
    gate_name,
    gate_log,
    root_dir = ROOT
  ) => {
    const path_li = Array.isArray(issue_path_or_li)
        ? issue_path_or_li
        : [issue_path_or_li],
      card_li = await Promise.all(
        path_li.map(
          async (item_path) => '- ' + item_path + '\n' + (await read(item_path))
        )
      )
    return [
      '自动化门禁检查失败，请立即定位根因并完成修复，严禁弱化断言或添加 #[allow]。',
      '',
      '失败门禁：' + gate_name,
      '工作区根目录：' + root_dir,
      '',
      ruleBlock(root_dir, false),
      '',
      '--- 门禁报错日志（末尾） ---',
      tailSlice(String(gate_log ?? ''), LOG_TAIL_CHAR),
      '',
      '--- 关联任务卡片 ---',
      card_li.join('\n\n')
    ].join('\n')
  }
