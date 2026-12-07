import { existsSync } from 'node:fs'
import { join, resolve } from 'node:path'

export const ROOT = resolve(import.meta.dirname, '../..'),
  REF_GIT_DIR = resolve(ROOT, '../git'),
  WT_BASE = '/tmp/reweb',
  LOG_DIR = join(WT_BASE, 'log'),
  repoGitExists = (dir) => existsSync(join(dir, '.git'))
