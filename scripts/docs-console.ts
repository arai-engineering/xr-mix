import assert from 'node:assert/strict'
import { join } from 'node:path'
import type { Page, WebSocketRoute } from '../web/node_modules/@playwright/test'

// Use the simulator's console and state. Isolate illustrative changes in a
// separate browser context so no mixer writes, invitations or tokens are needed.
export async function captureConsole(source: Page, destination: string) {
  const { origin, hostname } = new URL(source.url())
  assert.equal(hostname, '127.0.0.1')
  const demo = await (await source.request.get(origin + '/api/state')).json()
  assert(demo.demo && demo.session.id === 'demo' && !demo.profile)
  const desktop = { width: 1440, height: 1000 }
  const phone = { width: 390, height: 844 }
  const page = await source.context().browser()!.newPage({ viewport: desktop, baseURL: origin, timezoneId: 'UTC' })
  const button = (name: string) => page.getByRole('button', { name, exact: true })
  const save = async (name: string, view = page) => {
    await view.mouse.move(0, 0)
    await view.evaluate(() => document.fonts.ready)
    await view.screenshot({ path: join(destination, name + '.png'), animations: 'disabled' })
  }
  try {
    // Let the actual demo waterfall fill while capturing the other pages.
    await source.getByRole('button', { name: 'Analyzer', exact: true }).click()
    await page.clock.install({ time: new Date('2026-01-01T10:00:00Z') })
    await page.clock.pauseAt(new Date('2026-01-01T10:01:00Z'))
    let socket!: WebSocketRoute
    await page.routeWebSocket('**/ws', ws => { socket = ws })
    await page.route('**/api/**', route => {
      const request = route.request()
      const path = new URL(request.url()).pathname
      if (path === '/api/state') return route.fulfill({ json: {
        ...demo, scenes: ['Soundcheck mix'], agents: ['Stage assistant', 'Soundcheck advisor'], activity: [],
        pending: [], viewers: [], reviewers: ['Soundcheck advisor'], armed: false
      } })
      if (path === '/api/sessions' && request.method() === 'GET') {
        return route.fulfill({ json: { sessions: [], lan: false, url: 'http://127.0.0.1:8787/' } })
      }
      if (path === '/api/command' && request.postDataJSON().action === 'scene') {
        return route.fulfill({ json: { '/ch/01/mix/fader': 0.75, '/ch/02/mix/on': 0, '/ch/07/mix/pan': 0.55 } })
      }
      // Simulate one confirmed EQ switch in this tab for A/B and undo.
      if (path === '/api/command' && request.postDataJSON().action === 'set') {
        const key = '/ch/01/eq/on'
        const values = { [key]: 1 - demo.values[key] }
        assert.deepEqual(request.postDataJSON().changes, [{ path: key, value: values[key] }])
        socket.send(JSON.stringify({ values }))
        return route.fulfill({ json: {
          epoch: demo.epoch, before_values: { [key]: demo.values[key] }, applied_values: values
        } })
      }
      return route.abort()
    })
    await page.goto('/')
    await page.locator('button[aria-label="Mute Kick"]:enabled').waitFor()
    for (const [layer, name] of [
      ['1–8', 'inputs'], ['9–16', 'inputs-9'], ['All', 'all'], ['Returns', 'returns'],
      ['Buses', 'buses'], ['FX sends', 'fx-sends'], ['DCAs', 'dcas']
    ]) {
      // Give all sixteen strips room on the All bank.
      await page.setViewportSize(layer === 'All' ? { ...desktop, width: 2100 } : desktop)
      await button(layer).click()
      await save('mixer-' + name)
    }
    await button('1–8').click()
    const sends = page.getByLabel('Sends on faders')
    await sends.selectOption('1')
    await save('mixer-sends-on-faders')
    await sends.selectOption('0')
    await button('Custom layer').click()
    await page.getByLabel('Layer name').fill('Rhythm section')
    for (const label of ['Kick', 'Snare', 'Bass']) await button(label).click()
    await save('mixer-layers')
    await button('Close').click()
    await button('Set Kick level in dB').click()
    await page.getByRole('spinbutton').fill('-6')
    await save('mixer-level')
    await button('Cancel').click()
    await page.setViewportSize(phone)
    await save('mixer-phone')
    await page.setViewportSize(desktop)
    await button('EQ for Kick').click()
    for (const name of ['Config', 'Gate', 'EQ', 'Comp', 'Sends']) {
      await page.getByRole('tab', { name, exact: true }).click()
      await save('channel-' + name.toLowerCase())
    }
    await page.getByRole('tab', { name: 'EQ' }).click()
    await button('A/B & presets').click()
    await button('Capture A').click()
    await page.getByLabel('Preset name').fill('Kick EQ')
    await button('Save preset').click()
    await button('Close processing').click()
    await button('EQ').click()
    await button('EQ').and(page.locator('[aria-pressed="' + !demo.values['/ch/01/eq/on'] + '"]')).waitFor()
    await button('A/B & presets').click()
    await button('Capture B').click()
    await button('Review A').and(page.locator(':enabled')).waitFor()
    await save('channel-processing')
    await button('Close processing').click()
    await button('Mix history').click()
    await button('Undo').waitFor()
    await save('mix-history')
    await button('Close mix history').click()
    socket.send(JSON.stringify({ values: { '/ch/01/eq/on': demo.values['/ch/01/eq/on'] } }))
    await page.getByLabel('Selected strip').selectOption('/bus/1')
    await page.setViewportSize({ ...desktop, height: 760 })
    for (const [value, name] of [[1, 'graphic'], [2, 'true']] as const) {
      socket.send(JSON.stringify({ values: { '/bus/1/eq/mode': value } }))
      await page.getByRole('combobox', { name: 'Mode' }).locator('option:checked').filter({
        hasText: value === 1 ? 'Graphic' : 'True EQ'
      }).waitFor({ state: 'attached' })
      await save('channel-' + name + '-eq')
    }
    await page.setViewportSize(desktop)

    await button('Routing').click()
    for (const tab of ['Inputs', 'Outputs', 'Signal flow', 'Groups', 'Monitor', 'Studio']) {
      await button(tab).click()
      if (tab === 'Studio') {
        await page.setViewportSize({ ...desktop, height: 1280 })
        for (const instrument of ['Kick', 'Snare']) await page.getByRole('button', { name: new RegExp('^' + instrument + ' Live') }).click()
      }
      await save('routing-' + tab.toLowerCase().replaceAll(' ', '-'))
    }
    // Illustrate the linked pair without changing the simulator or applying the sends.
    const link = '/config/buslink/1-2'
    socket.send(JSON.stringify({ values: { [link]: 1 } }))
    await page.getByLabel('Kick send dB', { exact: true }).fill('-12')
    await page.getByLabel('Kick send tap', { exact: true }).selectOption('2')
    const pan = page.getByLabel('Snare send pan', { exact: true })
    await pan.fill('30')
    await pan.blur()
    await button('Update selected').and(page.locator(':enabled')).waitFor()
    await page.locator('.card').filter({ has: button('Update selected') }).screenshot({
      path: join(destination, 'routing-update.png'), animations: 'disabled'
    })
    socket.send(JSON.stringify({ values: { [link]: demo.values[link] } }))
    // Advance the actual browser soundcheck using example input frames.
    const check = page.getByRole('region', { name: 'Soundcheck' })
    await button('Start 15 s soundcheck').click()
    const levels = [-46, -3, -21, 0, -13, -21, -19, -11, -128, -17, -15, -12, -16, -18, -14, -15]
    for (let second = 0; second < 15; second++) {
      levels[2] = second - 31
      socket.send(JSON.stringify({ meters: { 1: levels } }))
      await check.getByRole('button', { name: /Hi-hat/ }).getByText(levels[2].toFixed(1)).waitFor()
      await page.clock.fastForward(1000)
    }
    await check.getByText('15 s complete · peaks held').waitFor()
    await check.screenshot({ path: join(destination, 'soundcheck.png'), animations: 'disabled' })
    socket.send(JSON.stringify({ meters: demo.meters }))
    await page.setViewportSize(desktop)

    await button('Scenes').click()
    await button('Soundcheck mix').click()
    await button('Recall 3 changes').waitFor()
    await page.getByText(/Hardware snapshots/).click()
    await save('scenes')
    await button('USB').click()
    await save('usb')
    await button('Agents').click()
    await save('agents')
    await button('Settings').click()
    await page.getByText('This computer only.').waitFor()
    await save('settings')
    const sessions = page.getByRole('region', { name: 'Sessions', exact: true })
    await sessions.getByLabel('Session name').fill('Alex’s monitor')
    await sessions.getByRole('combobox', { name: 'Role', exact: true }).selectOption('monitor')
    await sessions.getByRole('combobox', { name: 'Monitor bus' }).selectOption('1')
    await sessions.screenshot({ path: join(destination, 'sessions.png'), animations: 'disabled' })
    await button('Enter a code').click()
    await save('pairing')
    await button('Keep current session').click()
    socket.send(JSON.stringify({ session: { id: 'guest', role: 'monitor', name: 'Alex’s monitor', bus: 1 } }))
    await page.getByRole('heading', { name: 'Bus 1 · Drummer' }).waitFor()
    await save('monitor')
    await page.setViewportSize(phone)
    await save('monitor-phone')

    await source.waitForFunction(() => {
      const canvas = document.querySelector<HTMLCanvasElement>('canvas[aria-label="Spectrum history"]')!
      return canvas.height && canvas.getContext('2d')!.getImageData(0, canvas.height - 1, 1, 1).data[3] > 0
    })
    await save('analyzer', source)
    await source.getByRole('button', { name: 'Insights', exact: true }).click()
    await source.getByRole('region', { name: 'Meter coverage' }).getByText('ready', { exact: true }).first().waitFor()
    await source.setViewportSize({ ...desktop, height: 1440 })
    await save('insights', source)
    await source.setViewportSize(desktop)
    // FX compatibility depends on the wire types reported over the real demo socket.
    await source.getByRole('button', { name: 'Effects', exact: true }).click()
    await source.getByRole('heading', { name: 'Rich Plate' }).waitFor()
    await source.locator('[data-param] :disabled').first().waitFor({ state: 'hidden' })
    await save('fx-rack', source)
  } finally {
    await page.close()
    await source.getByRole('button', { name: 'Mixer', exact: true }).click()
  }
}
