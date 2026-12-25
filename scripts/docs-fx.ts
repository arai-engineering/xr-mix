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

      // Fit both Combinator banks vertically and all 31 EQ bands plus master horizontally.
      const width = designs[id].archetype === 'eq-graphic' ? 2000 : 1440
      await page.setViewportSize({ width, height: 2000 })
      await panel.getByRole('heading', { name, level: 2, exact: true }).waitFor()
      await panel.locator('[data-param] :disabled').first().waitFor({ state: 'hidden' })
      const fits = await panel.evaluate(async plate => {
        await document.fonts.ready
        // Let the responsive banks and fader count settle after ResizeObserver.
        await new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)))
        const area = plate.closest('.workspace')!.getBoundingClientRect()
        const bounds = plate.getBoundingClientRect()
        return bounds.top >= area.top && bounds.bottom <= area.bottom &&
          [plate, ...plate.querySelectorAll('.bands')].every(el => el.scrollWidth <= el.clientWidth)
      })
      assert(fits, `Clipped FX panel: ${name}`)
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
