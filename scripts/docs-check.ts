import assert from 'node:assert/strict'
import { join } from 'node:path'
import { readdirSync, readFileSync } from 'node:fs'
import type { Browser } from '../web/node_modules/@playwright/test'
import { effects } from '../web/src/effects'
import { tour } from './docs-tour'
import { reference } from './docs-references'

// Use a project subpath to catch links that accidentally depend on the domain root.
function preview(output: string, port = 0) {
  return Bun.serve({
    hostname: '127.0.0.1', port,
    async fetch(request) {
      const match = new URL(request.url).pathname.match(/^\/xr-mix\/((?:screens\/)?[\w-]+\.\w+)?$/)
      if (match) {
        const file = Bun.file(join(output, match[1] || 'index.html'))
        if (await file.exists()) return new Response(file)
      }
      return new Response('Not found', { status: 404 })
    }
  })
}

if (import.meta.main) {
  const server = preview('target/docs-site', 8790)
  console.log(`Preview at ${server.url}xr-mix/`)
}

export async function check(output: string, browser: Browser) {
  const pages = [
    ...tour.map((v, i) => ({ name:v.title, file:i ? v.slug : 'index', image:v.slug })),
    ...effects.map((e, id) => {
      const file = 'fx-' + String(id).padStart(2, '0')
      return { name:e.name, file, image:file }
    })
  ]
  assert.deepEqual(readdirSync(join(output,'screens')).sort(), pages.map(p => p.image + '.png').sort())
  const files = readdirSync(output)
  assert.equal(files.filter(f => f.endsWith('.html')).length, pages.length + 2)
  for (const file of files.filter(f => f.endsWith('.html'))) {
    const html = readFileSync(join(output, file), 'utf8')
    for (const [, href] of html.matchAll(/(?:href|src)="([^"]+)"/g)) {
      if (href.startsWith('https://')) continue
      if (href.startsWith('#')) assert(html.includes(`id="${href.slice(1)}"`), `Missing anchor ${href}`)
      else assert(await Bun.file(join(output, href.split('?')[0])).exists(), `Broken link ${href} in ${file}`)
    }
  }
  const server = preview(output)
  const baseURL = `${server.url}xr-mix/`
  try {
    const page = await browser.newPage({ baseURL, viewport: { width:390, height:844 } })
    page.setDefaultTimeout(7500)
    const errors: string[] = []
    page.on('pageerror', e => errors.push(e.message))
    page.on('request', r => { if (!r.url().startsWith(baseURL)) errors.push(r.url()) })
    page.on('response', r => { if (r.status() >= 400) errors.push(r.url()) })
    page.on('websocket', ws => errors.push(ws.url()))
    const visit = async (file: string) => {
      await page.goto(file + '.html')
      const broken = await page.evaluate(async () => {
        await document.fonts.ready
        return document.documentElement.scrollWidth > innerWidth ||
          [...document.links].some(link => link.host === location.host && !link.pathname.startsWith('/xr-mix/'))
      })
      assert(!broken, `Overflow or incorrect path on ${file}`)
    }
    for (const [i, p] of pages.entries()) {
      await visit(p.file)
      assert.equal(await page.locator('h1').innerText(), p.name)
      assert.equal(await page.locator('.screen img').getAttribute('src'), 'screens/' + p.image + '.png')
      assert(await page.locator('.screen img').evaluate(img => (img as HTMLImageElement).naturalWidth > 0))
      if (i >= tour.length) {
        const id = i - tour.length
        assert.equal(await page.locator('tbody tr').count(), effects[id].params.length)
        assert.equal((await page.locator('.reference strong').innerText()).trim(), reference(id).device)
      }
    }
    await page.locator('.browse').click()
    await page.locator('#chapters a[aria-current]').waitFor()
    await page.locator('.screen').click()
    await page.getByRole('button', { name:'Actual size' }).click()
    await page.locator('.canvas.actual img').waitFor()
    await page.keyboard.press('Escape')

    await visit('catalog')
    assert.equal(await page.locator('[data-id]').count(), effects.length)
    await page.getByLabel('Filter algorithms').fill('Fairchild')
    assert.deepEqual(await page.locator('.card:visible').evaluateAll(cards => cards.map(c => c.getAttribute('data-id'))), ['41','42','43'])
    await page.getByRole('link',{ name:'By device' }).click()
    await page.locator('.device:visible').first().waitFor()
    assert.equal(await page.locator('.device a:visible').count(), 3)
    await page.getByLabel('Filter algorithms').fill('')
    assert.equal(await page.locator('.device a:visible').count(), effects.length)
    await page.getByLabel('Category').selectOption('eq')
    assert.equal(await page.locator('.device a:visible').count(), effects.filter(f => f.family === 'eq').length)
    await page.getByLabel('Filter algorithms').fill('ID 07')
    await page.locator('.empty').waitFor()

    await page.setViewportSize({width:1280, height:900})
    await visit('index')
    await page.keyboard.press('/')
    await page.getByLabel('Search terms').fill('1176')
    await page.keyboard.press('Enter')
    await page.waitForURL('**/fx-46.html')
    await visit('catalog')
    await page.locator('.card img').evaluateAll(images => {
      for (const img of images) img.setAttribute('loading', 'eager')
    })
    await page.waitForFunction(() => [...document.querySelectorAll<HTMLImageElement>('.card img')]
      .every(img => img.complete && img.naturalWidth))
    assert.deepEqual(errors, [])
    console.log(`Verified ${tour.length} console views and ${effects.length} algorithms, search, filters, and screenshot zoom`)
  } finally {
    await server.stop(true)
  }
}
