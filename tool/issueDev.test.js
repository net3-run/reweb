import { afterEach, expect, test } from 'bun:test'
import { existsSync } from 'node:fs'
import { lstat, mkdtemp, mkdir, rm } from 'node:fs/promises'
import { join } from 'node:path'
import read from '@1-/read'
import write from '@3-/write'
import { argParse, issueDevRun } from './issueDev.js'
import { allowScan } from './issueGate.js'
import { issuePromptBuild } from './issuePrompt.js'
import { issueReview } from './issueReview.js'
import {
  ERR_ISSUE_MISSING,
  ERR_ISSUE_REF_BAD,
  issueFind,
  issueList,
  issueMove
} from './issueState.js'
import { branchName, wtCommit, wtCreate, wtDir, wtMerge } from './issueWt.js'
import cmdRun from './lib/cmdRun.js'

const tmp_li = [],
  gitExec = async (dir, arg_li) => {
    const [code, out] = await cmdRun(['git', ...arg_li], dir)
    if (code !== 0) throw new Error('git failed: ' + out)
    return out
  },
  setupTempRepo = async () => {
    const base = await mkdtemp('/tmp/reweb-tool-test-'),
      repo = join(base, 'repo'),
      wt_base = join(base, 'wt')
    tmp_li.push(base)
    await mkdir(join(repo, 'issue/todo/01_phase'), { recursive: true })
    await mkdir(join(repo, 'issue/ing'), { recursive: true })
    await mkdir(join(repo, 'issue/done'), { recursive: true })
    await mkdir(join(repo, 'issue/reviewed'), { recursive: true })
    await mkdir(join(repo, 'sh'), { recursive: true })
    await mkdir(join(repo, 'skill'), { recursive: true })
    await mkdir(join(repo, 'target/debug'), { recursive: true })
    write(join(repo, 'target/debug/stamp'), 'root-target\n')
    write(join(repo, '.gitignore'), '/sh\n/skill\ntarget\n')
    write(join(repo, 'AGENTS.md'), 'test agents\n')
    write(join(repo, 'clippy.toml'), 'disallowed-types = []\n')
    write(join(repo, 'skill/rust.md'), 'rust rules\n')
    write(join(repo, 'skill/doc.md'), 'doc rules\n')
    write(join(repo, 'skill/js.md'), 'js rules\n')
    write(join(repo, 'issue/index.md'), '# index\n')
    write(join(repo, 'issue/todo/01_phase/README.md'), '# phase\n')
    write(
      join(repo, 'issue/todo/01_phase/001_init_test.md'),
      '# 001 Init Test\n\n目标包: `rejs_core`\n目标文件: `src/lib.rs`\n前置依赖: 无\n'
    )
    write(
      join(repo, 'issue/todo/01_phase/002_next_test.md'),
      '# 002 Next Test\n\n目标包: `rejs_core`\n目标文件: `src/val.rs`\n前置依赖: `001`\n'
    )
    await gitExec(repo, ['init', '-b', 'main'])
    await gitExec(repo, ['config', 'user.email', 'test@reweb.local'])
    await gitExec(repo, ['config', 'user.name', 'Reweb Test'])
    await gitExec(repo, ['add', '-A'])
    await gitExec(repo, ['commit', '-m', 'init'])
    return { base, repo, wt_base }
  }

afterEach(async () => {
  while (tmp_li.length > 0) {
    const dir = tmp_li.pop()
    await rm(dir, { recursive: true, force: true })
  }
})

