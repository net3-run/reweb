#!/usr/bin/env -S bun
import { existsSync } from 'node:fs'
import { rm } from 'node:fs/promises'
import { join, relative } from 'node:path'
import read from '@1-/read'
import write from '@3-/write'
import {
  GATE_CLIPPY,
  GATE_FEATURE,
  GATE_FMT,
  GATE_TEST,
  OPT_BASE_REF,
  OPT_FAST,
  OPT_FULL,
  issueGateRun
} from './issueGate.js'
import { issueFixPromptBuild, issuePromptBuild } from './issuePrompt.js'
import { issueRefCheck } from './issueRefCheck.js'
import {
  DONE_DIR,
  ERR_BAD_ARG,
  ERR_CLAUDE_FAIL,
  ERR_GATE_FAIL,
  ERR_ISSUE_AMBIGUOUS,
  ERR_ISSUE_CLAIMED,
  ERR_ISSUE_MISSING,
  ERR_ISSUE_REF_BAD,
  ERR_MERGE_CONFLICT,
  ING_DIR,
  TODO_DIR,
  bilingualCommitMsg,
  issueCommitMsg,
  issueFind,
  issueFindIn,
  issueIdFromSlug,
  issueMetaParse,
  issueMove,
  issueReportAppend
} from './issueState.js'
import {
  branchName,
  repoAutoSave,
  wtCreate,
  wtDir,
  wtMerge,
  wtPurge
} from './issueWt.js'
import cmdRun from './lib/cmdRun.js'
import { codegraphSync } from './lib/codegraphSync.js'
import {
  LOG_DIR,
  REF_GIT_DIR,
  ROOT,
  WT_BASE,
  repoGitExists
} from './lib/repo.js'
import nowStamp from './lib/stamp.js'

