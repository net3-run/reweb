import { existsSync } from 'node:fs'
import { join } from 'node:path'
import cmdRun from './cmdRun.js'
import { ROOT } from './repo.js'

export const codegraphSync = async (root_dir = ROOT) => {
  if (!existsSync(join(root_dir, '.codegraph'))) return false
  const [code] = await cmdRun(['codegraph', 'sync', '-q'], root_dir)
  return code === 0
}
