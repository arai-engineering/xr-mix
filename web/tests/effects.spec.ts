import {expect, test, type Page} from '@playwright/test'
import {effects} from '../src/effects'
import {normalized, physical} from '../src/fxDisplay'

const button = (page:Page,name:string) => page.getByRole('button',{name,exact:true})
async function open(page:Page) {
  // Tests share a simulator. Start each browser case with the default rack.
  const state=await (await page.request.get('/api/state')).json()
  expect(state.demo).toBe(true)
  const changes=[2,10,43,38].map((value,i)=>({path:'/fx/'+(i+1)+'/type',value}))
  const reset=await page.request.post('/api/command',{data:{action:'set',confirm:true,changes}})
  expect(reset.ok()).toBe(true)
  await page.goto('/')
  await expect(button(page,'Mute Kick')).toBeEnabled()
  await button(page,'Effects').click()
}
async function value(page:Page,path:string) {
  return (await (await page.request.get('/api/state')).json()).values[path]
}

test('FX scales and menu choices are reversible',()=>{
  expect(effects).toHaveLength(61)
  for(const {params} of effects) {
    expect(new Set(params.map(p=>p.label)).size).toBe(params.length)
    for(const p of params) {
      if(p.options) {
        expect(p.options.length).toBeGreaterThan(1)
        continue
      }
      expect(p.steps).toBeGreaterThan(1)
      for(const v of [0,.5,1]) {
        const step = p.steps!-1
        expect(normalized(p,physical(p,v))).toBeCloseTo(Math.round(v*step)/step,7)
      }
    }
  }
})

test('All 61 panels follow the demo algorithm and available wire types',async({page})=>{
  test.setTimeout(90000)
  const errors:string[]=[]
  page.on('pageerror',err=>errors.push(err.message))
  await open(page)
  const selector=page.getByLabel('Algorithm',{exact:true}).first()
  page.on('dialog',d=>d.accept())
  for(const [index,effect] of effects.entries()) {
    await selector.selectOption(String(index))
    const panel=page.getByRole('region',{name:effect.name+' controls',exact:true})
    const fields=panel.locator('input[type=range],select,button[aria-pressed]')
    await expect(fields).toHaveCount(effect.params.length)
    await expect(panel.locator(':disabled')).toHaveCount(0)
    expect(await panel.evaluate(el=>el.scrollWidth<=el.clientWidth),effect.name).toBe(true)
    if(index===27) {
      await panel.getByRole('slider',{name:'FX 1 Master B'}).press('End')
      await expect.poll(()=>value(page,'/fx/1/par/64')).toBe(1)
    }
  }
  await selector.selectOption('2')
  await expect(page.getByRole('heading',{name:'Rich Plate'})).toBeVisible()
  expect(errors).toEqual([])
})

test('Phone layout · precise FX values, choices, toggles, cancellation and lock',async({page},info)=>{
  await open(page)
  const panel=page.getByRole('region',{name:'Rich Plate controls'})
  await expect(button(page,'Set FX 1 Pre-delay')).toBeEnabled()
  await page.screenshot({path:info.outputPath('rich-plate.png')})
  await button(page,'Set FX 1 Pre-delay').click()
  const editor=page.getByRole('dialog')
  await editor.getByRole('spinbutton').fill('202')
  await expect(button(page,'Apply')).toBeDisabled()
  await editor.getByRole('spinbutton').fill('50')
  await button(page,'Apply').click()
  await expect.poll(()=>value(page,'/fx/1/par/01')).toBe(.25)
  await expect(button(page,'Set FX 1 Pre-delay')).toHaveText('50 ms')
  const algo=page.getByLabel('Algorithm',{exact:true}).first()
  page.once('dialog',d=>d.dismiss())
  await algo.selectOption('7')
  await expect(algo).toHaveValue('2')
  await expect(panel).toBeVisible()

  await button(page,'Edit FX 2 Stereo Delay').click()
  const mode=page.getByLabel('FX 2 Mode',{exact:true})
  await mode.selectOption('2')
  await expect.poll(()=>value(page,'/fx/2/par/03')).toBe(2)
  await expect(mode).toHaveValue('2')
  await button(page,'Edit FX 3 Dual Fair Compressor').click()
  const active=button(page,'FX 3 Active B')
  const initial=await active.getAttribute('aria-pressed')
  await active.click()
  await expect(active).toHaveAttribute('aria-pressed',String(initial!=='true'))
  await expect.poll(()=>value(page,'/fx/3/par/08')).toBe(initial==='true'?0:1)
  await expect(button(page,'FX 3 Active A')).toHaveAttribute('aria-pressed','false')
  await button(page,'Lock console').click()
  await expect(active).toBeDisabled()
  await expect(algo).toBeDisabled()
  await expect(button(page,'Set FX 3 Time B')).toBeDisabled()
  await button(page,'Edit FX 4 Precision Limiter').click()
  await expect(page.getByRole('slider',{name:'FX 4 Attack'})).toBeDisabled()
  expect(await page.locator('.workspace').evaluate(el=>el.scrollWidth<=el.clientWidth)).toBe(true)
})

test('FX edits require the observed wire type and the current algorithm',async({page})=>{
  await page.routeWebSocket('**/ws',ws=>{
    ws.send(JSON.stringify({fxIntegers:['/fx/1/par/01'],values:{'/fx/1/par/01':0},removed:['/fx/1/par/02']}))
  })
  await open(page)
  await expect(button(page,'Set FX 1 Pre-delay')).toBeDisabled()
  await expect(button(page,'Set FX 1 Decay')).toBeDisabled()
  await expect(button(page,'Set FX 1 Damping')).toBeEnabled()
  const result=await page.request.post('/api/command',{data:{
    action:'set',fxType:10,changes:[{path:'/fx/1/par/01',value:0.75}]
  }})
  expect(result.status()).toBe(400)
  expect((await result.json()).error).toMatch(/algorithm changed/i)
})