test('phase-aware issueList, issueFind boundary, and issueMove', async () => {
  const { repo } = await setupTempRepo(),
    todo_dir = join(repo, 'issue/todo'),
    ing_dir = join(repo, 'issue/ing'),
    li = await issueList(todo_dir)
  expect(li).toEqual(['01_phase/001_init_test.md', '01_phase/002_next_test.md'])
  const [slug, abs_path, rel_path] = await issueFind('001', todo_dir)
  expect(slug).toBe('001_init_test')
  expect(rel_path).toBe('01_phase/001_init_test.md')

  // Direct .md path inside todo_dir MUST NOT match when searching inside ing_dir.
  const err = await issueFind(abs_path, ing_dir).catch((caught) => caught)
  expect(Array.isArray(err)).toBe(true)
  expect(err[0]).toBe(ERR_ISSUE_MISSING)

  const moved = await issueMove(abs_path, todo_dir, ing_dir)
  expect(moved).toBe(join(ing_dir, '01_phase/001_init_test.md'))
  expect(existsSync(moved)).toBe(true)
})

test('wtCreate isolates target/ via COW, symlinks sh/skill, and wtMerge skips them', async () => {
  const { repo, wt_base } = await setupTempRepo(),
    slug = '001_init_test',
    res = await wtCreate(slug, repo, wt_base)
  expect(res.wt_dir).toBe(wtDir(slug, wt_base))
  expect((await lstat(join(res.wt_dir, 'sh'))).isSymbolicLink()).toBe(true)
  expect((await lstat(join(res.wt_dir, 'skill'))).isSymbolicLink()).toBe(true)
  const target_stat = await lstat(join(res.wt_dir, 'target'))
  expect(target_stat.isDirectory()).toBe(true)
  expect(target_stat.isSymbolicLink()).toBe(false)
  write(join(res.wt_dir, 'target/debug/stamp'), 'wt-only\n')
  expect(await read(join(repo, 'target/debug/stamp'))).toBe('root-target\n')

  write(join(res.wt_dir, 'hello.txt'), 'world\n')
  const committed = await wtCommit(slug, 'feat: add hello', repo, wt_base)
  expect(committed).toBe(true)
  const m_res = await wtMerge(
    slug,
    'feat: add hello',
    'merge: 001',
    repo,
    wt_base
  )
  expect(m_res.ok).toBe(true)
  expect(m_res.merged).toBe(true)
  expect(await read(join(repo, 'hello.txt'))).toBe('world\n')
  const ls_out = await gitExec(repo, ['ls-files'])
  expect(ls_out.includes('sh')).toBe(false)
  expect(ls_out.includes('skill')).toBe(false)
  expect(ls_out.includes('target')).toBe(false)
})

test('allowScan detects crate-level #![allow] and ignores comments', async () => {
  const { repo } = await setupTempRepo()
  await mkdir(join(repo, 'crate/demo/src'), { recursive: true })
  write(
    join(repo, 'crate/demo/src/lib.rs'),
    '// #[allow(dead_code)] inside comment is ok\n#![allow(clippy::all)]\n'
  )
  await gitExec(repo, ['add', 'crate/demo/src/lib.rs'])
  await gitExec(repo, ['commit', '-m', 'add demo'])
  const hit_li = await allowScan(repo, 'HEAD', true)
  expect(hit_li.length).toBe(1)
  expect(hit_li[0].includes('#![allow(clippy::all)]')).toBe(true)
})

test('issueDev dry-run, prompt build, and issueReview archive flow', async () => {
  const { repo, wt_base } = await setupTempRepo(),
    todo_dir = join(repo, 'issue/todo'),
    ing_dir = join(repo, 'issue/ing'),
    done_dir = join(repo, 'issue/done'),
    reviewed_dir = join(repo, 'issue/reviewed'),
    cfg = argParse(['--dry-run', '001', '002']),
    dry = await issueDevRun(cfg, todo_dir, done_dir, repo, wt_base, ing_dir)
  expect(dry.ok).toBe(true)
  expect(dry.dry_run).toBe(true)
  expect(dry.gate_mode).toBe('L1-diff')
  expect(dry.wt_plan_li[0][2]).toBe(branchName('001_init_test'))
  const prompt = await issuePromptBuild(
    join(todo_dir, '01_phase/001_init_test.md'),
    wtDir('001_init_test', wt_base)
  )
  expect(prompt.includes('001 Init Test')).toBe(true)
  expect(prompt.includes('bypassPermissions')).toBe(false)

  const moved_done = await issueMove(
      join(todo_dir, '01_phase/001_init_test.md'),
      todo_dir,
      done_dir
    ),
    rev_li = await issueReview(
      ['001'],
      done_dir,
      reviewed_dir,
      repo,
      wt_base,
      true
    )
  expect(existsSync(moved_done)).toBe(false)
  expect(rev_li.length).toBe(1)
  expect(existsSync(join(reviewed_dir, '01_phase/001_init_test.md'))).toBe(true)
})

