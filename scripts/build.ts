import { $ } from 'bun'
import { resolve } from 'node:path'

const root = resolve(import.meta.dir, '..')
const web = resolve(root, 'web')
await $`bun install --frozen-lockfile`.cwd(web)
await $`bun scripts/fx-types.ts --check`.cwd(root)
await $`bun run build`.cwd(web)
// Link the MSVC runtime into Windows x64 downloads.
if (process.platform === 'win32' && process.arch === 'x64') {
  const key = 'CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS'
  process.env[key] = ((process.env[key] ?? '') + ' -C target-feature=+crt-static').trim()
}
await $`cargo build --locked --release --target-dir target`.cwd(root).env(process.env)
await $`bun scripts/check-bundle.ts`.cwd(root)
