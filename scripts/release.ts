// Run from the repository root. Preparation edits only local project metadata.
// No package resolution, Git writes, tag creation or release publication.
import assert from 'node:assert/strict'
import { readFileSync, writeFileSync } from 'node:fs'

const paths = ['Cargo.toml', 'Cargo.lock', 'web/package.json', 'web/bun.lock', 'CHANGELOG.md'] as const
type Files = Record<typeof paths[number], string>
const versionPattern = /^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)(?:-rc\.[1-9]\d*)?$/

function section(changelog: string, title: string) {
  const sections = changelog.split(/^## /m).slice(1).filter(s => s.split(/\r?\n/, 1)[0] === title)
  assert.equal(sections.length, 1, `Expected one "## ${title}" heading in CHANGELOG.md`)
  return sections[0].slice(title.length).trim()
}

export function check(files: Files, tag?: string) {
  const { version } = Bun.TOML.parse(files['Cargo.toml']).package
  assert(typeof version === 'string' && versionPattern.test(version), 'Expected X.Y.Z or X.Y.Z-rc.N in Cargo.toml')
  if (tag !== undefined) assert.equal(tag, 'v' + version, `Expected tag v${version}`)

  const packages = Bun.TOML.parse(files['Cargo.lock']).package
  const local = packages.find((p: {name: string, source?: string}) => p.name === 'xr-mix' && !p.source)
  assert.equal(local?.version, version, 'Cargo.lock has a different xr-mix version')
  const web = JSON.parse(files['web/package.json'])
  assert.equal(web.version, version, 'web/package.json has a different version')
  // Bun's text lock records dependencies, but omits the root package version.
  const workspace = Bun.JSONC.parse(files['web/bun.lock']).workspaces['']
  for (const key of ['name', 'dependencies', 'devDependencies']) {
    assert.deepEqual(workspace[key], web[key], `web/bun.lock has a different ${key} entry`)
  }

  const pending = section(files['CHANGELOG.md'], 'Unreleased')
  if (tag !== undefined) assert(!pending, 'Move the Unreleased notes into a new version before tagging')
  const notes = section(files['CHANGELOG.md'], version)
  assert(notes, `Missing release notes for ${version}`)
  return {version, pending, notes}
}

export function prepare(files: Files, next: string): Files {
  const {version, pending, notes} = check(files)
  assert(versionPattern.test(next), 'Expected X.Y.Z or X.Y.Z-rc.N')
  assert(Bun.semver.order(next, version) > 0, 'Choose a version newer than ' + version)

  // A candidate and its stable version should describe the same changes.
  const sameSeries = version.split('-')[0] === next.split('-')[0]
  const body = [pending, sameSeries ? notes : ''].filter(Boolean).join('\n\n')
  assert(body, 'Add notes under ## Unreleased before starting a new version')
  const nextFiles: Files = {
    ...files,
    'Cargo.toml': files['Cargo.toml'].replace(/^version = "[^"]+"$/m, `version = "${next}"`),
    'Cargo.lock': files['Cargo.lock'].replace(/^(name = "xr-mix"\r?\n)version = "[^"]+"$/m, `$1version = "${next}"`),
    'web/package.json': files['web/package.json'].replace(/"version": "[^"]+"/, `"version": "${next}"`),
    'CHANGELOG.md': files['CHANGELOG.md'].replace(/^## Unreleased\r?\n[\s\S]*?(?=^## )/m,
      () => `## Unreleased\n\n## ${next}\n\n${body}\n\n`)
  }
  check(nextFiles, 'v' + next)
  return nextFiles
}

if (import.meta.main) {
  const [command, arg, ...extra] = Bun.argv.slice(2)
  assert(!extra.length && (command === 'check' || (command === 'prepare' && arg)),
    'Usage: bun scripts/release.ts check [vVERSION] | prepare VERSION')
  const files = Object.fromEntries(paths.map(path => [path, readFileSync(path, 'utf8')])) as Files
  if (command === 'prepare') {
    const next = prepare(files, arg)
    for (const path of paths) {
      if (files[path] !== next[path]) writeFileSync(path, next[path])
    }
    console.log(`Prepared ${arg}. Review CHANGELOG.md and the version diff before committing.`)
  } else {
    const {version, notes} = check(files, arg)
    console.log(arg ? notes : `XR Mix ${version} versions and release notes agree.`)
  }
}
