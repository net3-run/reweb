#!/usr/bin/env -S bun
import { existsSync } from 'node:fs'
import { lstat, mkdir, readdir, readlink, rm, symlink } from 'node:fs/promises'
import { dirname, join } from 'node:path'
import read from '@1-/read'
import {
  DONE_DIR,
  ERR_BAD_ARG,
  ING_DIR,
  TODO_DIR,
  bilingualCommitMsg,
  issueCommitMsg,
  issueFindIn,
  issueMetaParse
} from './issueState.js'
import cmdRun from './lib/cmdRun.js'
import { codegraphSync } from './lib/codegraphSync.js'
import { ROOT, WT_BASE, repoGitExists } from './lib/repo.js'

const LINK_REL_LI = ['target', 'node_modules', '.codegraph', 'sh', 'skill'],
  CONFLICT_MARKER_RE = /^(?:<{7}(?: |$)|={7}$|>{7}(?: |$))/m,
  USAGE = [
    'usage:',
    '  ./tool/issueWt.js list',
    '  ./tool/issueWt.js create <slug...>',
    '  ./tool/issueWt.js merge <slug...>',
    '  ./tool/issueWt.js clean <slug...>',
    '  ./tool/issueWt.js purge <slug...>'
  ].join('\n'),
  pathExists = async (path) => {
    const st = await lstat(path).catch(() => null)
    return st !== null
  },
  linkCreate = async (src, dst) => {
    if (await pathExists(dst)) return false
    await mkdir(dirname(dst), { recursive: true })
    await symlink(src, dst)
    return true
  },
  wtLinkExcludeList = async (wt_dir, root_dir) => {
    const exclude_li = []
    for (let i = 0; i < LINK_REL_LI.length; ++i) {
      const rel = LINK_REL_LI[i],
        src = join(root_dir, rel),
        dst = join(wt_dir, rel),
        st = await lstat(dst).catch(() => null)
      if (st && st.isSymbolicLink()) {
        const target = await readlink(dst).catch(() => '')
        if (target === src) exclude_li.push(rel)
      }
    }
    return exclude_li
  },
  unmergedPathList = async (dir) => {
    const [u_code, u_out] = await cmdRun(['git', 'ls-files', '-u'], dir)
    if (u_code !== 0 || !u_out.trim()) return []
    const seen = new Set(),
      path_li = [],
      line_li = u_out.split(/\r?\n/)
    for (let i = 0; i < line_li.length; ++i) {
      const line = line_li[i],
        tab = line.indexOf('\t')
      if (tab === -1) continue
      const file = line.slice(tab + 1).trim()
      if (file && !seen.has(file)) {
        seen.add(file)
        path_li.push(file)
      }
    }
    return path_li
  },
  conflictPathList = async (dir) => {
    const [d_code, d_out] = await cmdRun(
      ['git', 'diff', '--name-only', '--diff-filter=U'],
      dir
    )
    if (d_code === 0 && d_out.trim()) {
      return d_out
        .split(/\r?\n/)
        .map((s) => s.trim())
        .filter(Boolean)
    }
    return unmergedPathList(dir)
  },
  branchExists = async (dir, branch) => {
    const [code] = await cmdRun(
      ['git', 'show-ref', '--verify', '--quiet', 'refs/heads/' + branch],
      dir
    )
    return code === 0
  },
  porcelainHasChange = (raw_out, exclude_li) => {
    if (!raw_out) return false
    const exclude_set = new Set(exclude_li),
      entry_li = raw_out.split('\0')
    let skip_next = false
    for (let i = 0; i < entry_li.length; ++i) {
      const entry = entry_li[i]
      if (!entry) continue
      if (skip_next) {
        skip_next = false
        continue
      }
      const x = entry[0],
        path = entry.slice(3)
      if (x === 'R' || x === 'C') skip_next = true
      if (!exclude_set.has(path)) return true
    }
    return false
  }

