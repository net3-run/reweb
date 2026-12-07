import { Buffer } from 'node:buffer'

const cmdRun = async (cmd_li, cwd, opt = {}) => {
  const proc = Bun.spawn(cmd_li, {
    cwd,
    env: opt.env ? { ...process.env, ...opt.env } : process.env,
    stdin:
      opt.input !== undefined
        ? new Blob([Buffer.from(String(opt.input))])
        : 'ignore',
    stdout: 'pipe',
    stderr: 'pipe'
  })
  if (opt.verbose) {
    const drain = async (stream, sink) => {
        const dec = new TextDecoder()
        let acc = ''
        for await (const chunk of stream) {
          const text = dec.decode(chunk, { stream: true })
          acc += text
          sink.write(text)
        }
        const tail = dec.decode()
        if (tail) {
          acc += tail
          sink.write(tail)
        }
        return acc
      },
      [stdout, stderr, exit_code] = await Promise.all([
        drain(proc.stdout, process.stdout),
        drain(proc.stderr, process.stderr),
        proc.exited
      ])
    return [exit_code, stdout + stderr]
  }
  const [stdout, stderr, exit_code] = await Promise.all([
    new Response(proc.stdout).text(),
    new Response(proc.stderr).text(),
    proc.exited
  ])
  return [exit_code, stdout + stderr]
}

export default cmdRun