const DEFAULT_EFFORT = 'high',
  DEFAULT_RETRY = 2,
  GATE_NAME_MAP = new Map([
    [GATE_FMT, 'Gate 1 (fmt + oxlint)'],
    [GATE_CLIPPY, 'Gate 2 (clippy + no-allow + <=800 lines)'],
    [GATE_FEATURE, 'Gate 3 (feature matrix)'],
    [GATE_TEST, 'Gate 4 (nextest)']
  ]),
  ACTIVE_PROC_SET = new Set(),
  USAGE =
    'usage: ./tool/issueDev.js [--dry-run] [--merge] [--release] [--full] [--fast] [--no-gate] [--verbose|-v] [--model <name>] [--effort <level>] [--max-retry <n>] [--max-budget <usd>] <issue_id...>',
  valTake = (raw_li, idx, flag) => {
    const cur = raw_li[idx],
      eq_at = cur.indexOf('=')
    if (eq_at !== -1) return [cur.slice(eq_at + 1), idx]
    if (idx + 1 >= raw_li.length) throw [ERR_BAD_ARG, 'missing value: ' + flag]
    return [raw_li[idx + 1], idx + 1]
  },
  claudeArgBuild = (cfg) => {
    const arg_li = [
      '-p',
      '--permission-mode',
      'bypassPermissions',
      '--output-format',
      'text',
      '--effort',
      cfg.effort || DEFAULT_EFFORT,
      '--add-dir',
      REF_GIT_DIR
    ]
    if (cfg.model) arg_li.push('--model', cfg.model)
    if (cfg.max_budget) arg_li.push('--max-budget-usd', String(cfg.max_budget))
    return arg_li
  },
  claudeExec = async (prompt_text, cfg, log_path, cwd = ROOT) => {
    const arg_li = ['claude', ...claudeArgBuild(cfg)],
      [exit_code, full_log] = await cmdRun(
        arg_li,
        cwd,
        prompt_text,
        Boolean(cfg.verbose),
        ACTIVE_PROC_SET
      )
    write(log_path, full_log)
    return [exit_code, full_log]
  },
  headShaRead = async (dir) => {
    if (!repoGitExists(dir)) return ''
    const [code, out] = await cmdRun(['git', 'rev-parse', 'HEAD'], dir)
    return code === 0 ? out.trim() : ''
  },
  batchMetaPath = (root_dir) => join(root_dir, '.git/reweb-batch.json'),
  lockFilePath = (root_dir) => join(root_dir, '.git/reweb-dev.lock'),
  lockAcquire = (root_dir) => {
    if (!repoGitExists(root_dir)) return ''
    const path = lockFilePath(root_dir)
    if (existsSync(path)) {
      throw [
        ERR_BAD_ARG,
        'another issueDev run is active (lock exists: ' + path + ')'
      ]
    }
    write(path, String(process.pid) + '\n' + nowStamp() + '\n')
    return path
  },
  lockRelease = async (path) => {
    if (path && existsSync(path)) {
      await rm(path, { force: true }).catch(() => null)
    }
  },
  mergeBaseResolve = async (dir, target_li) => {
    const meta_path = batchMetaPath(dir)
    if (existsSync(meta_path)) {
      try {
        const parsed = JSON.parse(await read(meta_path))
        if (parsed?.pre_merge_sha) return String(parsed.pre_merge_sha)
      } catch {
        // Fallback to git merge-base when batch state is corrupted.
      }
    }
    if (!repoGitExists(dir)) return ''
    for (let idx = 0; idx < target_li.length; ++idx) {
      const branch = branchName(target_li[idx][0]),
        [mb_code, mb_out] = await cmdRun(
          ['git', 'merge-base', 'HEAD', branch],
          dir
        )
      if (mb_code === 0 && mb_out.trim()) return mb_out.trim()
    }
    return headShaRead(dir)
  },
  diffStatCollect = async (root_dir = ROOT, base_ref = '') => {
    if (!repoGitExists(root_dir)) return ''
    const arg_li =
        base_ref && base_ref !== 'HEAD'
          ? ['git', 'diff', '--stat', base_ref + '..HEAD']
          : ['git', 'diff', '--stat'],
      [code, out] = await cmdRun(arg_li, root_dir)
    return code === 0 ? out.trim().replaceAll('\n', '; ') : ''
  },
  assertUnclaimed = async (query, ing_dir) => {
    const hit = await issueFind(query, ing_dir).catch((err) => {
      if (Array.isArray(err) && err[0] === ERR_ISSUE_AMBIGUOUS) {
        throw [ERR_ISSUE_CLAIMED, query, err[2].join(',')]
      }
      if (!Array.isArray(err) || err[0] !== ERR_ISSUE_MISSING) throw err
      return null
    })
    if (hit) throw [ERR_ISSUE_CLAIMED, hit[0], hit[1]]
  },
  activeChildrenKill = () => {
    for (const proc of ACTIVE_PROC_SET) {
      try {
        proc.kill()
      } catch {
        // Process already exited.
      }
    }
    ACTIVE_PROC_SET.clear()
  }

