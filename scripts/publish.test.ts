import {expect, test} from 'bun:test'
import {existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync} from 'node:fs'
import {tmpdir} from 'node:os'
import {join} from 'node:path'

const sha = 'a'.repeat(40)
const tag = 'refs/tags/v0.1.0'
const ref = {ref: tag, object: {type: 'commit', sha}}
const files = ['xr-mix-linux-x86_64.tar.gz', 'xr-mix-macos-arm64.tar.gz', 'xr-mix-windows-x86_64.zip']
const assets = files.flatMap(file => [file, file + '.sha256']).map(name => ({name, state: 'uploaded', size: 12}))
const release = {tag_name: 'v0.1.0', draft: false, prerelease: false, assets}

// The only program on the child's PATH is this fake gh. No credentials or checkout required.
const mock = [
  '#!/bin/sh', 'set -eu',
  'case "$*" in',
  '  "api repos/test/mixer/git/matching-refs/tags/v$VERSION") printf "%s" "$REFS" ;;',
  '  "api repos/test/mixer/git/tags/annotated") printf "%s" "$ANNOTATED" ;;',
  '  "api --paginate --slurp repos/test/mixer/releases?per_page=100") printf "%s" "$PAGES" ;;',
  '  "release create "*) printf "%s\\n" "$@" > call ;;',
  '  *) exit 2 ;;',
  'esac', '',
].join('\n')

function run(env: Record<string, string> = {}, corrupt = false) {
  const cwd = mkdtempSync(join(tmpdir(), 'xr-publish-'))
  const path = (file: string) => join(cwd, file)
  try {
    mkdirSync(path('dist'))
    mkdirSync(path('.github'))
    writeFileSync(path('gh'), mock, {mode: 0o755})
    writeFileSync(path('CHANGELOG.md'), '# Changes\n\n## Unreleased\n\nFuture\n\n## 0.1.0\n\nFirst\n\n## 0.0.1\n\nOld\n')
    writeFileSync(path('.github/release-footer.md'), '### Downloads\n\nFooter\n')
    for (const file of files) {
      const digest = new Bun.CryptoHasher('sha256').update(file).digest('hex')
      writeFileSync(path('dist/' + file), file)
      writeFileSync(path('dist/' + file + '.sha256'), digest + '  ' + file + '\n')
    }
    if (corrupt) writeFileSync(path('dist/' + files[2]), 'unexpected')
    const result = Bun.spawnSync([process.execPath, join(import.meta.dir, 'publish.ts')], {
      cwd, env: {PATH: cwd, RUNNER_TEMP: cwd, GH_TOKEN: 'mock', GITHUB_REPOSITORY: 'test/mixer',
        VERSION: '0.1.0', GITHUB_SHA: sha, REFS: '[]', ANNOTATED: JSON.stringify(ref), PAGES: '[[]]', ...env},
    })
    const read = (file: string) => existsSync(path(file)) ? readFileSync(path(file), 'utf8') : ''
    return {code: result.exitCode, error: result.stderr.toString(), notes: read('xr-mix-notes.md'),
      call: read('call').replace(cwd, 'TEMP').trim().split('\n').filter(Boolean)}
  } finally {
    rmSync(cwd, {recursive: true, force: true})
  }
}

test('creates a stable release at the exact commit with six files and only the initial changelog entry', () => {
  const result = run({REFS: JSON.stringify([{...ref, ref: tag + '-rc.1'}])})
  expect(result.code, result.error).toBe(0)
  expect(result.call).toEqual(['release', 'create', 'v0.1.0', '--repo', 'test/mixer', '--target', sha,
    '--title', 'XR Mix v0.1.0', '--generate-notes', '--notes-file', 'TEMP/xr-mix-notes.md', '--latest',
    ...assets.map(a => 'dist/' + a.name)])
  expect(result.notes).toBe('First\n\n### Downloads\n\nFooter\n')
})

test('out-of-order publication checks all pages, compares patches numerically and leaves Latest alone', () => {
  const result = run({VERSION: '0.1.9', PAGES: JSON.stringify([[release], [{...release, tag_name: 'v0.1.10'}]])})
  expect(result.code, result.error).toBe(0)
  expect(result.call).toContain('--latest=false')
  expect(result.notes).toBe('### Downloads\n\nFooter\n')
})

test('an existing annotated tag must resolve to the same commit', () => {
  const result = run({REFS: JSON.stringify([{ref: tag, object: {type: 'tag', sha: 'annotated'}}])})
  expect(result.code, result.error).toBe(0)
  expect(result.call).toContain('--verify-tag')
})

test('only a complete published release can be skipped on retry', () => {
  const REFS = JSON.stringify([ref])
  const existing = run({REFS, PAGES: JSON.stringify([[release]])})
  expect(existing.code, existing.error).toBe(0)
  expect(existing.call).toEqual([])
  for (const change of [{draft: true}, {prerelease: true}, {assets: assets.slice(1)},
    {assets: [...assets.slice(1), {...assets[0], state: 'starter'}]}]) {
    const result = run({REFS, PAGES: JSON.stringify([[{...release, ...change}]])})
    expect(result.code).not.toBe(0)
    expect(result.call).toEqual([])
  }
})

test('bad checksum, invalid inputs, API failure, conflicting tag or missing tag stop publication', () => {
  for (const result of [run({}, true), run({VERSION: '0.1.0-rc.1'}), run({GITHUB_SHA: 'aaaaaaa'}),
    run({PAGES: 'invalid'}), run({REFS: JSON.stringify([{ref: tag, object: {type: 'commit', sha: 'b'.repeat(40)}}])}),
    run({PAGES: JSON.stringify([[release]])})]) {
    expect(result.code).not.toBe(0)
    expect(result.call).toEqual([])
  }
})
