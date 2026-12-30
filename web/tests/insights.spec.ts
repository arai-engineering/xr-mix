import { expect,test,type Page,type WebSocketRoute } from '@playwright/test'

const button=(page:Page,name:string)=>page.getByRole('button',{name,exact:true})
const fits=(page:Page)=>page.locator('.workspace').evaluate(el=>el.scrollWidth<=el.clientWidth)

test('Phone layout · rolling insights follow the server without adjusting the mixer',async({page},info)=>{
  const writes:string[]=[]
  page.on('request',req=>{if(req.url().endsWith('/api/command'))writes.push(req.postData()??'')})
  await page.goto('/')
  await expect(button(page,'Mute Kick')).toBeEnabled()
  await button(page,'Lock console').click()
  await button(page,'Insights').click()
  await expect(page.getByRole('heading',{name:'Input history'})).toBeVisible()
  await expect(page.getByRole('region',{name:'Meter coverage'})).toContainText('Dynamics')
  await expect(page.getByRole('img',{name:'Input peaks by second in dBFS'})).toBeVisible()
  await button(page,'30 s').click()
  await expect(page.getByText('Current and preceding 30 s windows')).toBeVisible()
  await button(page,'Inspect 02 Snare').click()
  await expect(page.getByLabel('Inspect input')).toHaveValue('2')
  await expect(button(page,'Export report')).toBeEnabled()
  expect(await fits(page)).toBe(true)
  await page.screenshot({path:info.outputPath('insights.png')})
  await button(page,'Open analyzer').click()
  await expect(page.getByLabel('RTA decay')).toBeDisabled()
  await button(page,'View history').click()
  await expect(page.getByRole('heading',{name:'Spectrum history'})).toBeVisible()
  expect(writes).toEqual([])
})

test('Exports evidence and clears obsolete or failed reports',async({page})=>{
  let failed=false
  let stale=false
  await page.route('**/api/analysis?*',async route=>{
    if(failed)return route.fulfill({status:503,json:{error:'No data'}})
    const data=await (await route.fetch()).json()
    if(stale)data.generation=-1
    data.inputs[0].peak_dbfs=-2
    data.inputs[0].previous_peak_dbfs=-12
    data.inputs[0].series_dbfs=[null,...Array(14).fill(-2)]
    data.findings=[{channel:1,code:'low_headroom',severity:'warning',confidence:'measured',evidence:'Input 1 reached -2.0 dBFS.',
      advice:'Check levels.',limitation:'Brief peaks can be missed.'}]
    data.review_options=[{channel:1,evidence:'Heavy reduction.',suggestion:'Compare thresholds.',limitation:'Listen first.'}]
    await route.fulfill({json:data})
  })
  await page.goto('/')
  await button(page,'Insights').click()
  await expect(page.getByText('Input 1 reached -2.0 dBFS.')).toBeVisible()
  await expect(page.getByText('Measured',{exact:true})).toBeVisible()
  await expect(page.getByText('Compare thresholds.')).toBeVisible()
  await expect(button(page,'Inspect 01 Kick')).toContainText('+10.0')
  const download=page.waitForEvent('download')
  await button(page,'Export report').click()
  const file=await download
  expect(file.suggestedFilename()).toMatch(/^xr-mix-demo-.*\.json$/)
  let contents=''
  for await (const chunk of await file.createReadStream()) contents+=chunk
  const saved=JSON.parse(contents)
  expect(saved).toMatchObject({demo:true,seconds:15,received_at:expect.any(String)})
  expect(saved.inputs[0].series_dbfs[0]).toBeNull()
  expect(saved.findings[0].limitation).toBe('Brief peaks can be missed.')
  expect(saved.review_options[0].suggestion).toBe('Compare thresholds.')
  stale=true
  await expect(page.getByRole('status')).toContainText('Synchronizing readings')
  await expect(button(page,'Export report')).toBeDisabled()
  await expect(page.getByText('Compare thresholds.')).toHaveCount(0)
  failed=true
  await button(page,'60 s').click()
  await expect(page.getByRole('status')).toContainText('Telemetry unavailable')
  await expect(page.getByText('Compare thresholds.')).toHaveCount(0)
  await expect(button(page,'Export report')).toBeDisabled()
})

