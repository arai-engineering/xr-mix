import {expect, test} from 'bun:test'
import {check, version} from './release'

test('versions follow main history and remain stable on retries',()=>{
  const base='f'.repeat(40)
  let count=0
  const history=(...args:string[])=>{
    if (args.join(' ')==='rev-parse --is-shallow-repository') return 'false'
    if (args.join(' ')==='log -1 --first-parent --format=%H -- .github/release-series') return base
    expect(args).toEqual(['rev-list','--first-parent','--count',base+'..HEAD'])
    return String(count)
  }
  expect(version('0.1',undefined,history)).toBe('0.1.0')
  count++
  expect(version('0.1',undefined,history)).toBe('0.1.1')
  expect(version('0.1',undefined,history)).toBe('0.1.1')
  expect(()=>version('0.1',undefined,()=> 'true')).toThrow(/full history/)
  expect(()=>version('0.1',undefined,()=> 'false')).toThrow(/series commit/)
})

test('previews use the build run and attempt without consuming a patch',()=>{
  expect(version('0.1','43.2')).toBe('0.1.0-preview.43.2')
  expect(()=>version('0.1','43')).toThrow()
})

test('release series, manifests and locks must agree',()=>{
  const cargo='[package]\nversion = "0.1.0"'
  const lock='[[package]]\nname = "xr-mix"\nversion = "0.1.0"'
  const web='{"name":"xr-mix-web","version":"0.1.0","dependencies":{"svelte":"5"}}'
  const bun='{"workspaces":{"":{"name":"xr-mix-web","dependencies":{"svelte":"5",},},},}'
  check('0.1',cargo,lock,web,bun)
  expect(()=>check('0.1.0',cargo,lock,web,bun)).toThrow()
  expect(()=>check('0.2',cargo,lock,web,bun)).toThrow()
  expect(()=>check('0.1',cargo,lock.replace('0.1.0','0.1.1'),web,bun)).toThrow()
  expect(()=>check('0.1',cargo,lock,web.replace('0.1.0','0.1.1'),bun)).toThrow()
  expect(()=>check('0.1',cargo,lock,web,bun.replace('"5"','"6"'))).toThrow()
})
