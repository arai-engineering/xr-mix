import {expect, test, type Page, type WebSocketRoute} from '@playwright/test'

const button=(page:Page,name:string)=>page.getByRole('button',{name,exact:true})
const values=async(page:Page)=>(await (await page.request.get('/api/state')).json()).values
async function start(page:Page){
  await page.goto('/')
  await expect(button(page,'Mute Kick')).toBeEnabled()
}
async function set(page:Page,patch:Record<string,number>){
  const res=await page.request.post('/api/command',{data:{action:'set',confirm:true,
    changes:Object.entries(patch).map(([path,value])=>({path,value}))}})
  expect(res.ok()).toBe(true)
}

test('Channel configuration warns about linked XR16 line trims even through another strip',async({page})=>{
  const source='/ch/01/config/insrc'
  const trim='/headamp/17/gain'
  const right='/headamp/18/gain'
  const link='/config/linkcfg/preamp'
  const initial=await values(page)
  await start(page)
  await button(page,'EQ for Kick').click()
  await page.getByRole('tab',{name:'Config'}).click()
  await expect(page.getByRole('slider',{name:'Gain',exact:true})).toBeEnabled()
  await expect(button(page,'+48 V')).toBeVisible()
  try{
    await set(page,{[source]:8,[link]:1,[trim]:.375})
    await expect(page.getByRole('heading',{name:'Input 9',exact:true})).toBeVisible()
    await expect(button(page,'+48 V')).toHaveCount(0)
    const control=page.getByRole('slider',{name:'Line trim'})
    await expect(control).toHaveAttribute('aria-valuetext','0.0 dB')
    const notice=page.getByText(/Preamp linking may also change/)
    await expect(notice).toBeVisible()
    let warning=''
    page.once('dialog',d=>{warning=d.message();return d.accept()})
    await control.press('ArrowDown')
    expect(warning).toContain('Preamp linking')
    await expect(control).toHaveAttribute('aria-valuetext','-0.5 dB')
    const after=await values(page)
    expect(after[trim]).toBe(23/64)
    expect(after[right]).toBe(23/64)
    await set(page,{[link]:0})
    await expect(notice).toHaveCount(0)
    await page.getByLabel('Selected strip').selectOption('/ch/09')
    await expect(control).toHaveAttribute('aria-valuetext','-0.5 dB')
    page.once('dialog',d=>d.accept())
    await control.press('ArrowDown')
    await expect(control).toHaveAttribute('aria-valuetext','-1.0 dB')
    expect((await values(page))[right]).toBe(23/64)
  }finally{
    await set(page,{[link]:0,[source]:initial[source],[trim]:initial[trim],[right]:initial[right]})
    await set(page,{[link]:initial[link]})
  }
})

test('Phone layout · history covers linked input readback and blocks another operator’s change',async({page})=>{
  await start(page)
  const left='/ch/05/mix/on'
  const right='/ch/06/mix/on'
  const initial=(await values(page))[left]
  try{
    await button(page,'Mute OH L').click()
    await button(page,'Mix history').click()
    const dialog=page.getByRole('dialog',{name:'Mix history'})
    await expect(dialog).toContainText(left)
    await expect(dialog).toContainText(right)
    await button(page,'Undo').click()
    await expect(button(page,'Redo')).toBeEnabled()
    await expect.poll(async()=>(await values(page))[right]).toBe(initial)
    await button(page,'Redo').click()
    await expect(button(page,'Undo')).toBeEnabled()
    await expect.poll(async()=>(await values(page))[right]).toBe(1-initial)
    await set(page,{[left]:initial})
    await expect(button(page,'Undo')).toBeDisabled()
    await expect(dialog).toContainText('Waiting for matching values')
    await button(page,'Close mix history').click()
  } finally {await set(page,{[left]:initial})}
})

