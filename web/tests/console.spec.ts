import { test,expect,type Page } from '@playwright/test'

const button=(page:Page,name:string)=>page.getByRole('button',{name,exact:true})
async function start(page:Page){
  await page.goto('/')
  await expect(page.getByText('Demo',{exact:false}).first()).toBeVisible()
  await expect(button(page,'Mute Kick')).toBeEnabled()
}

test('Mixer follows the server and locks out local writes',async ({page},info)=>{
  await start(page)
  await expect(page.getByRole('article')).toHaveCount(9)
  const mute=button(page,'Mute Kick')
  const initial=await mute.getAttribute('aria-pressed')
  await page.screenshot({path:info.outputPath('desktop.png')})
  await mute.click()
  await expect(mute).toHaveAttribute('aria-pressed',String(initial!=='true'))
  await button(page,'Lock console').click()
  await expect(mute).toBeDisabled()
  await button(page,'Unlock console').click()
  await mute.click()
  await expect(mute).toHaveAttribute('aria-pressed',String(initial==='true'))
  const slider=page.getByLabel('Kick level',{exact:true})
  const level=await slider.inputValue()
  await slider.press('ArrowDown')
  await expect(slider).not.toHaveValue(level)
  await slider.press('ArrowUp')
  const bounds = await slider.boundingBox()
  if (!bounds) throw new Error('Missing fader')
  const x = bounds.x + bounds.width/2
  const y = bounds.y + bounds.height/2
  const readLevel = async () => (await (await page.request.get('/api/state')).json()).values['/ch/01/mix/fader']
  await expect.poll(readLevel).toBeCloseTo(Number(level),2)
  await page.mouse.click(x,bounds.y + 10)
  await expect.poll(readLevel).toBeCloseTo(Number(level),2)
  await page.mouse.move(x,y)
  await page.mouse.down()
  await page.mouse.move(x,y+60,{steps:5})
  await page.mouse.up()
  await expect.poll(readLevel).toBeLessThan(Number(level)-0.05)
  await page.getByLabel('Sends on faders').selectOption('1')
  await expect(page.getByRole('slider',{name:'Kick send 1 level',exact:true})).toBeEnabled()
  await expect(mute).toBeDisabled()
  await page.getByLabel('Sends on faders').selectOption('0')
  await button(page,'Solo Kick').click()
  await expect(button(page,'Clear solos')).toBeEnabled()
  await button(page,'Clear solos').click()
  await expect(button(page,'Solo Kick')).toHaveAttribute('aria-pressed','false')
})

test('Two browsers share mixer changes but keep their own destination and lock',async({browser,page})=>{
  const second=await browser.newPage()
  try {
    await Promise.all([start(page),start(second)])
    const destination=page.getByLabel('Sends on faders')
    await second.getByLabel('Sends on faders').selectOption('1')
    await expect(second.getByLabel('Kick send 1 level',{exact:true})).toBeEnabled()
    await expect(destination).toHaveValue('0')
    await second.getByLabel('Sends on faders').selectOption('0')
    await button(second,'Lock console').click()
    const mute=button(page,'Mute Kick')
    const mirror=button(second,'Mute Kick')
    await expect(mirror).toBeDisabled()
    const initial=await mute.getAttribute('aria-pressed')
    await mute.click()
    await expect(mirror).toHaveAttribute('aria-pressed',String(initial!=='true'))
    await button(second,'Unlock console').click()
    await mirror.click()
    await expect(mute).toHaveAttribute('aria-pressed',initial!)
  } finally {
    await second.close()
  }
})

test('EQ, analyzer, rack, routing and recording',async({page},info)=>{
  const errors:string[]=[]
  page.on('pageerror',err=>errors.push(err.message))
  await start(page)
  await button(page,'EQ for Kick').click()
  await expect(page.getByRole('heading',{name:'Equalizer'})).toBeVisible()
  await page.screenshot({path:info.outputPath('eq.png')})
  const node=button(page,'EQ band 1')
  const box=await node.boundingBox()
  if(!box) throw new Error('EQ node missing')
  const original=await node.getAttribute('title')
  await page.mouse.move(box.x+10,box.y+10)
  await page.mouse.down()
  await page.mouse.move(box.x+38,box.y+28)
  await page.mouse.up()
  await expect(node).not.toHaveAttribute('title',original!)
  for(const name of ['Comp','Gate','Config','Sends']) {
    await page.getByRole('tab',{name,exact:true}).click()
    await expect(page.getByRole('tabpanel',{name,exact:true})).toBeVisible()
  }
  await button(page,'Analyzer').click()
  await expect(page.getByText('100 bands',{exact:false})).toBeVisible()
  await button(page,'Freeze').click()
  await button(page,'Resume').click()
  await page.screenshot({path:info.outputPath('analyzer.png')})
  await button(page,'Effects').click()
  await expect(page.getByLabel('Algorithm')).toHaveCount(4)
  await button(page,'Routing').click()
  await expect(page.getByRole('table')).toBeVisible()
  for (const tab of ['Groups','Outputs','Monitor']) await button(page,tab).click()
  await button(page,'Studio').click()
  await expect(page.getByRole('heading',{name:'Stereo send builder'})).toBeVisible()
  await button(page,'USB').click()
  await expect(button(page,'Record')).toBeVisible()
  await button(page,'Agents').click()
  await expect(button(page,'Arm for 15 minutes')).toBeVisible()
  await button(page,'Settings').click()
  await expect(page.getByText(/parameters ·/)).toBeVisible()
  expect(errors).toEqual([])
})

