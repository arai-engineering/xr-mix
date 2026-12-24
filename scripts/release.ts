import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'

const marker = '.github/release-series'

export function check(series: string, cargo: string, lock: string, manifest: string, bunLock: string) {
  assert(/^(0|[1-9]\d*)\.(0|[1-9]\d*)$/.test(series), 'Expected a major.minor release series')
  const baseline = series + '.0'
  assert.equal(Bun.TOML.parse(cargo).package.version, baseline, 'Cargo.toml does not match the release series')
  const packages = Bun.TOML.parse(lock).package
  const local = packages.find((p: {name: string, source?: string}) => p.name === 'xr-mix' && !p.source)
  assert.equal(local?.version, baseline, 'Cargo.lock does not match the release series')
  const web = JSON.parse(manifest)
  assert.equal(web.version, baseline, 'web/package.json does not match the release series')
  const workspace = Bun.JSONC.parse(bunLock).workspaces['']
  for (const key of ['name', 'dependencies', 'devDependencies']) {
    assert.deepEqual(workspace[key], web[key], 'web/bun.lock differs from web/package.json for ' + key)
  }
}

function git(...args:string[]) {
  const cmd = Bun.spawnSync(['git', ...args])
  assert.equal(cmd.exitCode, 0, cmd.stderr.toString())
  return cmd.stdout.toString().trim()
}

// First-parent history gives each main commit its own patch number, even
// when builds finish out of order or a failed run is retried days later.
export function version(series:string, preview?:string, run=git) {
  if (preview !== undefined) {
    assert(/^[1-9]\d*\.[1-9]\d*$/.test(preview), 'Expected run number and attempt')
    return series + '.0-preview.' + preview
  }
  assert.equal(run('rev-parse', '--is-shallow-repository'), 'false', 'Fetch the full history first')
  const base = run('log', '-1', '--first-parent', '--format=%H', '--', marker)
  assert(/^[a-f0-9]{40}$/.test(base), 'Missing release series commit')
  const count = run('rev-list', '--first-parent', '--count', base + '..HEAD')
  assert(/^(0|[1-9]\d*)$/.test(count), 'Invalid patch number')
  return series + '.' + count
}

if (import.meta.main) {
  const [command, preview, ...extra] = Bun.argv.slice(2)
  assert(!extra.length && (command==='version' || (command==='check' && !preview)),
    'Usage: bun scripts/release.ts check | version [RUN.ATTEMPT]')
  const read = (file:string) => readFileSync(file, 'utf8')
  const series = read(marker).trim()
  check(series, read('Cargo.toml'), read('Cargo.lock'), read('web/package.json'), read('web/bun.lock'))
  if (command==='version') console.log(version(series, preview))
}
