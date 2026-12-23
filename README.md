# XR Mix

A local web console and MCP server for Behringer X AIR XR16 and XR16W mixers. One Rust process connects to the mixer over OSC/UDP, serves the embedded Svelte console and shares current state with authorized agents.

![Demo console with eight channel strips and the master bus](docs/console.png)

## Try the simulator

Install Rust 1.94 or later, Bun 1.3 and a native build toolchain including CMake. From the repository root run

```sh
(cd web && bun install --frozen-lockfile && bun run build)
cargo build --locked --release
./target/release/xr-mix serve --demo
```

Open [the console](http://127.0.0.1:8787/). The simulation runs entirely in memory. It generates meter readings, accepts control changes and supports multiple browsers. No packets go to a mixer. Rebuild the frontend before compiling Rust after UI changes.

## Start XR Mix

On macOS, double-click **XR Mix.command** in the project folder after building. It starts the terminal dashboard and opens the local browser console. The launcher uses `.local` for private data and loads `.local/profile.json` if present. Running it again while the local server is open prints a fresh pairing code in a second window.

To use the same setup from a shell, run these commands from the repository root. Omit the profile option if you haven't created one.

```sh
export XR_MIX_HOME="$PWD/.local"
./target/release/xr-mix discover
./target/release/xr-mix serve --profile .local/profile.json --open
```

Outside the launcher the default private directory is `~/.xr-mix`. Use the same `--home` or `XR_MIX_HOME` across commands for one mixer. Keep this directory private. It holds browser sessions, agent credentials, the last synchronized mixer IP, scenes and activity. Use separate directories for different rigs.

### Find a mixer

Use a trusted private network. Keep the computer awake while controlling the mixer. `discover` lists the address, model, firmware and name for each responding XR16 or XR16W. Use `discover --json` for scripts. Discovery sends read-only [X AIR identity requests](https://mediadl.musictribe.com/download/software/behringer/XAIR/X%20AIR%20Remote%20Control%20Protocol.pdf) to the broadcast addresses of active IPv4 networks and checks the last synchronized IP directly. Only devices that reply appear in the results.

- `serve` searches automatically. A single compatible mixer connects automatically on first use or when it matches the last address. After a successful sync, XR Mix remembers the address for the next search.
- `serve --choose` always shows the picker. Use **↑/↓** to select a mixer, **Enter** to connect, **R** to search again, **M** for manual IP entry or **Q** to quit. The picker also opens when there are multiple results, the address changed or nothing replied.
- Some Wi-Fi networks filter broadcasts. Use **M** or `serve --mixer <IP>` to connect directly. You can also add a known address to a search with `discover --mixer <IP>`. A direct connection still checks the model. During a session the server retries only the selected address. Restart with `--choose` to change it.
- Use `--no-tui` for plain text. Redirecting input or output also selects plain text. A search that needs a decision exits with instructions. For an unattended server set `--mixer` or `XR_MIXER` explicitly. The backup and setup commands always require an explicit address.

For a direct connection and an initial backup, replace the example address with the actual mixer IP.

```sh
export XR_MIXER=192.0.2.10
./target/release/xr-mix backup
./target/release/xr-mix serve
```

### Terminal dashboard and browser pairing

The terminal is the local MCP supervisor. It shows the mixer connection, pairing code, console and MCP addresses, pending edits, agent permissions and recent tool calls. The web console handles metering and audio controls. Use an 80×24 terminal or larger for review.

**X disarms all agents immediately**, even during confirmation or an active batch. It clears pending edits and stops subsequent agent changes. Sent changes stay in place. Disarm leaves read access and browser controls available and does not mute the mixer.

| Key | Action |
| --- | --- |
| **1** | Review proposals. Use **←/→** to switch requests and **↑/↓** to inspect individual changes |
| **A** or **R** | Approve or reject the entire selected proposal |
| **2** | Inspect roles, remaining token lifetime and last use. Select an agent with **↑/↓** and press **V** to revoke access |
| **3** | Inspect recent activity, including successful, pending and failed MCP tools |
| **Tab** | Cycle views. Use **Page Up/Down** or **Home/End** to navigate long lists |
| **W** | Arm all control-capable agents for 15 minutes |
| **Enter** or **Esc** | Confirm or cancel arming, approval, rejection or revocation |
| **P** | Replace the pairing code and start a fresh five-minute countdown |
| **H** | Hide or reveal the current code or temporary demo token |
| **O** | Open the local web console |
| **Q** or **Ctrl+C** | Shut down XR Mix and return to the shell |

Open [the console](http://127.0.0.1:8787/) and enter the eight digits shown in the terminal, with or without the space. Pairing grants control of the physical mixer, so share codes only with trusted operators. The code disappears after one use, five minutes, eight attempts or replacement. Paired browsers remember the session for up to 30 days across restarts. Clearing cookies, switching browser profiles or changing the browser hostname can require another code.

With plain logs, run `xr-mix pair` in another terminal for a fresh code. Use `xr-mix unpair` to revoke all browser sessions. Use the same private directory as the running server. The simulator needs no pairing. Press **H** to show the temporary demo token or use `serve --demo --no-tui` to print it.

The server checks the model, subscribes to changes, reads current settings and renews meter subscriptions over UDP 10024. It does not apply a scene at startup. When a write cannot be verified it stops the batch and resynchronizes. Changes before the failure may already have taken effect. Never assume a disconnected screen reflects the output state.

### Console

- **Mixer** has input banks, DCA and mute groups, buses, FX sends and returns, USB playback and custom layers. Click a fader reading for numeric dB entry. Drag vertically, use arrow keys or hold Shift for fine adjustment. Tapping the track does not jump to a new level.
- **Channel** has gain, low cut, polarity, stereo links, sends, gate and dynamics, draggable EQ nodes and inserts. Confirm guarded edits. Check connected equipment before enabling phantom power.
- **Analyzer** shows the mixer's shared 100-band RTA and a rolling waterfall. Selecting a source affects other controllers. EQ response plots are estimates.
- **Routing → Studio** builds a stereo send from multiple instruments or returns and displays peak history for gain staging. The bus mute and master level remain unchanged. Review [external return protection](docs/studio.md) before connecting a sampler or external effects.
- **Effects** selects algorithms and edits sends, returns and inserts. Rich Plate, Stereo Delay, Dual Fair Compressor and Precision Limiter have dedicated continuous controls. Unsupported parameter types remain unavailable.
- **Scenes** stores mixes on the host. Compare changes, select individual parameters, recall, and import or export JSON. Existing hardware snapshots expose names and recall scopes. Renaming is immediate. Use the manufacturer's editor to save, load or delete hardware slots.
- **USB** controls the mixer's stereo recorder and player when storage is present. Wi-Fi carries levels and settings. It cannot deliver audio samples for DAW recording.
- **Agents** manages authorization, pending approvals and recent activity. Locking a browser disables its controls only.

![Draggable equalizer in the demo](docs/equalizer.png)

### Connect a phone or another computer

[Preview the phone layout](docs/phone.png)

The default listener is loopback only. To serve the console over HTTPS, replace the example address with the computer's private LAN IP.

```sh
xr-mix cert 192.0.2.20
xr-mix serve --listen 192.0.2.20:8787
```

Transfer only the public `xr-mix-root.cer` file to your own devices over a trusted channel. Verify its origin before trusting it. On iOS follow [Apple's certificate trust instructions](https://support.apple.com/en-us/102390). Keep the private key and database on the server. Open the computer's HTTPS address on the phone and pair it. The Mac can still use loopback HTTP. The server certificate is valid for 180 days. A change to the LAN IP requires a new certificate. Back up the old identity files outside the app directory before generating a replacement.

If LAN access fails, check [macOS Firewall settings](https://support.apple.com/en-gb/guide/mac-help/-mh11783/mac) and Wi-Fi client isolation. Do not expose this service or UDP 10024 to the public internet. Devices with direct access to the mixer's OSC port can bypass XR Mix controls.

### MCP

The default service includes MCP over Streamable HTTP at `/mcp`. Use `serve --mcp-only` for terminal supervision without the browser or add `--no-tui` for plain text. Issue a revocable token with `xr-mix agent studio` or an inspection-only token with `xr-mix agent observer --read-only`. Live control starts disarmed. See the [tool catalog and connection guide](docs/mcp.md).

## Development

```sh
(cd web && bun install --frozen-lockfile && bun run check && bun run build)
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
(cd web && bun x playwright install chromium webkit && bun run test)
```

The tests use simulated mixers and loopback sockets. No hardware is required. The console uses Canvas, SVG and native controls with local fonts. Assets are embedded at compile time. Building without `web/dist` supports MCP-only mode.

XR Mix is independent of the mixer manufacturer. See the [X AIR protocol](https://cdn-media.empowertribe.com/fa303061bf2f48a7b07eba14e1c82271/X%20AIR%20Remote%20Control%20Protocol.pdf), [XR16 specifications](https://www.behringer.com/en/products/0605-AAC) and [X AIR FX reference](https://github.com/pmaillot/X32-Behringer/blob/master/XAir_fxparse1.c). Tested on an XR16W running firmware 1.22. Hardware and firmware variants can differ.

[MIT license](LICENSE) · [Bundled frontend notices](web/public/licenses)
