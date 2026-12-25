import {expect, test, type Page} from '@playwright/test'
import {effects} from '../src/effects'
import {designs} from '../src/fxDesign'
import {display, finishes, normalized, physical} from '../src/fxDisplay'

const button = (page:Page,name:string) => page.getByRole('button',{name,exact:true})
const controls='input[type=range],select,button[aria-pressed]'
async function open(page:Page,first=2) {
  // Tests share a simulator. Reset the rack before each browser case.
  const state=await (await page.request.get('/api/state')).json()
  expect(state.demo).toBe(true)
  const changes=[first,10,43,38].map((value,i)=>({path:'/fx/'+(i+1)+'/type',value}))
  const reset=await page.request.post('/api/command',{data:{action:'set',confirm:true,changes}})
  expect(reset.ok()).toBe(true)
  await page.goto('/')
  await expect(button(page,'Mute Kick')).toBeEnabled()
  await button(page,'Effects').click()
}
async function value(page:Page,path:string) {
  return (await (await page.request.get('/api/state')).json()).values[path]
}

test('Phone layout · all four algorithm menus group choices without changing mixer IDs',async({page})=>{
  await open(page)
  const menus=page.getByLabel('Algorithm',{exact:true})
  await expect(menus).toHaveCount(4)
  for(const [i,initial] of [2,10,43,38].entries()) {
    const menu=menus.nth(i)
    const grouped=await menu.evaluate((el:HTMLSelectElement)=>({
      labels:Array.from(el.querySelectorAll('optgroup'),g=>g.label),
      options:Array.from(el.options,o=>({
        id:Number(o.value),name:o.label,group:o.closest('optgroup')?.label
      })).sort((a,b)=>a.id-b.id)
    }))
    expect(grouped.labels).toEqual(Object.values(finishes).map(f=>f.label))
    expect(grouped.options).toEqual(effects.map((fx,id)=>({id,name:fx.name,group:finishes[fx.family].label})))
    await expect(menu).toHaveValue(String(initial))
    const path='/fx/'+(i+1)+'/type'
    page.once('dialog',d=>d.dismiss())
    await menu.selectOption({label:'Sub Octaver'})
    await expect(menu).toHaveValue(String(initial))
    expect(await value(page,path)).toBe(initial)
    page.once('dialog',d=>d.accept())
    await menu.selectOption({label:'Sub Octaver'})
    await expect(menu).toHaveValue('20')
    await expect.poll(()=>value(page,path)).toBe(20)
  }
})