export const argParse = (raw_li) => {
    const cfg = {
      dry_run: false,
      merge_only: false,
      release: false,
      full: false,
      model: '',
      effort: DEFAULT_EFFORT,
      max_retry: DEFAULT_RETRY,
      max_budget: '',
      no_gate: false,
      fast: false,
      verbose: false,
      query_li: []
    }
    for (let idx = 0; idx < raw_li.length; ++idx) {
      const arg = raw_li[idx]
      if (arg === '--dry-run') cfg.dry_run = true
      else if (arg === '--merge') cfg.merge_only = true
      else if (arg === '--release') cfg.release = true
      else if (arg === '--full') cfg.full = true
      else if (arg === '--verbose' || arg === '-v') cfg.verbose = true
      else if (arg === '--no-gate') cfg.no_gate = true
      else if (arg === '--fast') cfg.fast = true
      else if (arg === '--model' || arg.startsWith('--model=')) {
        const [val, next_idx] = valTake(raw_li, idx, '--model')
        cfg.model = val
        idx = next_idx
      } else if (arg === '--effort' || arg.startsWith('--effort=')) {
        const [val, next_idx] = valTake(raw_li, idx, '--effort')
        cfg.effort = val
        idx = next_idx
      } else if (arg === '--max-retry' || arg.startsWith('--max-retry=')) {
        const [val, next_idx] = valTake(raw_li, idx, '--max-retry'),
          parsed = Number.parseInt(val, 10)
        if (Number.isNaN(parsed) || parsed < 0) {
          throw [ERR_BAD_ARG, 'invalid --max-retry: ' + val]
        }
        cfg.max_retry = parsed
        idx = next_idx
      } else if (arg === '--max-budget' || arg.startsWith('--max-budget=')) {
        const [val, next_idx] = valTake(raw_li, idx, '--max-budget')
        cfg.max_budget = val
        idx = next_idx
      } else if (arg.startsWith('-')) {
        throw [ERR_BAD_ARG, 'unknown option: ' + arg]
      } else {
        cfg.query_li.push(arg)
      }
    }
    if (cfg.release && cfg.merge_only) {
      throw [ERR_BAD_ARG, 'cannot use --release with --merge']
    }
    return cfg
  },
  issueDevRun = async (
    cfg,
    todo_dir = TODO_DIR,
    done_dir = DONE_DIR,
    root_dir = ROOT,
    wt_base = WT_BASE,
    ing_dir = join(root_dir, 'issue/ing')
  ) => {
    if (cfg.query_li.length === 0) throw [ERR_BAD_ARG, USAGE]
    const target_li = []
    if (cfg.release) {
      for (let idx = 0; idx < cfg.query_li.length; ++idx) {
        const [slug, abs_path, rel_path] = await issueFind(
          cfg.query_li[idx],
          ing_dir
        )
        if (!target_li.some((item) => item[1] === abs_path)) {
          target_li.push([slug, abs_path, rel_path])
        }
      }
      if (cfg.dry_run) {
        return {
          ok: true,
          dry_run: true,
          release: true,
          gate_mode: 'none',
          target_li,
          wt_plan_li: [],
          moved_li: []
        }
      }
      const lock_path = lockAcquire(root_dir)
      try {
        const moved_li = []
        for (let idx = 0; idx < target_li.length; ++idx) {
          const [slug, abs_path] = target_li[idx]
          await wtPurge(slug, root_dir, wt_base)
          const dest_path = await issueMove(abs_path, ing_dir, todo_dir)
          moved_li.push([slug, dest_path])
        }
        const rel_batch = target_li
          .map(([slug]) => issueIdFromSlug(slug))
          .join('+')
        await repoAutoSave(
          root_dir,
          bilingualCommitMsg(
            'chore',
            '退回',
            rel_batch,
            'release ' + rel_batch + ' back to issue/todo',
            '退回 ' + rel_batch + ' 至 issue/todo'
          )
        )
        const meta_path = batchMetaPath(root_dir)
        if (existsSync(meta_path)) {
          await rm(meta_path, { force: true }).catch(() => null)
        }
        return { ok: true, dry_run: false, release: true, target_li, moved_li }
      } finally {
        await lockRelease(lock_path)
      }
    }

    for (let idx = 0; idx < cfg.query_li.length; ++idx) {
      const query = cfg.query_li[idx]
      let slug = '',
        abs_path = '',
        rel_path = ''
      if (cfg.merge_only) {
        ;[slug, abs_path, rel_path] = await issueFindIn(query, [
          ing_dir,
          todo_dir
        ])
      } else {
        await assertUnclaimed(query, ing_dir)
        ;[slug, abs_path, rel_path] = await issueFind(query, todo_dir)
        const claimed_path = join(ing_dir, rel_path)
        if (existsSync(claimed_path)) {
          throw [ERR_ISSUE_CLAIMED, slug, claimed_path]
        }
        // Reject the card before claiming it: a developer agent cannot
        // recover from a reference path that points at nothing.
        const { bad_li } = await issueRefCheck([abs_path], root_dir)
        if (bad_li.length > 0) throw [ERR_ISSUE_REF_BAD, slug, bad_li]
      }
      if (!target_li.some((item) => item[1] === abs_path)) {
        const meta = issueMetaParse(await read(abs_path)),
          dev_msg = issueCommitMsg(slug, meta, 'dev'),
          merge_msg = issueCommitMsg(slug, meta, 'merge')
        target_li.push([slug, abs_path, rel_path, dev_msg, merge_msg])
      }
    }

    if (cfg.dry_run) {
      return {
        ok: true,
        dry_run: true,
        release: false,
        target_li: target_li.map(([slug, abs_path]) => [slug, abs_path]),
        wt_plan_li: target_li.map(([slug]) => [
          slug,
          wtDir(slug, wt_base),
          branchName(slug)
        ]),
        gate_mode: cfg.full ? 'L2-full' : 'L1-diff',
        claude_arg_li: claudeArgBuild(cfg),
        moved_li: []
      }
    }

    const lock_path = lockAcquire(root_dir)
    try {
      const start_ms = Date.now(),
        stamp = nowStamp(),
        batch_id = target_li.map(([slug]) => issueIdFromSlug(slug)).join('+'),
        log_map = new Map()
      let pre_merge_sha = ''

      if (!cfg.merge_only) {
        for (let idx = 0; idx < target_li.length; ++idx) {
          target_li[idx][1] = await issueMove(
            target_li[idx][1],
            todo_dir,
            ing_dir
          )
        }
        const save_res = await repoAutoSave(
          root_dir,
          bilingualCommitMsg(
            'chore',
            '维护',
            'wip',
            'claim ' + batch_id + ' into issue/ing',
            '认领 ' + batch_id + ' 至 issue/ing'
          )
        )
        if (!save_res.ok) {
          throw [ERR_MERGE_CONFLICT, 'workspace', save_res.conflict_li]
        }
        pre_merge_sha = await headShaRead(root_dir)
        if (repoGitExists(root_dir)) {
          write(
            batchMetaPath(root_dir),
            JSON.stringify({ batch_id, pre_merge_sha }) + '\n'
          )
        }
        const wt_li = []
        for (let idx = 0; idx < target_li.length; ++idx) {
          wt_li.push(await wtCreate(target_li[idx][0], root_dir, wt_base))
        }
        const dev_res_li = await Promise.all(
            target_li.map(async ([slug, abs_path], idx) => {
              const wt_dir = wt_li[idx].wt_dir,
                rel_issue = relative(root_dir, abs_path),
                wt_issue_path = join(wt_dir, rel_issue),
                card_path = existsSync(wt_issue_path)
                  ? wt_issue_path
                  : abs_path,
                prompt_text = await issuePromptBuild(card_path, wt_dir),
                log_path = join(LOG_DIR, 'dev-' + slug + '-' + stamp + '.log'),
                [exit_code] = await claudeExec(
                  prompt_text,
                  cfg,
                  log_path,
                  wt_dir
                )
              log_map.set(slug, log_path)
              return [slug, abs_path, log_path, exit_code]
            })
          ),
          fail_li = dev_res_li.filter(([, , , code]) => code !== 0)
        if (fail_li.length > 0) throw [ERR_CLAUDE_FAIL, fail_li]
      } else {
        pre_merge_sha = await mergeBaseResolve(root_dir, target_li)
      }

      let any_merged = false
      for (let idx = 0; idx < target_li.length; ++idx) {
        const [slug, , , dev_msg, merge_msg] = target_li[idx],
          m_res = await wtMerge(slug, dev_msg, merge_msg, root_dir, wt_base)
        if (!m_res.ok) {
          throw [
            ERR_MERGE_CONFLICT,
            m_res.slug,
            m_res.conflict_li,
            m_res.err_out
          ]
        }
        if (m_res.merged) any_merged = true
      }
      if (any_merged) await codegraphSync(root_dir)

      const passed_gate_li = []
      if (!cfg.no_gate) {
        const gate_opt_li = []
        if (cfg.fast) gate_opt_li.push([OPT_FAST, true])
        if (cfg.full) gate_opt_li.push([OPT_FULL, true])
        if (pre_merge_sha) gate_opt_li.push([OPT_BASE_REF, pre_merge_sha])
        const path_li = target_li.map(([, item_path]) => item_path),
          fix_slug = target_li.map(([slug]) => slug).join('+')
        let gate_res = await issueGateRun(gate_opt_li, root_dir)
        for (let retry = 0; !gate_res.ok && retry < cfg.max_retry; ++retry) {
          const gate_name =
              GATE_NAME_MAP.get(gate_res.failed_gate) ??
              'Gate #' + String(gate_res.failed_gate),
            fix_prompt = await issueFixPromptBuild(
              path_li,
              gate_name,
              gate_res.log,
              root_dir
            ),
            fix_log = join(
              LOG_DIR,
              'fix-' +
                fix_slug +
                '-' +
                stamp +
                '-r' +
                String(retry + 1) +
                '.log'
            ),
            [fix_code] = await claudeExec(fix_prompt, cfg, fix_log, root_dir)
          if (fix_code !== 0) {
            if (repoGitExists(root_dir)) {
              await cmdRun(['git', 'checkout', '--', '.'], root_dir)
              await cmdRun(['git', 'clean', '-fd'], root_dir)
            }
            break
          }
          await repoAutoSave(
            root_dir,
            bilingualCommitMsg(
              'fix',
              '修复',
              batch_id,
              'fix gate failure',
              '修复门禁校验失败'
            )
          )
          gate_res = await issueGateRun(gate_opt_li, root_dir)
        }
        if (!gate_res.ok) {
          const fail_log_path = join(
            LOG_DIR,
            'gate-fail-' + fix_slug + '-' + stamp + '.log'
          )
          write(fail_log_path, gate_res.log)
          throw [ERR_GATE_FAIL, gate_res.failed_gate, fail_log_path]
        }
        write(
          join(LOG_DIR, 'gate-' + fix_slug + '-' + stamp + '.log'),
          gate_res.log
        )
        for (let idx = 0; idx < gate_res.passed_li.length; ++idx) {
          const gid = gate_res.passed_li[idx]
          passed_gate_li.push(GATE_NAME_MAP.get(gid) ?? String(gid))
        }
      }

      const elapsed_s = ((Date.now() - start_ms) / 1000).toFixed(1),
        stat_text = await diffStatCollect(root_dir, pre_merge_sha),
        moved_li = []
      for (let idx = 0; idx < target_li.length; ++idx) {
        const [slug, abs_path] = target_li[idx],
          log_path = log_map.get(slug) ?? '',
          line_li = [
            '- Runner: claude CLI (' +
              (cfg.model || 'default') +
              ', effort=' +
              cfg.effort +
              ')',
            '- Branch: ' + branchName(slug),
            '- Elapsed: ' + elapsed_s + 's'
          ]
        if (log_path) line_li.push('- Log: ' + log_path)
        line_li.push(
          '- Gates (' +
            (cfg.full ? 'L2-full' : 'L1-diff') +
            '): ' +
            (cfg.no_gate ? 'skipped (--no-gate)' : passed_gate_li.join(', '))
        )
        if (stat_text) line_li.push('- Diff: ' + stat_text)
        await issueReportAppend(abs_path, 'Dev Execution Report', line_li)
        const dest_path = await issueMove(abs_path, ing_dir, done_dir)
        moved_li.push([slug, dest_path])
      }
      if (repoGitExists(root_dir)) {
        await repoAutoSave(
          root_dir,
          bilingualCommitMsg(
            'chore',
            '完成',
            batch_id,
            'move ' + batch_id + ' to issue/done',
            '完成 ' + batch_id + ' 并移入 issue/done'
          )
        )
        const meta_path = batchMetaPath(root_dir)
        if (existsSync(meta_path)) {
          await rm(meta_path, { force: true }).catch(() => null)
        }
      }
      return { ok: true, dry_run: false, release: false, target_li, moved_li }
    } finally {
      await lockRelease(lock_path)
    }
  }

