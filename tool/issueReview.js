#!/usr/bin/env -S bun
import {
  DONE_DIR,
  ERR_BAD_ARG,
  REVIEWED_DIR,
  bilingualCommitMsg,
  issueFind,
  issueIdFromSlug,
  issueMove
} from './issueState.js'
import { repoAutoSave, wtPurge } from './issueWt.js'
import { codegraphSync } from './lib/codegraphSync.js'
import { ROOT, WT_BASE, repoGitExists } from './lib/repo.js'

const USAGE = 'usage: ./tool/issueReview.js <done_id...> [--no-commit]'

export const issueReview = async (
  id_li,
  done_dir = DONE_DIR,
  reviewed_dir = REVIEWED_DIR,
  root_dir = ROOT,
  wt_base = WT_BASE,
  do_commit = true
) => {
  if (id_li.length === 0) throw [ERR_BAD_ARG, USAGE]
  const target_li = []
  for (let idx = 0; idx < id_li.length; ++idx) {
    const [slug, src_path] = await issueFind(id_li[idx], done_dir)
    if (!target_li.some((item) => item[1] === src_path)) {
      target_li.push([slug, src_path])
    }
  }
  const moved_li = []
  for (let idx = 0; idx < target_li.length; ++idx) {
    const [slug, src_path] = target_li[idx],
      dest_path = await issueMove(src_path, done_dir, reviewed_dir),
      purged = await wtPurge(slug, root_dir, wt_base)
    moved_li.push([slug, dest_path, purged])
  }
  if (do_commit && repoGitExists(root_dir)) {
    const batch = target_li.map(([slug]) => issueIdFromSlug(slug)).join('+')
    await repoAutoSave(
      root_dir,
      bilingualCommitMsg(
        'chore',
        '归档',
        batch,
        'archive reviewed issue ' + batch,
        '审查通过归档 ' + batch
      )
    )
    await codegraphSync(root_dir)
  }
  return moved_li
}

if (import.meta.main) {
  const raw_li = Bun.argv.slice(2)
  if (raw_li.includes('--help') || raw_li.includes('-h')) {
    console.log(USAGE)
    process.exit(0)
  }
  let no_commit = false
  const id_li = []
  for (let idx = 0; idx < raw_li.length; ++idx) {
    const arg = raw_li[idx]
    if (arg === '--no-commit') no_commit = true
    else if (arg.startsWith('-')) {
      console.error('unknown option: ' + arg)
      console.error(USAGE)
      process.exit(1)
    } else {
      id_li.push(arg)
    }
  }
  if (id_li.length === 0) {
    console.error(USAGE)
    process.exit(1)
  }
  const moved_li = await issueReview(
    id_li,
    DONE_DIR,
    REVIEWED_DIR,
    ROOT,
    WT_BASE,
    !no_commit
  ).catch((err) => {
    console.error(Array.isArray(err) ? err.join(' ') : String(err))
    process.exit(1)
  })
  for (let idx = 0; idx < moved_li.length; ++idx) {
    const [slug, dest_path, purged] = moved_li[idx]
    console.log(
      'reviewed: ' +
        slug +
        ' -> ' +
        dest_path +
        ' [branch_purged=' +
        String(purged) +
        ']'
    )
  }
}