test('The rack implements the 31 faceplates and bank modes in the design guide',()=>{
  const matrix = {
    'reverb-studio':[0,1,2,3,4,8,9], 'reverb-compact':[5,21,22,23], 'reverb-vintage':[6], 'reverb-room':[7],
    'delay-twin':[10], 'delay-multitap':[11], 'delay-rhythm':[12,24,25], 'delay-modulation':[26],
    'modulation-chorus-flanger':[13,14], 'modulation-phase-pan':[15,19], 'modulation-dimension':[16],
    'modulation-filter':[17], 'modulation-rotary':[18], 'octave-sub':[20],
    'eq-graphic':[27,28,29,30], 'dynamics-deesser':[31,32], 'eq-program':[33,34], 'eq-midrange':[35,36],
    'dynamics-transient':[37], 'dynamics-limiter':[38], 'dynamics-multiband':[39,40],
    'dynamics-vari-mu':[41,42,43], 'dynamics-optical':[44,45], 'dynamics-fet':[46,47],
    'enhance-spectrum':[48,49], 'enhance-harmonics':[50,51], 'image-stereo':[52,53], 'enhance-contour':[54],
    'amp-direct':[55,56], 'amp-tube':[57,58], 'pitch-harmonizer':[59,60]
  }
  const dual=[20,27,29,31,34,36,37,40,43,45,47,48,50,54,55,57,59]
  const stereo=[10,13,14,19,28,30,32,33,35,39,41,44,46,49,51,52,53,56,58,60]
  expect(Object.keys(matrix)).toHaveLength(31)
  expect(Object.values(matrix).flat().sort((a,b)=>a-b)).toEqual([...effects.keys()])
  expect(Object.keys(designs)).toHaveLength(effects.length)
  for(const [archetype,ids] of Object.entries(matrix)) {
    for(const id of ids) {
      const mode=id===42?'mid-side':dual.includes(id)?'dual':stereo.includes(id)?'stereo':'single'
      expect(designs[id],effects[id].name).toMatchObject({archetype,mode})
      const {banks,readouts,featured}=designs[id]
      const indices=banks.flatMap(b=>b.sections.flatMap(s=>s.indices))
      expect(indices.sort((a,b)=>a-b),effects[id].name).toEqual([...effects[id].params.keys()])
      for (const index of [...readouts,...featured]) expect(indices).toContain(index)
    }
  }
})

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
    await expect(panel).toHaveAttribute('data-archetype',designs[index].archetype)
    await expect(panel).toHaveAttribute('data-mode',designs[index].mode)
    const fields=panel.locator(controls)
    await expect(fields).toHaveCount(effect.params.length)
    await expect(panel.locator(':disabled')).toHaveCount(0)
    // Compare in OSC order even when the faceplate groups parameters differently.
    const rendered=await fields.filter({visible:true}).evaluateAll(nodes=>nodes.map(el=>({
      index:Number(el.closest<HTMLElement>('[data-param]')?.dataset.param),
      label:el.getAttribute('aria-label'),
      value:el instanceof HTMLSelectElement ? el.selectedOptions[0].label :
        el instanceof HTMLButtonElement ? el.getAttribute('aria-pressed')==='true'?'On':'Off' :
        el.getAttribute('aria-valuetext'),
      choices:el instanceof HTMLSelectElement ? Array.from(el.options,o=>[o.value,o.label]) : []
    })).sort((a,b)=>a.index-b.index))
    // The simulator resets continuous parameters to 0.5 and integer choices to index zero.
    expect(rendered,effect.name).toEqual(effect.params.map((p,index)=>({
      index,label:'FX 1 '+p.label,value:display(p,p.options?0:.5),
      choices:p.options && p.options.join('/')!=='Off/On'?p.options.map((o,i)=>[String(i),o]):[]
    })))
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

test('A remote FX edit invalidates an open numeric editor',async({page})=>{
  await open(page)
  await button(page,'Set FX 1 Pre-delay').press('Enter')
  const editor=page.getByRole('dialog')
  await editor.getByRole('spinbutton').fill('40')
  await expect(button(page,'Apply')).toBeEnabled()
  const changed=await page.request.post('/api/command',{data:{
    action:'set',fxType:2,changes:[{path:'/fx/1/par/01',value:0.25}]
  }})
  expect(changed.ok()).toBe(true)
  await expect(editor).toContainText('Value changed')
  await expect(button(page,'Apply')).toBeDisabled()
  await page.keyboard.press('Escape')
  await expect(button(page,'Set FX 1 Pre-delay')).toHaveText('50 ms')
})

test('Unexpected longer Fair M/S and Dual Enhancer layouts disable both banks',async({page})=>{
  await page.routeWebSocket('**/ws',ws=>{
    ws.send(JSON.stringify({values:{'/fx/1/par/64':0.5}}))
  })
  for(const id of [42,48]) {
    await open(page,id)
    const panel=page.getByRole('region',{name:effects[id].name+' controls'})
    await expect(panel).toContainText('Unrecognized parameter layout')
    await expect(panel.locator(controls)).toHaveCount(id===42?13:16)
    await expect(panel.locator('[data-param] :enabled')).toHaveCount(0)
    await expect(panel.getByRole('slider').first()).toHaveAttribute('aria-valuetext','—')
  }
})

