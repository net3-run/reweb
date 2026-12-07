#!/usr/bin/env -S bun
import { existsSync } from 'node:fs'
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
import {
  DONE_DIR,
  ERR_BAD_ARG,
  ERR_CLAUDE_FAIL,
  ERR_GATE_FAIL,
  ERR_ISSUE_AMBIGUOUS,
  ERR_ISSUE_CLAIMED,
  ERR_ISSUE_MISSING,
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
  wtRemove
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
  claudeExec = async (slug, prompt_text, cfg, log_path, cwd = ROOT) => {
    const arg_li = ['claude', ...claudeArgBuild(cfg)],
      [exit_code, full_log] = await cmdRun(arg_li, cwd, {
        input: prompt_text,
        verbose: Boolean(cfg.verbose)
      })
    write(log_path, full_log)
    return [exit_code, full_log]
  },
  headShaRead = async (dir) => {
    if (!repoGitExists(dir)) return ''
    const [code, out] = await cmdRun(['git', 'rev-parse', 'HEAD'], dir)
    return code === 0 ? out.trim() : ''
  },
  mergeBaseResolve = async (dir, target_li) => {
    if (!repoGitExists(dir)) return ''
    for (let i = 0; i < target_li.length; ++i) {
      const branch = branchName(target_li[i][0]),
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
      for (let i = 0; i < cfg.query_li.length; ++i) {
        const [slug, abs_path, rel_path] = await issueFind(
          cfg.query_li[i],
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
          target_li,
          wt_plan_li: [],
          moved_li: []
        }
      }
      const moved_li = []
      for (let i = 0; i < target_li.length; ++i) {
        const [slug, abs_path] = target_li[i]
        await wtRemove(slug, root_dir, wt_base)
        const dest_path = await issueMove(abs_path, ing_dir, todo_dir)
        moved_li.push([slug, dest_path])
      }
      return { ok: true, dry_run: false, release: true, target_li, moved_li }
    }

    for (let i = 0; i < cfg.query_li.length; ++i) {
      const q = cfg.query_li[i]
      let slug = '',
        abs_path = '',
        rel_path = ''
      if (cfg.merge_only) {
        ;[slug, abs_path, rel_path] = await issueFindIn(q, [ing_dir, todo_dir])
      } else {
        await assertUnclaimed(q, ing_dir)
        ;[slug, abs_path, rel_path] = await issueFind(q, todo_dir)
        const claimed_path = join(ing_dir, rel_path)
        if (existsSync(claimed_path)) {
          throw [ERR_ISSUE_CLAIMED, slug, claimed_path]
        }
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

    const start_ms = Date.now(),
      stamp = nowStamp(),
      batch_id = target_li.map(([s]) => issueIdFromSlug(s)).join('+'),
      log_map = new Map()
    let pre_merge_sha = ''

    if (!cfg.merge_only) {
      for (let i = 0; i < target_li.length; ++i) {
        target_li[i][1] = await issueMove(target_li[i][1], todo_dir, ing_dir)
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
      const wt_li = []
      for (let i = 0; i < target_li.length; ++i) {
        wt_li.push(await wtCreate(target_li[i][0], root_dir, wt_base))
      }
      const dev_res_li = await Promise.all(
          target_li.map(async ([slug, abs_path], idx) => {
            const wt_dir = wt_li[idx].wt_dir,
              rel_issue = relative(root_dir, abs_path),
              wt_issue_path = join(wt_dir, rel_issue),
              card_path = existsSync(wt_issue_path) ? wt_issue_path : abs_path,
              prompt_text = await issuePromptBuild(card_path, wt_dir),
              log_path = join(LOG_DIR, 'dev-' + slug + '-' + stamp + '.log'),
              [exit_code] = await claudeExec(
                slug,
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
    for (let i = 0; i < target_li.length; ++i) {
      const [slug, , , dev_msg, merge_msg] = target_li[i],
        m_res = await wtMerge(slug, dev_msg, merge_msg, root_dir, wt_base)
      if (!m_res.ok) throw [ERR_MERGE_CONFLICT, m_res.slug, m_res.conflict_li]
      if (m_res.merged) any_merged = true
    }
    if (any_merged) await codegraphSync(root_dir)

    const passed_gate_li = []
    if (!cfg.no_gate) {
      const gate_opt_li = []
      if (cfg.fast) gate_opt_li.push([OPT_FAST, true])
      if (cfg.full) gate_opt_li.push([OPT_FULL, true])
      if (pre_merge_sha) gate_opt_li.push([OPT_BASE_REF, pre_merge_sha])
      const path_li = target_li.map(([, p]) => p),
        fix_slug = target_li.map(([s]) => s).join('+')
      let gate_res = await issueGateRun(gate_opt_li, root_dir)
      for (let retry = 0; !gate_res.ok && retry < cfg.max_retry; ++retry) {
        const gate_name =
            GATE_NAME_MAP.get(gate_res.failed_gate) ??
            'Gate #' + String(gate_res.failed_gate),
          fix_prompt = await issueFixPromptBuild(
            path_li,
            gate_name,
            gate_res.log
          ),
          fix_log = join(
            LOG_DIR,
            'fix-' + fix_slug + '-' + stamp + '-r' + String(retry + 1) + '.log'
          ),
          [fix_code] = await claudeExec(
            fix_slug + ':fix',
            fix_prompt,
            cfg,
            fix_log,
            root_dir
          )
        if (fix_code !== 0) break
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
      for (let i = 0; i < gate_res.passed_li.length; ++i) {
        const gid = gate_res.passed_li[i]
        passed_gate_li.push(GATE_NAME_MAP.get(gid) ?? String(gid))
      }
    }

    const elapsed_s = ((Date.now() - start_ms) / 1000).toFixed(1),
      stat_text = await diffStatCollect(root_dir, pre_merge_sha),
      moved_li = []
    for (let i = 0; i < target_li.length; ++i) {
      const [slug, abs_path] = target_li[i],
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
    return { ok: true, dry_run: false, release: false, target_li, moved_li }
  }

if (import.meta.main) {
  const raw_li = Bun.argv.slice(2)
  if (raw_li.includes('--help') || raw_li.includes('-h')) {
    console.log(USAGE)
    process.exit(0)
  }
  const cfg = argParse(raw_li),
    res = await issueDevRun(cfg).catch((err) => {
      if (Array.isArray(err)) {
        const code = err[0]
        if (code === ERR_CLAUDE_FAIL) {
          for (let i = 0; i < err[1].length; ++i) {
            const [slug, , log_path, exit_code] = err[1][i]
            console.error(
              'claude fail: ' +
                slug +
                ' code=' +
                String(exit_code) +
                ' log=' +
                log_path
            )
          }
        } else if (code === ERR_ISSUE_CLAIMED) {
          console.error(
            'already claimed in issue/ing: ' +
              err[1] +
              ' (' +
              err[2] +
              '); use --merge to resume or --release to return to todo'
          )
        } else if (code === ERR_MERGE_CONFLICT) {
          console.error(
            'merge conflict on ' + err[1] + ': ' + err[2].join(', ')
          )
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
    for (let i = 0; i < res.wt_plan_li.length; ++i) {
      const [slug, wt_dir, branch] = res.wt_plan_li[i]
      console.log(
        'dry-run worktree: ' + slug + ' -> ' + wt_dir + ' (' + branch + ')'
      )
    }
    for (let i = 0; i < res.target_li.length; ++i) {
      const [slug, src_path] = res.target_li[i]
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
  for (let i = 0; i < res.moved_li.length; ++i) {
    const [slug, dest_path] = res.moved_li[i]
    console.log(
      (res.release ? 'released: ' : 'done: ') + slug + ' -> ' + dest_path
    )
  }
}