test('Approved processing changes enter history only after readback and can be undone',async({page})=>{
  // Simulate the advisory request and approval without arming the demo server.
  const {values,epoch}=await (await page.request.get('/api/state')).json()
  const path='/ch/01/dyn/thr'
  const initial=values[path]
  const value=initial===.75 ? .25 : .75
  const pending=[{id:'sample',agent:'Reviewer',changes:[{path,value}]}]
  let socket!:WebSocketRoute
  await page.routeWebSocket('**/ws',ws=>{socket=ws})
  const requests:unknown[]=[]
  await page.route('**/api/command',async route=>{
    const body=route.request().postDataJSON()
    requests.push(body)
    const approval=body.action==='approve'
    const before_values={[path]:approval?initial:value}
    const applied_values={[path]:approval?value:initial}
    socket.send(JSON.stringify({values:applied_values,pending:[]}))
    await route.fulfill({json:{applied:1,epoch,before_values,applied_values}})
  })
  await start(page)
  socket.send(JSON.stringify({pending,armed:true,proposals_only:true}))
  await button(page,'Agents').click()
  await expect(button(page,'Approve')).toBeEnabled()
  expect(requests).toEqual([])
  page.once('dialog',d=>d.accept())
  await button(page,'Approve').click()
  await button(page,'Mix history').click()
  await expect(page.getByRole('dialog',{name:'Mix history'})).toContainText(path)
  await button(page,'Undo').click()
  await expect(button(page,'Redo')).toBeEnabled()
  expect(requests).toEqual([
    {action:'approve',id:'sample',confirm:true},
    {action:'set',epoch,changes:[{path,value:initial}],expected:expect.objectContaining({[path]:value})}
  ])
})

test('Phone layout · compare EQ captures and review a browser preset on another input',async({page})=>{
  await start(page)
  const original=await values(page)
  const open=()=>button(page,'A/B & presets').click()
  const close=()=>button(page,'Close processing').click()
  const toggle=button(page,'EQ')
  const on='/ch/01/eq/on'
  const snare='/ch/02/eq/on'
  try{
    await button(page,'EQ for Kick').click()
    await open()
    await button(page,'Capture A').click()
    await close()
    await toggle.click()
    await expect(toggle).toHaveAttribute('aria-pressed',String(!original[on]))
    await open()
    await button(page,'Capture B').click()
    await page.getByLabel('Preset name').fill('Alternate EQ')
    await button(page,'Save preset').click()
    await button(page,'Review A').click()
    await expect(page.getByRole('dialog')).toContainText(on)
    await button(page,'Apply processing').click()
    await expect(button(page,'Review B')).toBeEnabled()
    await close()
    await page.reload()
    await button(page,'EQ for Snare').click()
    await open()
    await button(page,'Review preset').click()
    const review=page.getByRole('dialog')
    await expect(review).toContainText(snare)
    await expect(review).not.toContainText('/mix/')
    await expect(review).not.toContainText('/preamp/')
    expect(await review.evaluate(el=>el.clientWidth>=el.scrollWidth)).toBe(true)
    await set(page,{[snare]:1-original[snare]})
    await expect(button(page,'Apply processing')).toBeDisabled()
    await expect(review).toContainText('Mix changed')
  } finally {
    await set(page,{[on]:original[on],[snare]:original[snare]})
  }
})

test('Studio updates selected sends with separate tap and level, preserving other sends and masters',async({page})=>{
  const link='/config/buslink/1-2'
  const original=await values(page)
  const watched=Object.keys(original).filter(key=>/^(\/ch\/0[12]\/mix\/0[12]\/(tap|level|pan)|\/bus\/[12]\/mix\/(on|fader))$/.test(key))
  const restore=Object.fromEntries(watched.map(key=>[key,original[key]]))
  await set(page,{[link]:1})
  try{
    await start(page)
    await button(page,'Routing').click()
    await button(page,'Studio').click()
    const tile=(name:string)=>page.getByRole('button',{name:new RegExp('^'+name+' Live')})
    await tile('Kick').click()
    await tile('Snare').click()
    await page.getByLabel('Kick send dB',{exact:true}).fill('-12')
    await page.getByLabel('Kick send tap',{exact:true}).selectOption('2')
    await page.getByLabel('Snare send pan',{exact:true}).fill('30')
    const before=await values(page)
    page.once('dialog',d=>d.accept())
    await button(page,'Update selected').click()
    await expect(page.getByText('Send mix applied')).toBeVisible()
    const after=await values(page)
    expect(after['/ch/01/mix/01/tap']).toBe(2)
    expect(after['/ch/01/mix/01/level']).toBeCloseTo(.475)
    expect(after['/ch/02/mix/01/level']).toBeCloseTo(.325)
    expect(after['/ch/02/mix/01/pan']).toBeCloseTo(.65)
    const changed=Object.keys(before).filter(key=>before[key]!==after[key])
    expect(changed.every(k=>k.startsWith('/ch/01/mix/0')||k.startsWith('/ch/02/mix/0'))).toBe(true)
  } finally {
    await set(page,{[link]:original[link]})
    await set(page,restore)
  }
})
