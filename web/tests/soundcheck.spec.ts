import { expect, test, type WebSocketRoute } from '@playwright/test'

test('Phone layout · soundcheck holds input peaks and detects uneven stereo pairs without writes', async ({page})=>{
  // Use the simulator's channel names and links, then supply exact meter frames.
  await page.clock.install({time:new Date('2026-01-01T00:00:00Z')})
  await page.clock.pauseAt(new Date('2026-01-01T00:01:00Z'))
  await page.route('**/api/state',async route=>{
    const state = await (await route.fetch()).json()
    await route.fulfill({json:{...state,meters:{}}})
  })
  let socket!:WebSocketRoute
  await page.routeWebSocket('**/ws',ws=>{socket=ws})
  const writes:string[]=[]
  await page.route('**/api/command',route=>{
    writes.push(route.request().postData()??'')
    return route.abort()
  })

  await page.goto('/')
  const button=(name:string)=>page.getByRole('button',{name,exact:true})
  await expect(button('Mute Kick')).toBeEnabled()
  await button('Lock console').click()
  await button('Routing').click()
  await button('Studio').click()
  await expect(page.getByText('No studio profile loaded.')).toBeVisible()
  const check=page.getByRole('region',{name:'Soundcheck'})
  const strip=(name:string)=>check.getByRole('button',{name:new RegExp(name)})
  const start=button('Start 15 s soundcheck')
  const levels=Array<number>(40).fill(-18)
  const send=()=>socket.send(JSON.stringify({meters:{1:levels}}))
  await expect(start).toBeDisabled()
  send()
  await expect(strip('Kick')).toContainText('-18.0')
  await start.click()
  await expect(check.getByRole('status')).toHaveText('Measuring input peaks')
  levels.splice(0,10,-55,-3,-30,0,-13,-21,-18,-18,-128,-17)
  for (let second=0;second<15;second++) {
    levels[2]=-30+second
    send()
    // Wait for this particular frame before advancing the browser's clock.
    await expect(strip('Hi-hat')).toContainText(levels[2].toFixed(1))
    await page.clock.fastForward(1000)
  }
  await expect(check.getByRole('status')).toContainText('peaks held')
  await expect(check).toContainText('1 with no signal · 1 weak · 2 near clip')
  await expect(strip('Kick')).toContainText('Weak -55.0')
  await expect(strip('Snare')).toContainText('Hot -3.0')
  await expect(strip('Toms')).toContainText('CLIP 0.0')
  await expect(strip('Keys L')).toContainText('No signal')
  await expect(check).toContainText('05–06 · R lower by 8.0 dB')
  await expect(check).toContainText('09–10 · L missing')
  expect(await check.evaluate(section=>section.scrollWidth<=section.clientWidth)).toBe(true)

  levels.fill(-12)
  send()
  await page.clock.fastForward(200)
  await expect(strip('Kick')).toContainText('Weak -55.0')
  await button('Reset').click()
  send()
  await expect(strip('Kick')).toContainText('-12.0')
  await expect(check).not.toContainText('Check stereo peaks')

  await start.click()
  await page.clock.fastForward(1600)
  await expect(start).toBeDisabled()
  await expect(check.getByRole('status')).toContainText('interrupted')
  await expect(check).not.toContainText('with no signal')
  send()
  await start.click()
  socket.send(JSON.stringify({connected:false,meters:{}}))
  await expect(start).toBeDisabled()
  await expect(check.getByRole('status')).toContainText('interrupted')
  expect(writes).toEqual([])
})
