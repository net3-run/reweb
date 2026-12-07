#!/usr/bin/env -S bun
import { existsSync } from 'node:fs'
import { dirname, join } from 'node:path'
import read from '@1-/read'
import write from '@3-/write'
import cmdRun from './lib/cmdRun.js'
import { LOG_DIR, ROOT } from './lib/repo.js'
import nowStamp from './lib/stamp.js'

const MAX_RS_LINE = 800,
  ALLOW_RE = /^\s*#!?\[allow\(/,
  PKG_NAME_RE = /^\s*name\s*=\s*["']([^"']+)["']/m,
  ESCALATE_PREFIX_LI = ['Cargo.toml', 'clippy.toml', 'crate/rejs_core/'],
  FEATURE_PREFIX_LI = [
    'rejs/',
    'crate/rejs_capi/',
    'crate/rejs_jit/',
    'crate/rejs_opt/',
    'crate/rejs_wasm/',
    'crate/rejs_temporal/',
    'crate/rejs_intl/',
    'crate/rejs_snapshot/',
    'crate/rejs_macro/'
  ],
  optMapFrom = (opt_li) => new Map(opt_li),
  lineSplit = (text) =>
    String(text ?? '')
      .split(/\r?\n/)
      .map((line) => line.trim())
      .filter(Boolean),
  trackedExtFileList = async (repo_dir, glob_pattern) => {
    if (!existsSync(join(repo_dir, '.git'))) return []
    const seen = new Set(),
      [t_code, t_out] = await cmdRun(
        ['git', 'ls-files', '--', glob_pattern],
        repo_dir
      )
    if (t_code === 0) {
      for (const rel of lineSplit(t_out)) seen.add(rel)
    }
    const [u_code, u_out] = await cmdRun(
      ['git', 'ls-files', '--others', '--exclude-standard', '--', glob_pattern],
      repo_dir
    )
    if (u_code === 0) {
      for (const rel of lineSplit(u_out)) seen.add(rel)
    }
    return [...seen].sort()
  },
  changedFileList = async (repo_dir, base_ref = '') => {
    if (!existsSync(join(repo_dir, '.git'))) return []
    const seen = new Set(),
      pushOut = (out) => {
        const line_li = lineSplit(out)
        for (let idx = 0; idx < line_li.length; ++idx) seen.add(line_li[idx])
      }
    if (base_ref && base_ref !== 'HEAD') {
      const [c1, o1] = await cmdRun(
        ['git', 'diff', '--name-only', base_ref + '..HEAD'],
        repo_dir
      )
      if (c1 === 0) pushOut(o1)
    }
    const [c2, o2] = await cmdRun(
      ['git', 'diff', '--name-only', 'HEAD'],
      repo_dir
    )
    if (c2 === 0) pushOut(o2)
    const [c3, o3] = await cmdRun(
      ['git', 'ls-files', '--others', '--exclude-standard'],
      repo_dir
    )
    if (c3 === 0) pushOut(o3)
    return [...seen].sort()
  },
  pkgNameRead = async (cargo_path) => {
    const text = await read(cargo_path),
      idx = text.indexOf('[package]')
    if (idx === -1) return ''
    const hit = PKG_NAME_RE.exec(text.slice(idx))
    return hit ? hit[1] : ''
  },
  cratePkgForFile = async (root_dir, rel_file) => {
    let dir = dirname(join(root_dir, rel_file))
    while (dir.startsWith(root_dir) && dir !== root_dir) {
      const cargo_path = join(dir, 'Cargo.toml')
      if (existsSync(cargo_path)) return pkgNameRead(cargo_path)
      const next = dirname(dir)
      if (next === dir) break
      dir = next
    }
    return ''
  },
  affectedPlan = async (root_dir, base_ref = '') => {
    const file_li = await changedFileList(root_dir, base_ref),
      need_feature = file_li.some(
        (file) =>
          file === 'Cargo.toml' ||
          FEATURE_PREFIX_LI.some((prefix) => file.startsWith(prefix))
      ),
      pkg_set = new Set()
    let escalate_ws =
      file_li.length === 0 ||
      file_li.some((file) =>
        ESCALATE_PREFIX_LI.some((prefix) => file.startsWith(prefix))
      )
    for (let idx = 0; idx < file_li.length; ++idx) {
      const rel = file_li[idx]
      if (!rel.endsWith('.rs') && !rel.endsWith('Cargo.toml')) continue
      const pkg = await cratePkgForFile(root_dir, rel)
      if (pkg) pkg_set.add(pkg)
      else escalate_ws = true
    }
    const pkg_li = [...pkg_set].sort()
    if (pkg_li.length === 0 || pkg_li.length > 4) escalate_ws = true
    return { file_li, pkg_li, escalate_ws, need_feature }
  },
  diffAllowCollect = async (repo_dir, diff_arg_li, seen, hit_li) => {
    const [diff_code, diff_out] = await cmdRun(diff_arg_li, repo_dir)
    if (diff_code !== 0) return
    let cur_file = ''
    const line_li = diff_out.split(/\r?\n/)
    for (let idx = 0; idx < line_li.length; ++idx) {
      const line = line_li[idx]
      if (line.startsWith('+++ b/')) {
        cur_file = line.slice(6)
      } else if (
        line.startsWith('+') &&
        !line.startsWith('+++') &&
        ALLOW_RE.test(line.slice(1))
      ) {
        const entry = cur_file + ': ' + line.slice(1).trim()
        if (!seen.has(entry)) {
          seen.add(entry)
          hit_li.push(entry)
        }
      }
    }
  },
  fileAllowCollect = async (repo_dir, rel_li, seen, hit_li) => {
    for (let idx = 0; idx < rel_li.length; ++idx) {
      const rel = rel_li[idx],
        abs = join(repo_dir, rel)
      if (!existsSync(abs)) continue
      const text = await read(abs),
        line_li = text.split(/\r?\n/)
      for (let line_idx = 0; line_idx < line_li.length; ++line_idx) {
        if (ALLOW_RE.test(line_li[line_idx])) {
          const entry =
            rel + ':' + String(line_idx + 1) + ': ' + line_li[line_idx].trim()
          if (!seen.has(entry)) {
            seen.add(entry)
            hit_li.push(entry)
          }
        }
      }
    }
  },
  longRsScan = async (repo_dir, file_li) => {
    const bad_li = []
    for (let idx = 0; idx < file_li.length; ++idx) {
      const rel = file_li[idx]
      if (!rel.endsWith('.rs')) continue
      const abs = join(repo_dir, rel)
      if (!existsSync(abs)) continue
      const cnt = (await read(abs)).split(/\r?\n/).length
      if (cnt > MAX_RS_LINE) {
        bad_li.push(
          rel + ' (' + String(cnt) + ' > ' + String(MAX_RS_LINE) + ')'
        )
      }
    }
    return bad_li
  },
  pkgHasFeatureBlock = async (cargo_path) => {
    if (!existsSync(cargo_path)) return false
    const text = await read(cargo_path),
      feat_idx = text.indexOf('[features]')
    if (feat_idx === -1) return false
    const rest = text.slice(feat_idx + 10),
      next_sec = rest.search(/^\[/m),
      block = next_sec === -1 ? rest : rest.slice(0, next_sec)
    for (const raw of block.split(/\r?\n/)) {
      const eq = raw.indexOf('=')
      if (eq === -1) continue
      const name = raw.slice(0, eq).trim()
      if (name && name !== 'default' && !name.startsWith('#')) return true
    }
    return false
  },
  gateFail = (gate_id, passed_li, log) => ({
    ok: false,
    failed_gate: gate_id,
    passed_li,
    log
  })

export const GATE_FMT = 1,
  GATE_CLIPPY = 2,
  GATE_FEATURE = 3,
  GATE_TEST = 4,
  OPT_FAST = 1,
  OPT_FULL = 2,
  OPT_BASE_REF = 3,
  gateLogWrite = (log_text, prefix = 'gate', log_dir = LOG_DIR) => {
    const log_path = join(log_dir, prefix + '-' + nowStamp() + '.log')
    write(log_path, String(log_text ?? ''))
    return log_path
  },
  allowScan = async (repo_dir, base_ref = 'HEAD', full = false) => {
    const seen = new Set(),
      hit_li = []
    if (full) {
      const all_rs_li = await trackedExtFileList(repo_dir, '*.rs')
      await fileAllowCollect(repo_dir, all_rs_li, seen, hit_li)
      return hit_li
    }
    if (base_ref && base_ref !== 'HEAD') {
      await diffAllowCollect(
        repo_dir,
        ['git', 'diff', '-U0', base_ref + '..HEAD', '--', '*.rs'],
        seen,
        hit_li
      )
    }
    await diffAllowCollect(
      repo_dir,
      ['git', 'diff', '-U0', 'HEAD', '--', '*.rs'],
      seen,
      hit_li
    )
    const [ls_code, ls_out] = await cmdRun(
      ['git', 'ls-files', '--others', '--exclude-standard', '--', '*.rs'],
      repo_dir
    )
    if (ls_code === 0) {
      await fileAllowCollect(repo_dir, lineSplit(ls_out), seen, hit_li)
    }
    return hit_li
  },
  issueGateRun = async (opt_li = [], root_dir = ROOT) => {
    const opt_map = optMapFrom(opt_li),
      fast = opt_map.get(OPT_FAST) === true,
      full = opt_map.get(OPT_FULL) === true,
      base_ref = String(opt_map.get(OPT_BASE_REF) ?? '').trim(),
      plan = full
        ? { file_li: [], pkg_li: [], escalate_ws: true, need_feature: true }
        : await affectedPlan(root_dir, base_ref),
      passed_li = [],
      log_li = []

    const [fmt_code, fmt_out] = await cmdRun(
      ['cargo', '+nightly', 'fmt', '--all', '--', '--check'],
      root_dir
    )
    log_li.push('=== Gate 1: cargo fmt ===\n' + fmt_out)
    if (fmt_code !== 0) return gateFail(GATE_FMT, passed_li, log_li.join('\n'))

    const js_cand_li = full
        ? await trackedExtFileList(root_dir, '*.js')
        : plan.file_li.filter((rel) => rel.endsWith('.js')),
      js_li = js_cand_li.filter((rel) => existsSync(join(root_dir, rel)))
    if (js_li.length > 0) {
      const [lint_code, lint_out] = await cmdRun(['oxlint', ...js_li], root_dir)
      log_li.push('=== Gate 1: oxlint (' + js_li.length + ') ===\n' + lint_out)
      if (lint_code !== 0) {
        return gateFail(GATE_FMT, passed_li, log_li.join('\n'))
      }
    }
    passed_li.push(GATE_FMT)

    const allow_li = await allowScan(root_dir, base_ref || 'HEAD', full)
    if (allow_li.length > 0) {
      log_li.push('=== Gate 2: forbidden #[allow] ===\n' + allow_li.join('\n'))
      return gateFail(GATE_CLIPPY, passed_li, log_li.join('\n'))
    }
    const rs_scan_li = full
        ? await trackedExtFileList(root_dir, '*.rs')
        : plan.file_li,
      long_li = await longRsScan(root_dir, rs_scan_li)
    if (long_li.length > 0) {
      log_li.push(
        '=== Gate 2: file > ' +
          String(MAX_RS_LINE) +
          ' lines ===\n' +
          long_li.join('\n')
      )
      return gateFail(GATE_CLIPPY, passed_li, log_li.join('\n'))
    }
    const pkg_arg_li =
        full || plan.escalate_ws
          ? ['--workspace']
          : plan.pkg_li.flatMap((pkg) => ['-p', pkg]),
      [clip_code, clip_out] = await cmdRun(
        [
          'cargo',
          '+nightly',
          'clippy',
          '-q',
          ...pkg_arg_li,
          '--tests',
          '--all-targets',
          '--all-features',
          '--',
          '-D',
          'warnings',
          '-W',
          'clippy::absolute_paths'
        ],
        root_dir
      )
    log_li.push(
      '=== Gate 2: clippy (' +
        (full || plan.escalate_ws ? 'workspace' : plan.pkg_li.join(', ')) +
        ') ===\n' +
        clip_out
    )
    if (clip_code !== 0) {
      return gateFail(GATE_CLIPPY, passed_li, log_li.join('\n'))
    }
    passed_li.push(GATE_CLIPPY)

    if (!fast && (full || plan.need_feature)) {
      const target_pkg_li = [
        ['rejs', join(root_dir, 'rejs/Cargo.toml')],
        ['rejs_capi', join(root_dir, 'crate/rejs_capi/Cargo.toml')]
      ]
      for (let idx = 0; idx < target_pkg_li.length; ++idx) {
        const [pkg_name, cargo_path] = target_pkg_li[idx]
        if (!(await pkgHasFeatureBlock(cargo_path))) continue
        const [no_code, no_out] = await cmdRun(
          [
            'cargo',
            '+nightly',
            'check',
            '-p',
            pkg_name,
            '--no-default-features'
          ],
          root_dir
        )
        log_li.push(
          '=== Gate 3: ' + pkg_name + ' --no-default-features ===\n' + no_out
        )
        if (no_code !== 0) {
          return gateFail(GATE_FEATURE, passed_li, log_li.join('\n'))
        }
        const [all_code, all_out] = await cmdRun(
          ['cargo', '+nightly', 'check', '-p', pkg_name, '--all-features'],
          root_dir
        )
        log_li.push(
          '=== Gate 3: ' + pkg_name + ' --all-features ===\n' + all_out
        )
        if (all_code !== 0) {
          return gateFail(GATE_FEATURE, passed_li, log_li.join('\n'))
        }
      }
      passed_li.push(GATE_FEATURE)
    }

    if (full || plan.escalate_ws) {
      const [test_code, test_out] = await cmdRun(['./test.sh'], root_dir)
      log_li.push('=== Gate 4: ./test.sh ===\n' + test_out)
      if (test_code !== 0) {
        return gateFail(GATE_TEST, passed_li, log_li.join('\n'))
      }
    } else {
      const test_pkg_li = plan.pkg_li.flatMap((pkg) => ['-p', pkg]),
        [test_code, test_out] = await cmdRun(
          [
            'cargo',
            'nextest',
            'run',
            ...test_pkg_li,
            '--failure-output',
            'immediate',
            '--status-level',
            'slow',
            '--final-status-level',
            'slow',
            '--show-progress=none'
          ],
          root_dir
        )
      log_li.push(
        '=== Gate 4: nextest (' + plan.pkg_li.join(', ') + ') ===\n' + test_out
      )
      if (test_code !== 0) {
        return gateFail(GATE_TEST, passed_li, log_li.join('\n'))
      }
    }
    passed_li.push(GATE_TEST)

    return { ok: true, failed_gate: 0, passed_li, log: log_li.join('\n') }
  }

if (import.meta.main) {
  const raw_li = Bun.argv.slice(2),
    opt_li = []
  for (let idx = 0; idx < raw_li.length; ++idx) {
    const arg = raw_li[idx]
    if (arg === '--full') opt_li.push([OPT_FULL, true])
    else if (arg === '--fast') opt_li.push([OPT_FAST, true])
    else if (arg === '--base' && idx + 1 < raw_li.length) {
      opt_li.push([OPT_BASE_REF, raw_li[++idx]])
    } else if (arg === '--help' || arg === '-h') {
      console.log('usage: ./tool/issueGate.js [--full] [--fast] [--base <ref>]')
      process.exit(0)
    }
  }
  const res = await issueGateRun(opt_li, ROOT)
  console.log(res.log)
  process.exit(res.ok ? 0 : 1)
}