test('Phone layout · channel tabs follow the strip and changing dB values leave the meter stable',async({page})=>{
  // Use the simulator's live stream. A silent mock can time out and reconnect
  // during font loading on slower WebKit runners, resetting the fader.
  const state=await (await page.request.get('/api/state')).json()
  expect(state.demo).toBe(true)
  const path='/ch/01/mix/fader'
  async function updateLevel(value:number) {
    const response=await page.request.post('/api/command',{data:{action:'set',confirm:true,changes:[{path,value}]}})
    expect(response.ok()).toBe(true)
  }
  await start(page)
  await button(page,'EQ for Kick').click()
  const reading=page.locator('.mini-strip code')
  const widths=()=>page.locator('.mini-strip .led, .mini-strip code').evaluateAll(
    nodes=>nodes.map(el=>el.getBoundingClientRect().width)
  )
  try {
    await updateLevel(0)
    await expect(reading).toHaveText('−∞ dB')
    await page.evaluate(()=>document.fonts.ready)
    const initial=await widths()
    await updateLevel(1)
    await expect(reading).toHaveText('+10.0 dB')
    expect(await widths()).toEqual(initial)
  } finally {
    await updateLevel(state.values[path])
  }

  const tabs=page.getByRole('tablist',{name:'Channel sections'})
  await expect(tabs.getByRole('tab')).toHaveText(['Config','Gate','EQ','Comp','Sends'])
  const selected=tabs.getByRole('tab',{selected:true})
  await expect(selected).toHaveText('EQ')
  for(const [key,name] of [['ArrowLeft','Gate'],['Home','Config'],['ArrowLeft','Sends'],['ArrowRight','Config'],['End','Sends']]) {
    await selected.press(key)
    await expect(selected).toBeFocused()
    await expect(page.getByRole('tabpanel',{name,exact:true})).toBeVisible()
  }
  await page.getByLabel('Selected strip').selectOption('/bus/1')
  await expect(tabs.getByRole('tab')).toHaveText(['Config','EQ','Comp'])
  await expect(selected).toHaveText('Config')
  await page.getByLabel('Selected strip').selectOption('/dca/1')
  await expect(tabs.getByRole('tab')).toHaveText(['Config'])
  expect(await page.locator('.workspace').evaluate(el=>el.scrollWidth<=el.clientWidth)).toBe(true)
})

test('Scene diff and recall',async({page})=>{
  await start(page)
  const mute=button(page,'Mute Snare')
  const initial=await mute.getAttribute('aria-pressed')
  await button(page,'Scenes').click()
  await page.getByLabel('Scene name').fill('Rehearsal')
  await button(page,'Save mix').click()
  await expect(page.getByText('Current mix matches this scene.')).toBeVisible()
  await button(page,'Mixer').click()
  await mute.click()
  await expect(mute).toHaveAttribute('aria-pressed',String(initial!=='true'))
  await button(page,'Scenes').click()
  await button(page,'Rehearsal').click()
  page.once('dialog',d=>d.accept())
  await button(page,'Recall 1 changes').click()
  await expect(page.getByText('Current mix matches this scene.')).toBeVisible()
  await button(page,'Mixer').click()
  await expect(mute).toHaveAttribute('aria-pressed',initial!)
})

