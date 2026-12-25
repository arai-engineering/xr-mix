import assert from 'node:assert/strict'
import { join } from 'node:path'
import type { Page } from '../web/node_modules/@playwright/test'
import { effects } from '../web/src/effects'
import { designs } from '../web/src/fxDesign'

// The caller opens the Mixer in a fresh, isolated simulator.
export async function captureEffects(page: Page, destination: string) {
  const viewport = page.viewportSize()
  await page.getByRole('button', { name: 'Effects', exact: true }).click()
  const panel = page.locator('section[data-archetype]')
  await panel.getByText('Demo', { exact: true }).waitFor()
  const selectors = page.getByLabel('Algorithm', { exact: true })
  const initial = await selectors.evaluateAll(slots => slots.map(slot => Number((slot as HTMLSelectElement).value)))

  try {
    // Capture the four illustrative demo settings before replacing any slot.
    for (const id of new Set([...initial, ...effects.keys()])) {
      const { name, params } = effects[id]
      const slot = initial.indexOf(id) + 1
      if (slot) {
        await page.getByRole('button', { name: `Edit FX ${slot} ${name}`, exact: true }).click()
      } else {
        page.once('dialog', dialog => dialog.message() === `Replace FX 1 with ${name}? This resets the effect.`
          ? dialog.accept() : dialog.dismiss())
        await selectors.first().selectOption(String(id))
      }

      // Give all 31 EQ bands and the five Combinator strips room side by side.
      const wide = ['eq-graphic', 'dynamics-multiband'].includes(designs[id].archetype)
      const width = wide ? 2000 : 1440
      await page.setViewportSize({ width, height: 1200 })
      await panel.getByRole('heading', { name, level: 2, exact: true }).waitFor()
      await panel.locator('[data-param] :disabled').first().waitFor({ state: 'hidden' })
      // Font metrics and scrollbar widths differ between desktop and CI.
      // Measure the entire scrollable workspace after the responsive layout settles.
      const height = await panel.evaluate(async plate => {
        await document.fonts.ready
        await new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)))
        const workspace = plate.closest('.workspace')!
        return innerHeight + workspace.scrollHeight - workspace.clientHeight
      })
      if (height > 1200) await page.setViewportSize({ width, height: height + 32 })
      const bounds = await panel.evaluate(async plate => {
        const workspace = plate.closest('.workspace')!
        workspace.scrollTop = 0
        await new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)))
        const area = workspace.getBoundingClientRect()
        const bounds = plate.getBoundingClientRect()
        const overflow = Math.max(...[plate, ...plate.querySelectorAll('.bands')].map(el => el.scrollWidth - el.clientWidth))
        return { top: bounds.top - area.top, bottom: area.bottom - bounds.bottom, overflow }
      })
      assert(bounds.top >= 0 && bounds.bottom >= 0 && bounds.overflow <= 0,
        `Clipped FX panel: ${name} ${JSON.stringify(bounds)}`)
      assert.equal(await panel.locator('[data-param]:visible').count(), params.length, name)
      await panel.screenshot({
        path: join(destination, `fx-${String(id).padStart(2, '0')}.png`),
        animations: 'disabled'
      })
    }
  } finally {
    if (viewport) await page.setViewportSize(viewport)
  }
}