test('issueDev dry-run rejects a card whose reference path does not exist', async () => {
  const { repo, wt_base } = await setupTempRepo(),
    card_path = join(repo, 'issue/todo/01_phase/003_broken_ref_test.md')
  write(
    card_path,
    '# 003 Broken Ref Test\n\n目标包: `rejs_core`\n目标文件: `src/x.rs`\n前置依赖: 无\n\n' +
      '## 三、相对参考路径\n\n- `./skill/rust.md`\n- `../git/v8/src/nope.cc`\n'
  )
  const err = await issueDevRun(
    argParse(['--dry-run', '003']),
    join(repo, 'issue/todo'),
    join(repo, 'issue/done'),
    repo,
    wt_base,
    join(repo, 'issue/ing')
  ).catch((caught) => caught)
  expect(err[0]).toBe(ERR_ISSUE_REF_BAD)
  expect(err[1]).toBe('003_broken_ref_test')
  expect(err[2]).toEqual([
    ['issue/todo/01_phase/003_broken_ref_test.md', 10, '../git/v8/src/nope.cc']
  ])
  expect(existsSync(card_path)).toBe(true)
  expect(existsSync(join(repo, 'issue/ing/01_phase'))).toBe(false)
})

test('issueMove keeps phase README links pointing at the live card', async () => {
  const { repo } = await setupTempRepo(),
    todo_dir = join(repo, 'issue/todo'),
    ing_dir = join(repo, 'issue/ing'),
    done_dir = join(repo, 'issue/done'),
    reviewed_dir = join(repo, 'issue/reviewed'),
    readme_li = [
      join(todo_dir, '01_phase/README.md'),
      join(todo_dir, '02_phase/README.md')
    ],
    lineOf = async (path, idx) => (await read(path)).split('\n')[idx]
  await mkdir(join(todo_dir, '02_phase'), { recursive: true })
  write(
    readme_li[0],
    '# phase\n\n- [001_init_test.md](001_init_test.md) init (pkg)\n- [002_next_test.md](002_next_test.md) next\n'
  )
  write(
    readme_li[1],
    '# phase\n\n- [001](../01_phase/001_init_test.md) upstream\n'
  )
  let card_path = await issueMove(
    join(todo_dir, '01_phase/001_init_test.md'),
    todo_dir,
    ing_dir
  )
  expect(await lineOf(readme_li[0], 2)).toBe(
    '- [../../ing/01_phase/001_init_test.md](../../ing/01_phase/001_init_test.md) init (pkg)'
  )
  card_path = await issueMove(card_path, ing_dir, done_dir)
  card_path = await issueMove(card_path, done_dir, reviewed_dir)
  expect(await lineOf(readme_li[0], 2)).toBe(
    '- [../../reviewed/01_phase/001_init_test.md](../../reviewed/01_phase/001_init_test.md) init (pkg)（**已归档**）'
  )
  expect(await lineOf(readme_li[1], 2)).toBe(
    '- [001](../../reviewed/01_phase/001_init_test.md) upstream（**已归档**）'
  )
  expect(await lineOf(readme_li[0], 3)).toBe(
    '- [002_next_test.md](002_next_test.md) next'
  )
})
