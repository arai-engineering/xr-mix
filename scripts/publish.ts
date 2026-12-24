import assert from 'node:assert/strict'
import {execFileSync} from 'node:child_process'
import {createHash} from 'node:crypto'
import {readFileSync, writeFileSync} from 'node:fs'
import {join} from 'node:path'

const stable = /^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$/
const archives = ['xr-mix-linux-x86_64.tar.gz', 'xr-mix-macos-arm64.tar.gz', 'xr-mix-windows-x86_64.zip']
const assets = archives.flatMap(file => [file, file + '.sha256'])

type Release = {
  tag_name: string
  draft: boolean
  prerelease: boolean
  assets: {name: string, state: string, size: number}[]
}

function gh(...args: string[]) {
  return execFileSync('gh', args, {encoding: 'utf8', maxBuffer: 64 * 1024 * 1024})
}

function notes(version: string) {
  const footer = readFileSync('.github/release-footer.md', 'utf8').trim()
  assert(footer, 'Missing release footer')
  if (version !== '0.1.0') return footer
  const sections = readFileSync('CHANGELOG.md', 'utf8').split(/^## /m)
  const initial = sections.filter(section => /^0\.1\.0\r?\n/.test(section))
  assert.equal(initial.length, 1, 'Expected one 0.1.0 changelog entry')
  const body = initial[0].slice(version.length).trim()
  assert(body, 'Empty initial changelog entry')
  return body + '\n\n' + footer
}

function publish() {
  const {GH_TOKEN, GITHUB_REPOSITORY: repo, GITHUB_SHA: sha, VERSION: version, RUNNER_TEMP: tmp} = process.env
  assert(GH_TOKEN && repo && tmp, 'Missing GitHub Actions environment')
  assert(sha && /^[0-9a-f]{40}$/.test(sha), 'Expected the full main commit SHA')
  assert(version && stable.test(version), 'Expected a stable version')
  const tag = 'v' + version
  for (const file of archives) {
    const path = join('dist', file)
    const bytes = readFileSync(path)
    assert(bytes.length, 'Empty archive ' + file)
    const digest = createHash('sha256').update(bytes).digest('hex')
    assert.equal(readFileSync(path + '.sha256', 'utf8').trimEnd(), digest + '  ' + file, 'Bad checksum for ' + file)
  }

  // Matching refs returns [] for an absent tag. API errors must stop publication.
  const base = 'repos/' + repo
  const refs = JSON.parse(gh('api', base + '/git/matching-refs/tags/' + tag))
  const ref = refs.find((r: {ref: string}) => r.ref === 'refs/tags/' + tag)
  if (ref) {
    let target = ref.object
    while (target.type === 'tag') target = JSON.parse(gh('api', base + '/git/tags/' + target.sha)).object
    assert(target.type === 'commit' && target.sha === sha, tag + ' points to a different commit')
  }

  const releases: Release[] = JSON.parse(gh('api', '--paginate', '--slurp', base + '/releases?per_page=100')).flat()
  const matching = releases.filter(r => r.tag_name === tag)
  if (matching.length) {
    const existing = matching[0]
    assert(matching.length === 1 && ref && !existing.draft && !existing.prerelease, 'Conflicting release for ' + tag)
    for (const name of assets) {
      assert(existing.assets.some(a => a.name === name && a.state === 'uploaded' && a.size > 0),
        'Existing release needs manual review for ' + name)
    }
    console.log(tag + ' already published for ' + sha)
    return
  }

  const newer = releases.some(r => !r.draft && !r.prerelease && r.tag_name.startsWith('v') &&
    stable.test(r.tag_name.slice(1)) && Bun.semver.order(r.tag_name.slice(1), version) > 0)
  const path = join(tmp, 'xr-mix-notes.md')
  writeFileSync(path, notes(version) + '\n')
  console.log(gh('release', 'create', tag, '--repo', repo, '--target', sha, '--title', 'XR Mix ' + tag,
    '--generate-notes', '--notes-file', path, newer ? '--latest=false' : '--latest',
    ...(ref ? ['--verify-tag'] : []), ...assets.map(name => join('dist', name))).trim())
}

if (import.meta.main) publish()
