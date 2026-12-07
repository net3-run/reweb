import { existsSync } from 'node:fs'
import { mkdir, readdir, rename } from 'node:fs/promises'
import {
  basename,
  dirname,
  isAbsolute,
  join,
  relative,
  resolve
} from 'node:path'
import read from '@1-/read'
import write from '@3-/write'
import { ROOT } from './lib/repo.js'

const SKIP_FILE_SET = new Set(['README.md', '00_index.md']),
  MD_EXT = '.md',
  FIX_RE = /(?:^|[_-])(?:r\d+|fix)(?:[_-]|$)|修复|修订/i,
  ISSUE_STATE_LI = ['todo', 'ing', 'done', 'reviewed'],
  ARCHIVED_MARK = '（**已归档**）',
  slugFromName = (name) =>
    name.endsWith(MD_EXT) ? name.slice(0, -MD_EXT.length) : name,
  fieldRead = (line_li, prefix) => {
    const hit = line_li.find((line) => line.startsWith(prefix))
    return hit ? hit.slice(prefix.length).trim() : ''
  },
  delimMatch = (base, query) =>
    base.startsWith(query + '_') ||
    base.startsWith(query + '-') ||
    base === query + MD_EXT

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
  ERR_ISSUE_REF_BAD = 8,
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
    for (let idx = 0; idx < entry_li.length; ++idx) {
      const entry = entry_li[idx]
      if (entry.isFile()) {
        if (entry.name.endsWith(MD_EXT) && !SKIP_FILE_SET.has(entry.name)) {
          out_li.push(entry.name)
        }
      } else if (entry.isDirectory()) {
        const sub_li = await readdir(join(dir, entry.name), {
          withFileTypes: true
        })
        for (let sub_idx = 0; sub_idx < sub_li.length; ++sub_idx) {
          const sub = sub_li[sub_idx]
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
    const direct_path = resolve(isAbsolute(clean) ? clean : join(ROOT, clean)),
      resolved_dir = resolve(dir)
    if (clean.endsWith(MD_EXT) && existsSync(direct_path)) {
      const rel = relative(resolved_dir, direct_path)
      if (rel && !rel.startsWith('..') && !isAbsolute(rel)) {
        return [slugFromName(basename(direct_path)), direct_path, rel]
      }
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
    for (let idx = 0; idx < dir_li.length; ++idx) {
      const dir = dir_li[idx]
      try {
        const [slug, abs_path, rel_path] = await issueFind(query, dir)
        return [slug, abs_path, rel_path, dir]
      } catch (err) {
        if (!Array.isArray(err) || err[0] !== ERR_ISSUE_MISSING) throw err
      }
    }
    throw [ERR_ISSUE_MISSING, query, dir_li.join(',')]
  },
  // Phase READMEs link cards by file name, also across phases ("downstream"
  // lists). Keep every such link pointing at the state directory the card
  // currently lives in.
  readmeLinkRetarget = async (slug, rel, old_root, new_root) => {
    const todo_dir = join(old_root, '..', 'todo'),
      entry_li = await readdir(todo_dir, { withFileTypes: true }).catch(
        () => []
      ),
      readme_li = [join(todo_dir, 'README.md')].concat(
        entry_li
          .filter((entry) => entry.isDirectory())
          .map((entry) => join(todo_dir, entry.name, 'README.md'))
      ),
      dest_path = join(new_root, rel),
      is_archived = basename(new_root) === 'reviewed'
    let is_hit = false
    for (let idx = 0; idx < readme_li.length; ++idx) {
      const readme_path = readme_li[idx]
      if (!existsSync(readme_path)) continue
      const text = await read(readme_path),
        link_re = new RegExp(
          '\\[([^\\]]*)\\]\\([^)]*?' + slug + '\\.md\\)',
          'g'
        ),
        target = relative(dirname(readme_path), dest_path)
      let readme_hit = false
      const line_li = text.split('\n').map((line) => {
        let line_hit = false
        const out = line.replace(link_re, (whole, label) => {
          line_hit = true
          const shown = label.endsWith(MD_EXT) ? target : label
          return '[' + shown + '](' + target + ')'
        })
        if (!line_hit) return line
        readme_hit = true
        return is_archived && !out.includes(ARCHIVED_MARK)
          ? out + ARCHIVED_MARK
          : out
      })
      if (!readme_hit) continue
      is_hit = true
      write(readme_path, line_li.join('\n'))
    }
    return is_hit
  },
  issueMove = async (src_path, from_root, to_root) => {
    const rel = relative(from_root, src_path),
      dest_rel = rel.startsWith('..') ? basename(src_path) : rel,
      dest_path = join(to_root, dest_rel)
    if (existsSync(dest_path)) {
      throw [ERR_BAD_ARG, 'destination already exists: ' + dest_path]
    }
    await mkdir(join(dest_path, '..'), { recursive: true })
    await rename(src_path, dest_path)
    if (
      dest_rel === rel &&
      ISSUE_STATE_LI.includes(basename(from_root)) &&
      ISSUE_STATE_LI.includes(basename(to_root))
    ) {
      await readmeLinkRetarget(
        slugFromName(basename(src_path)),
        rel,
        from_root,
        to_root
      )
    }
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
