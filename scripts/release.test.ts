import { expect, test } from 'bun:test'
import { check, prepare } from './release'

const baseline = {
  'Cargo.toml': '[package]\nname = "xr-mix"\nversion = "0.1.0"\n',
  'Cargo.lock': 'version = 4\n[[package]]\nname = "other"\nversion = "0.1.0"\n' +
    '[[package]]\nname = "xr-mix"\nversion = "0.1.0"\n',
  'web/package.json': '{"name": "xr-mix-web", "version": "0.1.0", "dependencies":{"svelte":"5"}}',
  'web/bun.lock': '{"workspaces":{"":{"name":"xr-mix-web","dependencies":{"svelte":"5",},},},}',
  'CHANGELOG.md': '# Changes\n\n## Unreleased\n\n- Added FX.\n\n## 0.1.0\n\n- First build.\n'
}

test('candidate and stable tags select only the intended cumulative notes', () => {
  const first = prepare(baseline, '0.2.0-rc.1')
  expect(check(first, 'v0.2.0-rc.1').notes).toBe('- Added FX.')
  expect(first['Cargo.lock']).toContain('name = "other"\nversion = "0.1.0"')
  expect(first['web/bun.lock']).toEqual(baseline['web/bun.lock'])
  first['CHANGELOG.md'] = first['CHANGELOG.md'].replace('## Unreleased', '## Unreleased\n\n- Fixed routing.')
  const second = prepare(first, '0.2.0-rc.2')
  const stable = prepare(second, '0.2.0')
  expect(check(stable, 'v0.2.0').notes).toBe('- Fixed routing.\n\n- Added FX.')
  expect(check(stable).pending).toBe('')
  expect(stable['CHANGELOG.md']).toContain('## 0.2.0-rc.1')
  expect(() => check(stable, 'v0.2.0-rc.2')).toThrow()
  expect(() => check(first, 'v0.2.0')).toThrow()
})

test('malformed, reused and mismatched versions are rejected', () => {
  expect(() => check(baseline, 'v0.1.0')).toThrow(/Unreleased/)
  for (const tag of ['0.1.0', 'V0.1.0', 'v0.1', 'v0.1.1', 'v0.1.0+build', 'v0.1.0-rc.0']) {
    expect(() => check(baseline, tag)).toThrow()
  }
  for (const version of ['0.1.0', '0.0.9', 'v0.2.0', '0.2.00', '0.2.0-rc.0', '0.2.0-rc.01', '0.2.0-beta.1']) {
    expect(() => prepare(baseline, version)).toThrow()
  }
})

test('release metadata drift fails before any files change', () => {
  for (const key of ['Cargo.lock', 'web/package.json'] as const) {
    expect(() => check({...baseline, [key]:baseline[key].replaceAll('0.1.0','0.1.1')})).toThrow()
  }
  expect(() => check({...baseline, 'web/bun.lock':baseline['web/bun.lock'].replace('"5"', '"6"')})).toThrow()
  for (const suffix of ['', '## 0.1.0\n', '## 0.1.0\n- First\n## 0.1.0\n- Duplicate']) {
    expect(() => check({...baseline, 'CHANGELOG.md':'## Unreleased\n'+suffix})).toThrow()
  }
  const empty = {...baseline, 'CHANGELOG.md':baseline['CHANGELOG.md'].replace('- Added FX.', '')}
  expect(() => prepare(empty, '0.2.0-rc.1')).toThrow()
})