test('Phone layout · compares compatible local readings without importing advice or writing',async({page})=>{
  const writes:string[]=[]
  page.on('request',req=>{if(req.method()!=='GET')writes.push(req.url())})
  const live=await (await page.request.get('/api/analysis?seconds=15')).json()
  const ready={status:'ready',coverage_pct:99,frames:280,age_ms:23}
  live.banks.levels=live.banks.dynamics=ready
  for(const row of live.inputs)Object.assign(row,{peak_dbfs:-7,typical_dbfs:-20,reduction_db:4})
  await page.route('**/api/analysis?*',route=>{
    const seconds=Number(new URL(route.request().url()).searchParams.get('seconds'))
    return route.fulfill({json:{...live,seconds}})
  })
  await page.goto('/')
  await button(page,'Insights').click()
  await expect(button(page,'Compare report')).toBeEnabled()
  const saved=structuredClone(live)
  saved.received_at='2026-01-01T10:00:00.000Z'
  Object.assign(saved.inputs[0],{peak_dbfs:-10,typical_dbfs:-19,reduction_db:2})
  saved.inputs[1].name='Different name'
  saved.inputs[2].input_source=(live.inputs[2].input_source+1)%16
  saved.findings=[{evidence:'Untrusted file text'}]
  const compare=(text=JSON.stringify(saved))=>page.getByLabel('Baseline file').evaluate((input:HTMLInputElement,contents:string)=>{
    const transfer=new DataTransfer()
    transfer.items.add(new File([contents],'report.json',{type:'application/json'}))
    input.files=transfer.files
    input.dispatchEvent(new Event('change',{bubbles:true}))
  },text)
  const panel=page.getByRole('region',{name:'Saved report comparison'})
  await compare()
  for(const delta of ['+3.0 dB','-1.0 dB','+2.0 dB'])await expect(panel).toContainText(delta)
  await expect(page.getByText('Untrusted file text')).toHaveCount(0)
  expect(await fits(page)).toBe(true)
  for(const input of ['2','3']){
    await page.getByLabel('Inspect input').selectOption(input)
    await expect(panel).toContainText('Cannot compare this channel')
    await expect(panel).not.toContainText('Peak change')
  }
  await page.getByLabel('Inspect input').selectOption('1')
  await button(page,'Clear comparison').click()
  await expect(panel).toHaveCount(0)
  await compare(' '.repeat(1_000_001))
  await expect(page.getByRole('alert')).toContainText('up to 1 MB')
  await compare(JSON.stringify({...saved,model:'other'}))
  await expect(page.getByRole('alert')).toContainText('same model')
  await compare(JSON.stringify({...saved,banks:{levels:{...ready,status:'stale'}}}))
  await expect(page.getByRole('alert')).toContainText('ready level bank')
  await compare(JSON.stringify({...saved,inputs:[{...saved.inputs[0],peak_dbfs:'-7'},...saved.inputs.slice(1)]}))
  await expect(page.getByRole('alert')).toContainText('Invalid report')
  await compare()
  await expect(panel).toContainText('+3.0 dB')
  await button(page,'30 s').click()
  await expect(page.getByText('Current and preceding 30 s windows')).toBeVisible()
  await expect(panel).toHaveCount(0)
  expect(writes).toEqual([])
})

test('Phone layout · routing exposes unknown assignments and drops disconnected paths',async({page},info)=>{
  let socket!:WebSocketRoute
  await page.routeWebSocket('**/ws',ws=>{socket=ws})
  await page.goto('/')
  await expect(button(page,'Mute Kick')).toBeEnabled()
  await button(page,'Routing').click()
  await button(page,'Monitor').click()
  await expect(button(page,'Mono')).toBeEnabled()
  await expect(page.getByLabel('Dim attenuation')).toBeEnabled()
  await button(page,'Signal flow').click()
  const flow=page.getByRole('region',{name:'Signal flow'})
  await expect(flow).toContainText('AUX 1')
  await page.getByLabel('Trace source').selectOption('/ch/02')
  socket.send(JSON.stringify({removed:['/ch/02/mix/01/tap','/routing/aux/02/src']}))
  await expect(flow).toContainText('Tap unknown')
  await expect(flow).toContainText('Unknown output sources · AUX 2')
  expect(await fits(page)).toBe(true)
  await page.screenshot({path:info.outputPath('signal-flow.png')})
  socket.send(JSON.stringify({connected:false}))
  await expect(flow).toContainText('Waiting for the current routing')
  await expect(flow).not.toContainText('AUX 1')
})
