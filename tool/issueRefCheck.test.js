import { afterEach, expect, test } from 'bun:test'
import { mkdir, mkdtemp, rm, writeFile } from 'node:fs/promises'
import { join } from 'node:path'
import { braceExpand, issueRefCheck, scanRef } from './issueRefCheck.js'

const tmp_li = [],
  touch = async (path) => {
    await mkdir(join(path, '..'), { recursive: true })
    await writeFile(path, '')
  },
  setupTree = async () => {
    const base = await mkdtemp('/tmp/reweb-ref-check-')
    tmp_li.push(base)
    const root = join(base, 'repo'),
      ref = join(base, 'git')
    await Promise.all([
      touch(join(ref, 'v8', 'src', 'a.h')),
      touch(join(ref, 'v8', 'src', 'b.cc')),
      touch(join(root, 'crate', 'rejs_core', 'src', 'lib.rs')),
      mkdir(join(root, 'issue', 'todo', '01_x'), { recursive: true })
    ])
    return [root, ref]
  },
  writeCard = (root, name, text) =>
    writeFile(join(root, 'issue', 'todo', '01_x', name), text)

afterEach(async () => {
  for (let idx = 0; idx < tmp_li.length; ++idx) {
    await rm(tmp_li[idx], { recursive: true, force: true })
  }
  tmp_li.length = 0
})

test('braceExpand splits alternatives and keeps plain paths', () => {
  expect(braceExpand('../git/v8/src/{a.h,b.cc}')).toEqual([
    '../git/v8/src/a.h',
    '../git/v8/src/b.cc'
  ])
  expect(braceExpand('../git/v8/src/{ a.h , b.cc }')).toEqual([
    '../git/v8/src/a.h',
    '../git/v8/src/b.cc'
  ])
  expect(braceExpand('./crate/rejs_core/src/lib.rs')).toEqual([
    './crate/rejs_core/src/lib.rs'
  ])
})

test('scanRef resolves backtick paths from the root and links from the file', async () => {
  const [root] = await setupTree()
  await touch(join(root, 'issue', 'index.md'))
  const { bad_li, pending_li, total } = await scanRef(
    [
      '- `./crate/rejs_core/src/lib.rs`',
      '- `./crate/rejs_core/src/missing.rs`',
      '- `../git/v8/src/{a.h,nope.cc}`',
      '- `../git/<repo>/x` is a placeholder, not a path',
      '[next](../02_y/README.md) [ok](../../index.md) [web](https://x.y/z)',
      ''
    ].join('\n'),
    root,
    join(root, 'issue', 'todo', '01_x')
  )
  expect(bad_li).toEqual([
    [3, '../git/v8/src/nope.cc'],
    [5, '../02_y/README.md']
  ])
  expect(pending_li).toEqual([[2, './crate/rejs_core/src/missing.rs']])
  expect(total).toBe(6)
})

test('a pinned line must stay inside the referenced file', async () => {
  const [root, ref] = await setupTree()
  await writeFile(join(ref, 'v8', 'src', 'b.cc'), 'x\ny\nz\n')
  const { bad_li, total } = await scanRef(
    [
      '- `../git/v8/src/b.cc:3`',
      '- `../git/v8/src/b.cc:4`',
      '- `../git/v8/src/b.cc:2-3`',
      '- `../git/v8/src/b.cc:5-9`',
      '- `../git/v8/src/a.h:1`',
      '- `../git/v8/src/{a.h,b.cc}:2`',
      '- `../git/v8/src/gone.cc:7`',
      ''
    ].join('\n'),
    root,
    join(root, 'issue', 'todo', '01_x')
  )
  expect(bad_li).toEqual([
    [2, '../git/v8/src/b.cc:4'],
    [4, '../git/v8/src/b.cc:5'],
    [5, '../git/v8/src/a.h:1'],
    [6, '../git/v8/src/a.h:2'],
    [7, '../git/v8/src/gone.cc']
  ])
  expect(total).toBe(8)
})

test('issueRefCheck walks markdown files and reports missing targets', async () => {
  const [root] = await setupTree()
  await touch(join(root, 'issue', 'index.md'))
  await writeCard(
    root,
    '001_demo.md',
    '- `../git/v8/src/a.h`\n- `../git/v8/src/gone.cc`\n'
  )
  await writeCard(root, '002_demo.md', '- `./crate/rejs_core/src/lib.rs`\n')
  await writeCard(root, '003_demo.md', '- `./crate/rejs_new/src/lib.rs`\n')
  const good = await issueRefCheck(['issue/index.md'], root)
  expect(good.bad_li).toEqual([])
  expect([good.file_total, good.ref_total]).toEqual([1, 0])
  const all = await issueRefCheck(['issue'], root)
  expect(all.bad_li).toEqual([
    ['issue/todo/01_x/001_demo.md', 2, '../git/v8/src/gone.cc']
  ])
  expect(all.pending_li).toEqual([
    ['issue/todo/01_x/003_demo.md', 1, './crate/rejs_new/src/lib.rs']
  ])
  expect([all.file_total, all.ref_total]).toEqual([4, 4])
  const strict = await issueRefCheck(['issue'], root, true)
  expect(strict.bad_li.map((item) => item[2])).toEqual([
    '../git/v8/src/gone.cc',
    './crate/rejs_new/src/lib.rs'
  ])
  expect(strict.pending_li).toEqual([])
  const none = await issueRefCheck(['issue/nothing'], root)
  expect(none.bad_li).toEqual([['issue/nothing', 0, '<no markdown found>']])
})
