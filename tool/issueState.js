import { existsSync } from 'node:fs'
import { mkdir, readdir, rename } from 'node:fs/promises'
import { basename, isAbsolute, join, relative } from 'node:path'
import read from '@1-/read'
import write from '@3-/write'
import { ROOT } from './lib/repo.js'

const SKIP_FILE_SET = new Set(['README.md', '00_index.md']),
  MD_EXT = '.md',
  FIX_RE = /(?:^|[_-])(?:r\d+|fix)(?:[_-]|$)|修复|修订/i,
  slugFromName = (name) =>
    name.endsWith(MD_EXT) ? name.slice(0, -MD_EXT.length) : name,
  fieldRead = (line_li, prefix) => {
    const hit = line_li.find((line) => line.startsWith(prefix))
    return hit ? hit.slice(prefix.length).trim() : ''
  },
  delimMatch = (base, q) =>
    base.startsWith(q + '_') || base.startsWith(q + '-') || base === q + MD_EXT

export const ISSUE_DIR = join(ROOT, 'issue'),
  TODO_DIR = join(ISSUE_DIR, 'todo'),
  ING_DIR = join(ISSUE_DIR, 'ing'),
  DONE_DIR = join(ISSUE_DIR, 'done'),
  REVIEWED_DIR = join(ISSUE_DIR, 'reviewed'),
  ERR_BAD_ARG = 1,
  ERR_ISSUE_MISSING = 2,
  ERR_ISSUE_AMBIGUOUS = 3,
  ERR_CLAUDE_FAIL = 4,
  ERR_GATE_FAIL = 5,
  ERR_MERGE_CONFLICT = 6,
  ERR_ISSUE_CLAIMED = 7,
  issueIdFromSlug = (slug) => slug.split(/[_-]/)[0] || slug,
  bilingualCommitMsg = (
    en_type,
    zh_type,
    scope,
    en_summary,
    zh_summary = en_summary
  ) => {
    const scope_part = scope ? '(' + scope + ')' : ''
    return (
      en_type +
      scope_part +
      ': ' +
      en_summary +
      '\n\n' +
      zh_type +
      scope_part +
      ': ' +
      zh_summary
    )
  },
  issueCommitMsg = (slug, meta = {}, kind = 'dev') => {
    const clean_title =
        String(meta.title || slug)
          .replace(/^#?\s*\d+(?:r\d+)?\s+/, '')
          .trim() || slug,
      id = issueIdFromSlug(slug)
    if (kind === 'merge') {
      return bilingualCommitMsg('merge', '合并', id, clean_title)
    }
    const is_fix = FIX_RE.test(slug + ' ' + clean_title)
    return is_fix
      ? bilingualCommitMsg('fix', '修复', id, clean_title)
      : bilingualCommitMsg('feat', '新增', id, clean_title)
  },
  issueList = async (dir) => {
    if (!existsSync(dir)) return []
    const entry_li = await readdir(dir, { withFileTypes: true }),
      out_li = []
    for (let i = 0; i < entry_li.length; ++i) {
      const entry = entry_li[i]
      if (entry.isFile()) {
        if (entry.name.endsWith(MD_EXT) && !SKIP_FILE_SET.has(entry.name)) {
          out_li.push(entry.name)
        }
      } else if (entry.isDirectory()) {
        const sub_li = await readdir(join(dir, entry.name), {
          withFileTypes: true
        })
        for (let j = 0; j < sub_li.length; ++j) {
          const sub = sub_li[j]
          if (
            sub.isFile() &&
            sub.name.endsWith(MD_EXT) &&
            !SKIP_FILE_SET.has(sub.name)
          ) {
            out_li.push(join(entry.name, sub.name))
          }
        }
      }
    }
    return out_li.sort()
  },
  issueFind = async (query, dir = TODO_DIR) => {
    const clean = String(query ?? '').trim()
    if (!clean) throw [ERR_BAD_ARG, 'empty issue query']
    const direct_path = isAbsolute(clean) ? clean : join(ROOT, clean)
    if (clean.endsWith(MD_EXT) && existsSync(direct_path)) {
      const rel = relative(dir, direct_path)
      return [
        slugFromName(basename(direct_path)),
        direct_path,
        rel.startsWith('..') ? basename(direct_path) : rel
      ]
    }
    const rel_li = await issueList(dir),
      exact = rel_li.find((rel) => {
        const base = basename(rel)
        return (
          rel === clean ||
          rel === clean + MD_EXT ||
          base === clean ||
          base === clean + MD_EXT
        )
      })
    if (exact) {
      return [slugFromName(basename(exact)), join(dir, exact), exact]
    }
    const hit_li =
      [
        rel_li.filter((rel) => delimMatch(basename(rel), clean)),
        rel_li.filter((rel) => basename(rel).startsWith(clean)),
        rel_li.filter((rel) => rel.startsWith(clean))
      ].find((cand_li) => cand_li.length > 0) || []
    if (hit_li.length === 1) {
      const matched = hit_li[0]
      return [slugFromName(basename(matched)), join(dir, matched), matched]
    }
    if (hit_li.length > 1) throw [ERR_ISSUE_AMBIGUOUS, clean, hit_li]
    throw [ERR_ISSUE_MISSING, clean, dir]
  },
  issueFindIn = async (query, dir_li) => {
    for (let i = 0; i < dir_li.length; ++i) {
      const dir = dir_li[i],
        rel_li = await issueList(dir),
        clean = String(query ?? '').trim(),
        has_exact = rel_li.some((rel) => {
          const base = basename(rel)
          return (
            rel === clean ||
            rel === clean + MD_EXT ||
            base === clean ||
            base === clean + MD_EXT ||
            delimMatch(base, clean) ||
            base.startsWith(clean)
          )
        })
      if (has_exact) {
        const [slug, abs_path, rel_path] = await issueFind(clean, dir)
        return [slug, abs_path, rel_path, dir]
      }
    }
    throw [ERR_ISSUE_MISSING, query, dir_li.join(',')]
  },
  issueMove = async (src_path, from_root, to_root) => {
    const rel = relative(from_root, src_path),
      dest_rel = rel.startsWith('..') ? basename(src_path) : rel,
      dest_path = join(to_root, dest_rel)
    await mkdir(join(dest_path, '..'), { recursive: true })
    await rename(src_path, dest_path)
    return dest_path
  },
  issueMetaParse = (md_text) => {
    const line_li = String(md_text ?? '').split(/\r?\n/),
      head = line_li.find((line) => line.startsWith('# ')) ?? '',
      title = head.replace(/^#\s+/, '').trim(),
      pkg_text = fieldRead(line_li, '目标包:'),
      file_text = fieldRead(line_li, '目标文件:'),
      dep_text = fieldRead(line_li, '前置依赖:')
    return { title, pkg_text, file_text, dep_text }
  },
  issueReportAppend = async (issue_path, heading, line_li) => {
    const raw = (await read(issue_path)).replace(/\s+$/, ''),
      body = line_li.join('\n'),
      next = raw + '\n\n## ' + heading + '\n' + body + '\n'
    write(issue_path, next)
    return next
  }
