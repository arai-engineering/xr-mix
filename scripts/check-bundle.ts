// Start the release binary without the checkout, a profile or a mixer.
import assert from 'node:assert/strict'
import { copyFileSync, mkdtempSync, readFileSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'

const files = [...new Bun.Glob('**/*').scanSync({ cwd: 'web/dist', onlyFiles: true })]
  .map(file => file.replaceAll('\\', '/'))
assert(files.includes('index.html') && files.some(file => file.endsWith('.js')), 'Incomplete web/dist')

const dir = mkdtempSync(join(tmpdir(), 'xr-mix-'))
try {
  const name = process.platform === 'win32' ? 'xr-mix.exe' : 'xr-mix'
  const binary = join(dir, name)
  copyFileSync(join('target', 'release', name), binary)
  const version = Bun.spawnSync([binary, '--version'], { cwd: dir })
  assert.equal(version.exitCode, 0)
  const expected = process.env.XR_MIX_BUILD_VERSION ?? (await Bun.file('web/package.json').json()).version
  assert.equal(version.stdout.toString().trim(), 'xr-mix ' + expected)
  const server = Bun.spawn([binary, '--home', dir, 'serve', '--demo', '--no-tui', '--listen', '127.0.0.1:0'], {
    cwd: dir, stdout: 'pipe', stderr: 'inherit',
    env: { HOME: dir, USERPROFILE: dir, SystemRoot: process.env.SystemRoot, TEMP: dir, TMP: dir }
  })
  const timeout = setTimeout(() => server.kill('SIGKILL'), 15000)
  try {
    // Let the OS choose a free port. Never echo the ephemeral demo token.
    let output = ''
    let url: string | undefined
    for await (const chunk of server.stdout) {
      output += new TextDecoder().decode(chunk)
      url = output.match(/XR Mix (http:\/\/127\.0\.0\.1:\d+\/)/)?.[1]
      if (url) break
    }
    assert(url, 'Demo did not start')
    const state = await fetch(url + 'api/state')
    assert(state.ok && (await state.json()).demo, 'Demo API unavailable')
    for (const file of files) {
      const response = await fetch(url + (file === 'index.html' ? '' : file))
      assert(response.ok && Buffer.from(await response.arrayBuffer()).equals(readFileSync(join('web/dist', file))),
        `Missing or stale asset: ${file}`)
    }
    console.log(`Verified target/release/${name} with ${files.length} embedded files`)
  } finally {
    clearTimeout(timeout)
    server.kill()
    await server.exited
  }
} finally {
  rmSync(dir, { recursive: true, force: true, maxRetries: 5, retryDelay: 100 })
}