test.describe('Phone layout · dense FX banks',()=>{
  test.use({hasTouch:true,viewport:{width:390,height:844}})
  test('Every channel is reachable and bank B edits retain their OSC indices',async({page},info)=>{
    await open(page)
    page.on('dialog',d=>d.accept())
    for(const id of [27,29,34,36,40,48,55,57]) {
      await page.getByLabel('Algorithm',{exact:true}).first().selectOption(String(id))
      const panel=page.getByRole('region',{name:effects[id].name+' controls'})
      const size=effects[id].params.length/2
      const visible=panel.locator(controls).filter({visible:true})
      for(const side of ['A','B']) {
        const tab=panel.getByRole('tab',{name:'Channel '+side})
        await tab.tap()
        await expect(tab).toHaveAttribute('aria-selected','true')
        await expect(visible).toHaveCount(size)
        const start=side==='A'?0:size
        const labels=await visible.evaluateAll(nodes=>nodes.map(el=>el.getAttribute('aria-label')).sort())
        expect(labels).toEqual(effects[id].params.slice(start,start+size).map(p=>'FX 1 '+p.label).sort())
      }
      if(id===27 || id===40) await page.screenshot({path:info.outputPath('bank-b-'+id+'.png')})
      if(id===40) {
        await panel.getByLabel('FX 1 Meter B',{exact:true}).selectOption('2')
        await expect.poll(()=>value(page,'/fx/1/par/58')).toBe(2)
      } else if(id===27 || id===29) {
        await button(page,'Next bands').tap()
        await expect(panel.getByRole('slider',{name:'FX 1 20 B',exact:true})).not.toBeInViewport()
        await expect(panel.getByRole('slider',{name:'FX 1 Master B'})).toBeInViewport()
        await button(page,'Previous bands').tap()
        await expect(panel.getByRole('slider',{name:'FX 1 20 B',exact:true})).toBeInViewport()
        await button(page,'Set FX 1 Master B').tap()
        await page.getByRole('spinbutton').fill('15')
        await button(page,'Apply').tap()
        await expect.poll(()=>value(page,'/fx/1/par/64')).toBe(1)
      }
      expect(await page.locator('.workspace').evaluate(el=>el.scrollWidth<=el.clientWidth)).toBe(true)
    }
  })
})

test('Keyboard navigation selects the correct Combinator bank',async({page})=>{
  await page.setViewportSize({width:768,height:1024})
  await open(page,40)
  await page.getByRole('tab',{name:'Channel A'}).press('ArrowRight')
  await expect(page.getByRole('tab',{name:'Channel B'})).toBeFocused()
  await page.getByRole('slider',{name:'FX 1 Threshold 5 B'}).press('Home')
  await expect.poll(()=>value(page,'/fx/1/par/55')).toBe(0)
  await expect.poll(()=>value(page,'/fx/1/par/26')).toBe(.5)
})

test('Dual Pitch keeps the two voices and shared parameters in catalog order',async({page})=>{
  await open(page,59)
  const panel=page.getByRole('region',{name:'Dual Pitch controls'})
  const shared=panel.getByRole('group',{name:'Shared',exact:true})
  await expect(shared.getByRole('slider')).toHaveCount(2)
  await shared.getByRole('slider',{name:'FX 1 Mix'}).press('End')
  await expect.poll(()=>value(page,'/fx/1/par/06')).toBe(1)
  await panel.getByRole('slider',{name:'FX 1 Semitones B'}).press('ArrowUp')
  await expect(button(page,'Set FX 1 Semitones B')).toHaveText('+1')
  await expect.poll(()=>value(page,'/fx/1/par/07')).toBeCloseTo(13/24)
  await shared.getByRole('slider',{name:'FX 1 High cut'}).press('Home')
  await expect.poll(()=>value(page,'/fx/1/par/12')).toBe(0)
})

test('Tablet layout keeps the main guitar amp knobs separate',async({page},info)=>{
  await page.setViewportSize({width:1024,height:768})
  await open(page,55)
  for(const side of ['A','B']) {
    const preamp=await page.getByRole('slider',{name:'FX 1 Preamp '+side}).boundingBox()
    const drive=await page.getByRole('slider',{name:'FX 1 Drive '+side}).boundingBox()
    expect(preamp && drive && (preamp.x+preamp.width<=drive.x || preamp.y+preamp.height<=drive.y)).toBe(true)
  }
  await page.screenshot({path:info.outputPath('dual-guitar.png')})
})
