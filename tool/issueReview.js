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
  for (let i = 0; i < id_li.length; ++i) {
    const [slug, src_path] = await issueFind(id_li[i], done_dir)
    if (!target_li.some((item) => item[1] === src_path)) {
      target_li.push([slug, src_path])
    }
  }
  const moved_li = []
  for (let i = 0; i < target_li.length; ++i) {
    const [slug, src_path] = target_li[i],
      dest_path = await issueMove(src_path, done_dir, reviewed_dir),
      purged = await wtPurge(slug, root_dir, wt_base)
    moved_li.push([slug, dest_path, purged])
  }
  if (do_commit && repoGitExists(root_dir)) {
    const batch = target_li.map(([s]) => issueIdFromSlug(s)).join('+')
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
  const raw_li = Bun.argv.slice(2),
    no_commit = raw_li.includes('--no-commit'),
    id_li = raw_li.filter((arg) => arg !== '--no-commit')
  if (id_li.length === 0 || id_li.includes('--help') || id_li.includes('-h')) {
    console.log(USAGE)
    process.exit(0)
  }
  const moved_li = await issueReview(
    id_li,
    DONE_DIR,
    REVIEWED_DIR,
    ROOT,
    WT_BASE,
    !no_commit
  )
  for (let i = 0; i < moved_li.length; ++i) {
    const [slug, dest_path, purged] = moved_li[i]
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