test('Phone layout and local layers',async({browser},info)=>{
  const page=await browser.newPage({viewport:{width:390,height:844},hasTouch:true,isMobile:true})
  await start(page)
  await expect(button(page,'Mute Kick')).toBeInViewport()
  await expect(page.locator('aside.master')).toBeInViewport()
  await expect(button(page,'Mute Guitar')).not.toBeInViewport()
  expect((await page.getByRole('article').first().boundingBox())!.width).toBeGreaterThan(110)
  await page.screenshot({path:info.outputPath('phone.png')})
  await button(page,'Custom layer').tap()
  await page.getByLabel('Layer name').fill('Test')
  await button(page,'Bass').tap()
  await button(page,'Save layer').tap()
  await expect(page.getByRole('article')).toHaveCount(2)
  await page.reload()
  await button(page,'Test').tap()
  await expect(button(page,'Mute Bass')).toBeInViewport()
  await button(page,'Analyzer').tap()
  await button(page,'Master strip').tap()
  await expect(page.getByRole('dialog').getByRole('slider',{name:'Main LR level'})).toBeInViewport()
  await button(page,'Close master strip').tap()
  await page.close()
})

test('Phone layout · small menus leave room for labels and a centered arrow',async({page})=>{
  await start(page)
  const checkMenu=async(name:string)=>{
    const menu=page.getByRole('combobox',{name}).first()
    await expect(menu).toBeVisible()
    const layout=await menu.evaluate(async (el:HTMLSelectElement)=>{
      await document.fonts.ready
      const style=getComputedStyle(el)
      const ctx=document.createElement('canvas').getContext('2d')!
      ctx.font=[style.fontWeight,style.fontSize,style.fontFamily].join(' ')
      const width=el.clientWidth-parseFloat(style.paddingLeft)-parseFloat(style.paddingRight)
      return {
        centered:style.backgroundImage!=='none' && style.backgroundPositionY==='50%',
        clipped:[...el.options].filter(o=>ctx.measureText(o.label).width>width+1).map(o=>o.label)
      }
    })
    expect(layout,name).toEqual({centered:true,clipped:[]})
  }
  await checkMenu('Sends on faders')
  await button(page,'Settings').click()
  await checkMenu('Peak hold')
  await checkMenu('Clip alert')
  await button(page,'Routing').click()
  await button(page,'Outputs').click()
  await checkMenu('Source')
  await checkMenu('Tap')
  await button(page,'Effects').click()
  await button(page,'Edit FX 2 Stereo Delay').click()
  await checkMenu('FX 2 Mode')
})

test('Set a precise fader level and check studio tools',async({page})=>{
  await start(page)
  await button(page,'Set Kick level in dB').click()
  const editor=page.getByRole('dialog')
  await editor.getByRole('spinbutton').fill('-18')
  await button(page,'Apply level').click()
  await expect(button(page,'Set Kick level in dB')).toContainText('-18.0')
  await button(page,'Routing').click()
  await button(page,'Studio').click()
  await expect(page.getByRole('heading',{name:'Stereo send builder'})).toBeVisible()
  await expect(page.getByRole('heading',{name:'Gain staging'})).toBeVisible()
  await expect(page.getByRole('button',{name:'Replace sends'})).toBeDisabled()
})

test('Pairing accepts grouped terminal codes and recovers from expired codes', async ({page},info)=>{
  let paired = false
  const attempts:string[] = []
  await page.route('**/api/state', async route=>{
    if(!paired) return route.fulfill({status:401,json:{error:'Pair this device'}})
    const state = await (await route.fetch()).json()
    await route.fulfill({json:{...state,demo:false,mixer_ip:'192.0.2.10'}})
  })
  await page.route('**/api/pair', async route=>{
    const {code} = route.request().postDataJSON()
    attempts.push(code)
    paired = code === '12345678'
    await route.fulfill({status:paired?200:401,json:{}})
  })
  await page.goto('/')
  const field=page.getByLabel('Pairing code')
  await expect(page.getByText('xr-mix pair',{exact:true})).toBeVisible()
  await page.screenshot({path:info.outputPath('pairing.png')})
  await field.fill('12')
  await button(page,'Connect').click()
  await expect(field).toBeVisible()
  expect(attempts).toEqual([])
  await field.fill('12345679')
  await button(page,'Connect').click()
  await expect(page.getByRole('alert')).toContainText('Invalid or expired')
  await field.fill('1234 5678')
  await expect(page.getByRole('alert')).toHaveCount(0)
  await field.press('Enter')
  await expect(button(page,'Mute Kick')).toBeEnabled()
  expect(attempts).toEqual(['12345679','12345678'])
  await button(page,'Settings').click()
  await expect(page.getByText('192.0.2.10',{exact:true})).toBeVisible()
  await expect(page.getByText('serve --choose',{exact:true})).toBeVisible()
})
