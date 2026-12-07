#!/usr/bin/env -S bun
import { existsSync } from 'node:fs'
import { lstat, mkdir, readdir, readlink, rm, symlink } from 'node:fs/promises'
import { dirname, isAbsolute, join } from 'node:path'
import read from '@1-/read'
import write from '@3-/write'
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

const LINK_REL_LI = ['node_modules', '.codegraph', 'sh', 'skill'],
  WT_EXCLUDE_REL_LI = ['target', ...LINK_REL_LI],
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
    const info = await lstat(path).catch(() => null)
    return info !== null
  },
  linkCreate = async (src, dst) => {
    if (await pathExists(dst)) return false
    await mkdir(dirname(dst), { recursive: true })
    await symlink(src, dst)
    return true
  },
  targetCopyOnWrite = async (src, dst) => {
    if (await pathExists(dst)) return false
    if (!existsSync(src)) {
      await mkdir(dst, { recursive: true })
      return true
    }
    const copy_cmd =
        process.platform === 'darwin'
          ? ['cp', '-cR', src, dst]
          : ['cp', '-a', '--reflink=auto', src, dst],
      [copy_code] = await cmdRun(copy_cmd, ROOT)
    if (copy_code === 0) return true
    await rm(dst, { recursive: true, force: true }).catch(() => null)
    await mkdir(dst, { recursive: true })
    return true
  },
  wtPrivateExcludeEnsure = async (wt_dir) => {
    const [code, out] = await cmdRun(
      ['git', 'rev-parse', '--git-path', 'info/exclude'],
      wt_dir
    )
    if (code !== 0 || !out.trim()) return
    const raw_path = out.trim(),
      exclude_path = isAbsolute(raw_path) ? raw_path : join(wt_dir, raw_path),
      existing = existsSync(exclude_path) ? await read(exclude_path) : '',
      line_li = existing.split(/\r?\n/).filter(Boolean),
      line_set = new Set(line_li)
    let changed = false
    for (let idx = 0; idx < WT_EXCLUDE_REL_LI.length; ++idx) {
      const rel = WT_EXCLUDE_REL_LI[idx]
      if (!line_set.has(rel)) {
        line_li.push(rel)
        changed = true
      }
    }
    if (changed) write(exclude_path, line_li.join('\n') + '\n')
  },
  wtLinkExcludeList = async (wt_dir, root_dir) => {
    const exclude_li = []
    if (await pathExists(join(wt_dir, 'target'))) {
      exclude_li.push('target')
    }
    for (let idx = 0; idx < LINK_REL_LI.length; ++idx) {
      const rel = LINK_REL_LI[idx],
        src = join(root_dir, rel),
        dst = join(wt_dir, rel),
        info = await lstat(dst).catch(() => null)
      if (info && info.isSymbolicLink()) {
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
    for (let idx = 0; idx < line_li.length; ++idx) {
      const line = line_li[idx],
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
        .map((line) => line.trim())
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
  branchHasUnmergedCommit = async (dir, branch) => {
    if (!(await branchExists(dir, branch))) return false
    const [code, out] = await cmdRun(
      ['git', 'rev-list', '--count', 'HEAD..' + branch],
      dir
    )
    return code === 0 && Number.parseInt(out.trim(), 10) > 0
  },
  cargoLockAutoResolve = async (root_dir) => {
    const [chk_code] = await cmdRun(
      ['git', 'checkout', '--ours', '--', 'Cargo.lock'],
      root_dir
    )
    if (chk_code !== 0) return false
    const [gen_code] = await cmdRun(['cargo', 'generate-lockfile'], root_dir)
    if (gen_code !== 0) return false
    const [add_code] = await cmdRun(
      ['git', 'add', '--', 'Cargo.lock'],
      root_dir
    )
    if (add_code !== 0) return false
    const [cm_code] = await cmdRun(['git', 'commit', '--no-edit'], root_dir)
    return cm_code === 0
  },
  porcelainHasChange = (raw_out, exclude_li) => {
    if (!raw_out) return false
    const exclude_set = new Set(exclude_li),
      entry_li = raw_out.split('\0')
    let skip_next = false
    for (let idx = 0; idx < entry_li.length; ++idx) {
      const entry = entry_li[idx]
      if (!entry) continue
      if (skip_next) {
        skip_next = false
        continue
      }
      const status_ch = entry[0],
        path = entry.slice(3)
      if (status_ch === 'R' || status_ch === 'C') skip_next = true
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
      for (let idx = 0; idx < unmerged_li.length; ++idx) {
        const rel = unmerged_li[idx],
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
      if (exclude_li.length > 0) {
        await cmdRun(['git', 'reset', '-q', 'HEAD', '--', ...exclude_li], dir)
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
    const branch = branchName(slug)
    if (await branchHasUnmergedCommit(root_dir, branch)) {
      throw [
        ERR_BAD_ARG,
        'branch ' +
          branch +
          ' has unmerged commits; merge or purge it before recreating'
      ]
    }
    await mkdir(wt_base, { recursive: true })
    const wt_dir = wtDir(slug, wt_base),
      [code, out] = await cmdRun(
        ['git', 'worktree', 'add', '-B', branch, wt_dir, 'HEAD'],
        root_dir
      )
    if (code !== 0) {
      throw [ERR_BAD_ARG, 'worktree add failed: ' + out]
    }
    await wtPrivateExcludeEnsure(wt_dir)
    const linked_li = []
    if (
      await targetCopyOnWrite(join(root_dir, 'target'), join(wt_dir, 'target'))
    ) {
      linked_li.push('target')
    }
    for (let idx = 0; idx < LINK_REL_LI.length; ++idx) {
      const rel = LINK_REL_LI[idx],
        src = join(root_dir, rel),
        dst = join(wt_dir, rel)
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
      return { ok: true, slug, merged: false, conflict_li: [], err_out: '' }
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
        conflict_li: save_res.conflict_li,
        err_out: ''
      }
    }
    const [cnt_code, cnt_out] = await cmdRun(
      ['git', 'rev-list', '--count', 'HEAD..' + branch],
      root_dir
    )
    if (cnt_code === 0 && Number.parseInt(cnt_out.trim(), 10) === 0) {
      await wtRemove(slug, root_dir, wt_base)
      return { ok: true, slug, merged: false, conflict_li: [], err_out: '' }
    }
    const [m_code, m_out] = await cmdRun(
      ['git', 'merge', '--no-ff', branch, '-m', merge_msg],
      root_dir
    )
    if (m_code !== 0) {
      const conflict_li = await conflictPathList(root_dir)
      if (
        conflict_li.length === 1 &&
        conflict_li[0] === 'Cargo.lock' &&
        (await cargoLockAutoResolve(root_dir))
      ) {
        await wtRemove(slug, root_dir, wt_base)
        return { ok: true, slug, merged: true, conflict_li: [], err_out: '' }
      }
      return { ok: false, slug, merged: false, conflict_li, err_out: m_out }
    }
    await wtRemove(slug, root_dir, wt_base)
    return { ok: true, slug, merged: true, conflict_li: [], err_out: '' }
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
    for (let idx = 0; idx < wt_li.length; ++idx) {
      console.log('  - ' + join(WT_BASE, wt_li[idx]))
    }
    process.exit(0)
  }
  const arg_li = raw_li.slice(1)
  if (arg_li.length === 0) {
    console.error(USAGE)
    process.exit(1)
  }
  if (cmd === 'create') {
    for (let idx = 0; idx < arg_li.length; ++idx) {
      const query = arg_li[idx],
        found = await issueFindIn(query, [ING_DIR, TODO_DIR, DONE_DIR]).catch(
          () => null
        ),
        slug = found ? found[0] : query,
        res = await wtCreate(slug)
      console.log('created: ' + res.wt_dir + ' (' + res.branch + ')')
    }
    process.exit(0)
  }
  if (cmd === 'merge') {
    let any_merged = false
    for (let idx = 0; idx < arg_li.length; ++idx) {
      const [slug, dev_msg, merge_msg] = await metaMsgResolve(
          arg_li[idx],
          ROOT
        ),
        res = await wtMerge(slug, dev_msg, merge_msg)
      if (!res.ok) {
        console.error(
          'merge conflict on ' +
            res.slug +
            ': ' +
            (res.conflict_li.length > 0
              ? res.conflict_li.join(', ')
              : res.err_out)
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
    for (let idx = 0; idx < arg_li.length; ++idx) {
      const removed = await wtRemove(arg_li[idx])
      console.log('cleaned: ' + removed)
    }
    process.exit(0)
  }
  if (cmd === 'purge') {
    for (let idx = 0; idx < arg_li.length; ++idx) {
      const deleted = await wtPurge(arg_li[idx])
      console.log(
        'purged: ' + arg_li[idx] + ' branch_deleted=' + String(deleted)
      )
    }
    process.exit(0)
  }
  console.error(USAGE)
  process.exit(1)
}