export const branchName = (slug) => 'issue/' + slug,
  wtDir = (slug, wt_base = WT_BASE) => join(wt_base, slug),
  metaMsgResolve = async (query, root_dir = ROOT) => {
    const dir_li = [
        join(root_dir, 'issue/ing'),
        join(root_dir, 'issue/todo'),
        join(root_dir, 'issue/done')
      ],
      found = await issueFindIn(query, dir_li).catch(() => null)
    if (found) {
      const [slug, abs_path] = found,
        meta = issueMetaParse(await read(abs_path))
      return [
        slug,
        issueCommitMsg(slug, meta, 'dev'),
        issueCommitMsg(slug, meta, 'merge')
      ]
    }
    return [
      query,
      bilingualCommitMsg('feat', '新增', query, query),
      bilingualCommitMsg('merge', '合并', query, query)
    ]
  },
  repoAutoSave = async (dir, msg, exclude_li = []) => {
    const [mh_code] = await cmdRun(
      ['git', 'rev-parse', '-q', '--verify', 'MERGE_HEAD'],
      dir
    )
    if (mh_code === 0) {
      const unmerged_li = await unmergedPathList(dir),
        unresolved_li = []
      for (let i = 0; i < unmerged_li.length; ++i) {
        const rel = unmerged_li[i],
          abs = join(dir, rel)
        if (!existsSync(abs)) continue
        const content = await read(abs)
        if (CONFLICT_MARKER_RE.test(content)) unresolved_li.push(rel)
      }
      if (unresolved_li.length > 0) {
        return { ok: false, conflict_li: unresolved_li }
      }
      const [add_code, add_out] = await cmdRun(['git', 'add', '-A'], dir)
      if (add_code !== 0) {
        throw [ERR_BAD_ARG, 'git add failed in ' + dir + ': ' + add_out]
      }
      const [cm_code, cm_out] = await cmdRun(
        ['git', 'commit', '--no-edit'],
        dir
      )
      if (cm_code !== 0) {
        throw [ERR_BAD_ARG, 'git commit failed in ' + dir + ': ' + cm_out]
      }
      return { ok: true, finalized_merge: true, saved: false, conflict_li: [] }
    }
    const [st_code, st_out] = await cmdRun(
      ['git', 'status', '--porcelain', '-z'],
      dir
    )
    if (st_code === 0 && porcelainHasChange(st_out, exclude_li)) {
      const [add_code, add_out] = await cmdRun(['git', 'add', '-A'], dir)
      if (add_code !== 0) {
        throw [ERR_BAD_ARG, 'git add failed in ' + dir + ': ' + add_out]
      }
      if (exclude_li.length > 0) {
        await cmdRun(['git', 'reset', '-q', 'HEAD', '--', ...exclude_li], dir)
      }
      const [diff_code] = await cmdRun(
        ['git', 'diff', '--cached', '--quiet'],
        dir
      )
      if (diff_code === 0) {
        return {
          ok: true,
          finalized_merge: false,
          saved: false,
          conflict_li: []
        }
      }
      const [cm_code, cm_out] = await cmdRun(['git', 'commit', '-m', msg], dir)
      if (cm_code !== 0) {
        throw [ERR_BAD_ARG, 'git commit failed in ' + dir + ': ' + cm_out]
      }
      return { ok: true, finalized_merge: false, saved: true, conflict_li: [] }
    }
    return { ok: true, finalized_merge: false, saved: false, conflict_li: [] }
  },
  wtRemove = async (slug, root_dir = ROOT, wt_base = WT_BASE) => {
    const wt_dir = wtDir(slug, wt_base)
    if (repoGitExists(root_dir)) {
      if (existsSync(wt_dir)) {
        await cmdRun(['git', 'worktree', 'remove', '--force', wt_dir], root_dir)
      }
      await cmdRun(['git', 'worktree', 'prune'], root_dir)
    }
    if (existsSync(wt_dir)) {
      await rm(wt_dir, { recursive: true, force: true })
    }
    return wt_dir
  },
  wtCreate = async (slug, root_dir = ROOT, wt_base = WT_BASE) => {
    await wtRemove(slug, root_dir, wt_base)
    await mkdir(wt_base, { recursive: true })
    const wt_dir = wtDir(slug, wt_base),
      branch = branchName(slug),
      [code, out] = await cmdRun(
        ['git', 'worktree', 'add', '-B', branch, wt_dir, 'HEAD'],
        root_dir
      )
    if (code !== 0) {
      throw [ERR_BAD_ARG, 'worktree add failed: ' + out]
    }
    const linked_li = []
    for (let i = 0; i < LINK_REL_LI.length; ++i) {
      const rel = LINK_REL_LI[i],
        src = join(root_dir, rel),
        dst = join(wt_dir, rel)
      if (rel === 'target' && !existsSync(src)) {
        await mkdir(src, { recursive: true })
      }
      if (!existsSync(src)) continue
      if (await linkCreate(src, dst)) linked_li.push(rel)
    }
    return { slug, branch, wt_dir, linked_li }
  },
  wtCommit = async (slug, commit_msg, root_dir = ROOT, wt_base = WT_BASE) => {
    const wt_dir = wtDir(slug, wt_base)
    if (!existsSync(wt_dir)) return false
    const exclude_li = await wtLinkExcludeList(wt_dir, root_dir),
      res = await repoAutoSave(wt_dir, commit_msg, exclude_li)
    return res.saved || res.finalized_merge
  },
  wtMerge = async (
    slug,
    commit_msg,
    merge_msg,
    root_dir = ROOT,
    wt_base = WT_BASE
  ) => {
    await wtCommit(slug, commit_msg, root_dir, wt_base)
    const branch = branchName(slug)
    if (!(await branchExists(root_dir, branch))) {
      await wtRemove(slug, root_dir, wt_base)
      return { ok: true, slug, merged: false, conflict_li: [] }
    }
    const save_res = await repoAutoSave(
      root_dir,
      bilingualCommitMsg(
        'chore',
        '维护',
        'wip',
        'save working tree before merge ' + slug,
        '合并 ' + slug + ' 前保存工作区改动'
      )
    )
    if (!save_res.ok) {
      return {
        ok: false,
        slug,
        merged: false,
        conflict_li: save_res.conflict_li
      }
    }
    const [cnt_code, cnt_out] = await cmdRun(
      ['git', 'rev-list', '--count', 'HEAD..' + branch],
      root_dir
    )
    if (cnt_code === 0 && Number.parseInt(cnt_out.trim(), 10) === 0) {
      await wtRemove(slug, root_dir, wt_base)
      return { ok: true, slug, merged: false, conflict_li: [] }
    }
    const [m_code] = await cmdRun(
      ['git', 'merge', '--no-ff', branch, '-m', merge_msg],
      root_dir
    )
    if (m_code !== 0) {
      const conflict_li = await conflictPathList(root_dir)
      return { ok: false, slug, merged: false, conflict_li }
    }
    await wtRemove(slug, root_dir, wt_base)
    return { ok: true, slug, merged: true, conflict_li: [] }
  },
  wtPurge = async (slug, root_dir = ROOT, wt_base = WT_BASE) => {
    await wtRemove(slug, root_dir, wt_base)
    const branch = branchName(slug)
    if (!(await branchExists(root_dir, branch))) return false
    const [d_code] = await cmdRun(['git', 'branch', '-D', branch], root_dir)
    return d_code === 0
  },
  wtList = async (wt_base = WT_BASE) => {
    if (!existsSync(wt_base)) return []
    const entry_li = await readdir(wt_base, { withFileTypes: true })
    return entry_li
      .filter(
        (entry) =>
          entry.isDirectory() && existsSync(join(wt_base, entry.name, '.git'))
      )
      .map((entry) => entry.name)
      .sort()
  }

