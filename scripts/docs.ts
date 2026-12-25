// Run from the repository root after building web/dist and cargo build --locked.
import assert from 'node:assert/strict'
import { mkdirSync, mkdtempSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'
import { chromium, type Browser } from '../web/node_modules/@playwright/test/index.js'
import { captureConsole } from './docs-console'
import { captureEffects } from './docs-fx'
import { render } from '../docs/site/render'
import { check } from './docs-check'

const output = resolve('target/docs-site')
const images = join(output, 'screens')
mkdirSync(images, { recursive: true })

async function capture(browser: Browser) {
  // Always start our own demo with a fresh profile and no inherited mixer settings.
  const home = mkdtempSync(join(tmpdir(), 'xr-docs-'))
  const binary = resolve('target/debug', process.platform === 'win32' ? 'xr-mix.exe' : 'xr-mix')
  const demo = Bun.spawn([binary, '--home', home, 'serve', '--demo', '--no-tui', '--listen', '127.0.0.1:0'], {
    cwd: home, stdout: 'pipe', stderr: 'inherit',
    env: { HOME: home, USERPROFILE: home, SystemRoot: process.env.SystemRoot, TEMP: home, TMP: home }
  })
  const timeout = setTimeout(() => demo.kill('SIGKILL'), 120_000)
  try {
    let output = ''
    let url: string | undefined
    for await (const chunk of demo.stdout) {
      output += new TextDecoder().decode(chunk)
      url = output.match(/XR Mix (http:\/\/127\.0\.0\.1:\d+\/)/)?.[1]
      if (url) break
    }
    assert(url && (await (await fetch(url + 'api/state')).json()).demo === true, 'Expected a local simulator')
    const page = await browser.newPage({ viewport: { width: 1440, height: 1000 } })
    try {
      await page.goto(url)
      await page.locator('button[aria-label="Mute Kick"]:enabled').waitFor()
      console.log('Capturing console views')
      await captureConsole(page, images)
      console.log('Capturing FX panels')
      await captureEffects(page, images)
    } finally {
      await page.close()
    }
  } finally {
    clearTimeout(timeout)
    demo.kill()
    await demo.exited
    rmSync(home, { recursive: true, force: true, maxRetries: 5 })
  }
}

const browser = await chromium.launch()
try {
  // Reuse local captures when iterating on the manual's copy or layout.
  if (!process.argv.includes('--reuse-screens')) await capture(browser)
  console.log('Generating and checking the static manual')
  render(output)
  await check(output, browser)
} finally {
  await browser.close()
}
