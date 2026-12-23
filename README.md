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

## Connect a mixer

Use a trusted private network. Keep the computer awake while controlling the mixer. Replace the documentation address below with the mixer's actual IP.

```sh
export XR_MIXER=192.0.2.10
./target/release/xr-mix backup
./target/release/xr-mix serve
```

Type the terminal's eight-digit code into the browser. Run `xr-mix pair` for another device. Codes expire after five minutes, eight attempts or one use. Run `xr-mix unpair` to revoke all browser sessions. XR Mix stores credentials, scenes and activity in a private directory under `~/.xr-mix`. Use the same `--home` or `XR_MIX_HOME` across commands for one mixer.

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

The default service includes MCP over Streamable HTTP at `/mcp`. Use `serve --mcp-only` for a headless server. Issue a revocable token with `xr-mix agent studio` or an inspection-only token with `xr-mix agent observer --read-only`. Live control starts disarmed. See the [tool catalog and connection guide](docs/mcp.md).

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
