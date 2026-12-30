import {expect, test} from '@playwright/test'

test('Phone layout · backup recovery makes a local scene before selective recall',async({page})=>{
  const button=(name:string)=>page.getByRole('button',{name,exact:true})
  const state=async()=>await (await page.request.get('/api/state')).json()
  await page.goto('/')
  await button('Scenes').click()
  await page.getByText('Backup and recovery',{exact:true}).click()
  const download=page.waitForEvent('download')
  await button('Download backup').click()
  const file=await download
  expect(file.suggestedFilename()).toMatch(/^xr-mix-backup-demo-/)
  const before=await state()
  const key='/ch/01/eq/on'
  const edit=async(value:number)=>page.request.post('/api/command',{data:{action:'set',changes:[{path:key,value}]}})
  const name='From backup'
  page.on('dialog',d=>d.accept())
  try{
    await edit(1-before.values[key])
    await page.getByLabel('Backup JSON').setInputFiles(await file.path())
    await page.getByLabel('Recovery scene name').fill(name)
    await button('Create recovery scene').click()
    await expect(button('Recall 1 changes')).toBeEnabled()
    expect((await state()).values[key]).toBe(1-before.values[key])
    await button('Recall 1 changes').click()
    await expect(page.getByText('Current mix matches this scene.')).toBeVisible()
    expect((await state()).values[key]).toBe(before.values[key])
  }finally{
    await edit(before.values[key])
    await page.request.post('/api/command',{data:{action:'delete',name,confirm:true}})
  }
})
