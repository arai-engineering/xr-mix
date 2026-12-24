// Rust also supports builds without Bun or web/dist. Keep just the OSC wire
// types in source control. Zero means normalized float, N means integer 0..N-1.
import { effects } from '../web/src/effects'
const rows = effects.map(effect => JSON.stringify(effect.params.map(p => p.options?.length ?? 0)))
const file = Bun.file(new URL('../src/fx-types.json',import.meta.url))
const data = '[\n  ' + rows.join(',\n  ') + '\n]\n'
if (process.argv.includes('--check')) {
  if (!await file.exists() || (await file.text()).replaceAll('\r\n','\n') !== data) {
    throw new Error('FX types changed. Run bun scripts/fx-types.ts and commit src/fx-types.json.')
  }
} else {
  await Bun.write(file,data)
}