if (import.meta.main) {
  const raw_li = Bun.argv.slice(2),
    cmd = raw_li[0]
  if (!cmd || cmd === '--help' || cmd === '-h') {
    console.log(USAGE)
    process.exit(0)
  }
  if (cmd === 'list') {
    const wt_li = await wtList()
    console.log('worktrees (' + String(wt_li.length) + '):')
    for (let i = 0; i < wt_li.length; ++i) {
      console.log('  - ' + join(WT_BASE, wt_li[i]))
    }
    process.exit(0)
  }
  const arg_li = raw_li.slice(1)
  if (arg_li.length === 0) {
    console.error(USAGE)
    process.exit(1)
  }
  if (cmd === 'create') {
    for (let i = 0; i < arg_li.length; ++i) {
      const q = arg_li[i],
        found = await issueFindIn(q, [ING_DIR, TODO_DIR, DONE_DIR]).catch(
          () => null
        ),
        slug = found ? found[0] : q,
        res = await wtCreate(slug)
      console.log('created: ' + res.wt_dir + ' (' + res.branch + ')')
    }
    process.exit(0)
  }
  if (cmd === 'merge') {
    let any_merged = false
    for (let i = 0; i < arg_li.length; ++i) {
      const [slug, dev_msg, merge_msg] = await metaMsgResolve(arg_li[i], ROOT),
        res = await wtMerge(slug, dev_msg, merge_msg)
      if (!res.ok) {
        console.error(
          'merge conflict on ' + res.slug + ': ' + res.conflict_li.join(', ')
        )
        process.exit(1)
      }
      if (res.merged) any_merged = true
      console.log('merged: ' + res.slug + ' merged=' + String(res.merged))
    }
    if (any_merged) await codegraphSync(ROOT)
    process.exit(0)
  }
  if (cmd === 'clean') {
    for (let i = 0; i < arg_li.length; ++i) {
      const removed = await wtRemove(arg_li[i])
      console.log('cleaned: ' + removed)
    }
    process.exit(0)
  }
  if (cmd === 'purge') {
    for (let i = 0; i < arg_li.length; ++i) {
      const deleted = await wtPurge(arg_li[i])
      console.log('purged: ' + arg_li[i] + ' branch_deleted=' + String(deleted))
    }
    process.exit(0)
  }
  console.error(USAGE)
  process.exit(1)
}