if (import.meta.main) {
  const signalHandler = () => {
    activeChildrenKill()
    rm(lockFilePath(ROOT), { force: true }).catch(() => null)
    process.exit(130)
  }
  process.on('SIGINT', signalHandler)
  process.on('SIGTERM', signalHandler)

  const raw_li = Bun.argv.slice(2)
  if (raw_li.includes('--help') || raw_li.includes('-h')) {
    console.log(USAGE)
    process.exit(0)
  }
  const res = await Promise.resolve()
    .then(() => issueDevRun(argParse(raw_li)))
    .catch((err) => {
      if (Array.isArray(err)) {
        const code = err[0]
        if (code === ERR_CLAUDE_FAIL) {
          for (let idx = 0; idx < err[1].length; ++idx) {
            const [slug, , log_path, exit_code] = err[1][idx]
            console.error(
              'claude fail: ' +
                slug +
                ' code=' +
                String(exit_code) +
                ' log=' +
                log_path
            )
          }
        } else if (code === ERR_ISSUE_REF_BAD) {
          console.error('broken reference path in card ' + err[1] + ':')
          err[2].forEach(([md_path, line_no, path]) =>
            console.error(
              '  ' + md_path + ':' + String(line_no) + ' missing ' + path
            )
          )
          console.error(
            'next: fix the card, or scan everything with ./tool/issueRefCheck.js'
          )
        } else if (code === ERR_ISSUE_CLAIMED) {
          console.error(
            'already claimed in issue/ing: ' +
              err[1] +
              ' (' +
              err[2] +
              '); use --merge to resume or --release to return to todo'
          )
        } else if (code === ERR_MERGE_CONFLICT) {
          const detail =
            Array.isArray(err[2]) && err[2].length > 0
              ? err[2].join(', ')
              : String(err[3] ?? '')
          console.error('merge conflict on ' + err[1] + ': ' + detail)
          console.error('next: ./tool/issueDev.js --merge <batch_id...>')
        } else if (code === ERR_GATE_FAIL) {
          console.error('gate fail #' + String(err[1]) + ' log=' + err[2])
        } else {
          console.error(err.slice(1).join(' '))
        }
      } else {
        console.error(String(err))
      }
      process.exit(1)
    })

  if (res.dry_run) {
    console.log('gate mode: ' + res.gate_mode)
    for (let idx = 0; idx < res.wt_plan_li.length; ++idx) {
      const [slug, wt_dir, branch] = res.wt_plan_li[idx]
      console.log(
        'dry-run worktree: ' + slug + ' -> ' + wt_dir + ' (' + branch + ')'
      )
    }
    for (let idx = 0; idx < res.target_li.length; ++idx) {
      const [slug, src_path] = res.target_li[idx]
      console.log(
        res.release
          ? 'dry-run release: ' + slug + ' | ' + src_path + ' -> ' + TODO_DIR
          : 'dry-run target: ' +
              slug +
              ' | ' +
              src_path +
              ' -> ' +
              ING_DIR +
              ' -> ' +
              DONE_DIR
      )
    }
    process.exit(0)
  }
  for (let idx = 0; idx < res.moved_li.length; ++idx) {
    const [slug, dest_path] = res.moved_li[idx]
    console.log(
      (res.release ? 'released: ' : 'done: ') + slug + ' -> ' + dest_path
    )
  }
}
