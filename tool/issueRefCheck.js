#!/usr/bin/env -S bun
import { existsSync } from 'node:fs'
import { readdir, readFile, stat } from 'node:fs/promises'
import { dirname, join, relative, resolve } from 'node:path'
import read from '@1-/read'
import { TODO_DIR } from './issueState.js'
import { ROOT } from './lib/repo.js'

const USAGE =
    'usage: ./tool/issueRefCheck.js [-s|--strict] [-v|--verbose] [issue_dir_or_file...]',
  MD_EXT = '.md',
  LOCAL_PREFIX = './',
  NO_MD = '<no markdown found>',
  PATH_TOKEN_RE = /`((?:\.\.\/git\/|\.\/)[^`\s]*)`/g,
  // A reference may pin a source location: `../git/v8/src/a.cc:12` or `:12-30`.
  LINE_SUFFIX_RE = /:(\d+)(?:-\d+)?$/,
  BRACE_RE = /\{([^{}]+)\}/,
  LINK_RE = /\]\(([^)\s]+)\)/g,
  URL_PREFIX_RE = /^[a-z][a-z0-9+.-]*:/i,
  isGlob = (path) => path.includes('*') || path.includes('<'),
  // Reference paths in backticks are relative to the repository root, so
  // `./crate/x` and `../git/v8/src/y` share one base directory.
  refOfLine = (line) => {
    const out_li = []
    for (const [, token] of line.matchAll(PATH_TOKEN_RE)) {
      if (isGlob(token)) continue
      const hit = token.match(LINE_SUFFIX_RE),
        path = hit ? token.slice(0, hit.index) : token,
        ref_line = hit ? Number(hit[1]) : 0
      braceExpand(path).forEach((item) => out_li.push([item, ref_line]))
    }
    return out_li
  },
  // The last line of a file has no terminator, so a trailing newline does not
  // open a new one.
  lineTotal = (text) =>
    text === '' ? 0 : text.split('\n').length - (text.endsWith('\n') ? 1 : 0),
  // Markdown link targets are relative to the file that holds the link.
  linkOfLine = (line) => {
    const out_li = []
    for (const [, target] of line.matchAll(LINK_RE)) {
      const dest = target.split('#')[0]
      if (dest && !URL_PREFIX_RE.test(dest) && !isGlob(dest)) out_li.push(dest)
    }
    return out_li
  },
  // Sorted so that the report is stable across platforms.
  mdList = async (path) => {
    const info = await stat(path).catch(() => null)
    if (!info) return []
    if (info.isFile()) return path.endsWith(MD_EXT) ? [path] : []
    const entry_li = await readdir(path, { withFileTypes: true }),
      out_li = []
    for (let idx = 0; idx < entry_li.length; ++idx) {
      const entry = entry_li[idx],
        entry_path = join(path, entry.name)
      if (entry.isDirectory()) {
        out_li.push(...(await mdList(entry_path)))
      } else if (entry.name.endsWith(MD_EXT)) {
        out_li.push(entry_path)
      }
    }
    return out_li.sort()
  }

export const braceExpand = (path) => {
    const hit = path.match(BRACE_RE)
    if (!hit) return [path]
    return hit[1]
      .split(',')
      .flatMap((part) => braceExpand(path.replace(hit[0], part.trim())))
  },
  // A missing `../git` reference or link is a broken pointer into a reference
  // checkout. A missing `./` path is usually a file the card is about to
  // create, so it is reported as pending and only fails in strict mode.
  scanRef = async (text, ref_dir, link_dir) => {
    const bad_li = [],
      pending_li = []
    let total = 0
    const check = async (line_no, path, base_dir, ref_line) => {
      ++total
      const abs_path = resolve(base_dir, path)
      if (!existsSync(abs_path)) {
        const sink_li = path.startsWith(LOCAL_PREFIX) ? pending_li : bad_li
        sink_li.push([line_no, path])
        return
      }
      // A pinned line must exist inside the referenced file.
      if (
        ref_line > 0 &&
        ref_line > lineTotal(await readFile(abs_path, 'utf8'))
      )
        bad_li.push([line_no, `${path}:${ref_line}`])
    }
    const line_li = text.split('\n')
    for (let idx = 0; idx < line_li.length; ++idx) {
      for (const [path, ref_line] of refOfLine(line_li[idx]))
        await check(idx + 1, path, ref_dir, ref_line)
      for (const path of linkOfLine(line_li[idx]))
        await check(idx + 1, path, link_dir, 0)
    }
    return { bad_li, pending_li, total }
  },
  issueRefCheck = async (target_li, root_dir = ROOT, is_strict = false) => {
    const bad_li = [],
      pending_li = []
    let file_total = 0,
      ref_total = 0
    for (let idx = 0; idx < target_li.length; ++idx) {
      const target = resolve(root_dir, target_li[idx]),
        md_li = await mdList(target)
      if (md_li.length === 0)
        bad_li.push([relative(root_dir, target), 0, NO_MD])
      for (let i = 0; i < md_li.length; ++i) {
        const md_path = md_li[i],
          rel_path = relative(root_dir, md_path),
          {
            bad_li: cur_li,
            pending_li: cur_pending_li,
            total
          } = await scanRef(await read(md_path), root_dir, dirname(md_path)),
          collect = (src_li, dest_li) =>
            src_li.forEach(([line_no, path]) =>
              dest_li.push([rel_path, line_no, path])
            )
        ++file_total
        ref_total += total
        collect(cur_li, bad_li)
        collect(cur_pending_li, is_strict ? bad_li : pending_li)
      }
    }
    return { bad_li, pending_li, file_total, ref_total }
  }

if (import.meta.main) {
  const arg_li = Bun.argv.slice(2)
  if (arg_li.includes('--help') || arg_li.includes('-h')) {
    console.log(USAGE)
    process.exit(0)
  }
  let is_strict = false,
    is_verbose = false
  const target_li = []
  arg_li.forEach((arg) => {
    if (arg === '-s' || arg === '--strict') is_strict = true
    else if (arg === '-v' || arg === '--verbose') is_verbose = true
    else if (arg.startsWith('-')) {
      console.error('unknown option: ' + arg)
      console.error(USAGE)
      process.exit(1)
    } else target_li.push(arg)
  })
  const { bad_li, pending_li, file_total, ref_total } = await issueRefCheck(
    target_li.length > 0 ? target_li : [TODO_DIR],
    ROOT,
    is_strict
  )
  const line = ([md_path, line_no, path]) => `${md_path}:${line_no} ${path}`
  bad_li.forEach((item) =>
    console.log(
      (LINE_SUFFIX_RE.test(item[2]) ? '✗ line out of range ' : '✗ missing ') +
        line(item)
    )
  )
  if (is_verbose) {
    pending_li.forEach((item) => console.log('… pending ' + line(item)))
  }
  console.log(
    `ref: ${ref_total} in ${file_total} files, missing ${bad_li.length}, pending ${pending_li.length}`
  )
  process.exit(bad_li.length > 0 ? 1 : 0)
}
