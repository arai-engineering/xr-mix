# XR Mix

A local web console and MCP server for Behringer X AIR XR16 and XR16W mixers. One Rust process connects to the mixer over OSC/UDP, serves the embedded Svelte console and shares current state with authorized agents.

[Explore the console with screenshots](https://xr-mixer.arai.engineering/) · [Browse the FX catalog](https://xr-mixer.arai.engineering/catalog.html) · [Look up algorithms by device](https://xr-mixer.arai.engineering/devices.html)

![Demo console with eight channel strips and the master bus](docs/console.png)

## Download and try XR Mix

Each build contains one executable with the browser console, fonts, terminal dashboard and MCP service built in. You only need the executable and a browser to try the simulator.

- **Apple Silicon Mac** · `xr-mix-macos-arm64.tar.gz`
- **Linux x86-64** · `xr-mix-linux-x86_64.tar.gz` (built on Ubuntu 24.04)
- **Windows x64** · `xr-mix-windows-x86_64.zip`

[Download the latest stable release](https://github.com/arai-engineering/xr-mix/releases/latest) and its matching `.sha256` file. Each successful merge build on `main` publishes a stable version. For a preview, sign in to GitHub and open the [CI run](https://github.com/arai-engineering/xr-mix/actions/workflows/ci.yml) for the pull request. Under **Artifacts**, download the matching platform ZIP and unzip it. Check the build in **Settings** or with `xr-mix --version`.

The Mac build has no Developer ID signature or notarization.

On macOS or Linux, open the directory containing both files. Verify the archive, extract it and start the simulator. Use `linux-x86_64` in place of `macos-arm64` for Linux.

```sh
archive=xr-mix-macos-arm64.tar.gz
shasum -a 256 -c "$archive.sha256"
tar -xzf "$archive" xr-mix
./xr-mix serve --demo --open
```

On Windows, use PowerShell in the folder containing the inner ZIP and its checksum. Extract the outer Actions ZIP first if you downloaded a PR build.

```powershell
$archive = 'xr-mix-windows-x86_64.zip'
$expected = (Get-Content "$archive.sha256" -Raw).Split(' ')[0]
if ((Get-FileHash $archive -Algorithm SHA256).Hash -ne $expected) { throw 'Checksum mismatch' }
Expand-Archive $archive -DestinationPath .\xr-mix
.\xr-mix\xr-mix.exe serve --demo --open
```

For a live mixer, run `.\xr-mix\xr-mix.exe serve --open` from Windows Terminal. The default private directory is `$HOME\.xr-mix`. Pass `--profile` for an existing studio setup. The Windows build has no Authenticode signature.

Open [the console](http://127.0.0.1:8787/) if the browser doesn't open automatically. The simulation runs in memory, generates meters, accepts control changes and supports multiple browsers. No packets go to a mixer. Press **Q** in the terminal to stop.

### Build from source

Install Rust 1.94 or later, Bun 1.3 and a native build toolchain including CMake. On Windows use the MSVC Rust toolchain, Visual Studio C++ Build Tools. From the repository root run

```sh
bun scripts/build.ts
./target/release/xr-mix serve --demo --open
```

The script compiles the web assets before Rust, then starts a copy of the binary in a temporary directory. It verifies the demo API and compares each embedded file with the frontend build. Run the script again after UI changes. You can move `target/release/xr-mix` without `web/dist`, Bun or Rust.

## Start XR Mix

On macOS, double-click **XR Mix.command** in the project folder after building. It starts the terminal dashboard and opens the local browser console. The launcher uses `.local` for private data and loads `.local/profile.json` if present. Running it again while the local server is open prints a fresh pairing code in a second window.

To use the same setup from a shell, run these commands from the repository root. Omit the profile option if you haven't created one.

```sh
export XR_MIX_HOME="$PWD/.local"
./target/release/xr-mix discover
./target/release/xr-mix serve --profile .local/profile.json --open
```

Outside the launcher the default private directory is `~/.xr-mix`. Use the same `--home` or `XR_MIX_HOME` across commands for one mixer. Keep this directory private. It holds browser sessions, agent credentials, the last synchronized mixer IP, scenes and activity. Use separate directories for different rigs.

**Moving the executable for an existing rig** · The binary does not contain your scenes, credentials or profile. To keep the Mac launcher's setup, point it at the same private directory and pass the profile explicitly. Replace the example path with the absolute path to your existing `.local` directory.

```sh
export XR_MIX_HOME="/path/to/xr-mix/.local"
./xr-mix serve --profile "$XR_MIX_HOME/profile.json" --open
```

In **Routing → Studio**, confirm the expected AUX return guards before using external sends. A bare `serve` uses `~/.xr-mix` by default and loads a profile only when `--profile` or `XR_PROFILE` is set.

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

The terminal is the local MCP supervisor. It shows the mixer connection, local admin code, console and MCP addresses, browser sessions, pending edits, agent permissions and recent tool calls. The web console handles metering and audio controls. Use an 80×24 terminal or larger for review.

![Terminal dashboard with named demo sessions and MCP writes disarmed](docs/terminal.png)

**X disarms all agents immediately**, even during confirmation or an active batch. It clears pending edits and stops subsequent agent changes. Sent changes stay in place. Disarm leaves read access and browser controls available and does not mute the mixer.

| Key | Action |
| --- | --- |
| **1** | Review proposals. Use **←/→** to switch requests and **↑/↓** to inspect individual changes |
| **A** or **R** | Approve or reject the entire selected proposal |
| **2** | Inspect roles, remaining token lifetime and last use. Select an agent with **↑/↓** and press **V** to revoke access |
| **3** | Inspect recent activity, including successful, pending and failed MCP tools |
| **4** | Review sessions and pending invitations. Select with **↑/↓**, press **V**, then **Enter** to revoke one browser or cancel one invitation |
| **Tab** | Cycle views. Use **Page Up/Down** or **Home/End** to navigate long lists |
| **Y** | Allow measured advisor proposals for 15 minutes while keeping direct agent edits disabled |
| **W** | Enable full agent control for 15 minutes. Operators can make routine edits immediately |
| **Enter** or **Esc** | Confirm or cancel arming, approval, rejection or revocation |
| **P** | Issue a fresh local admin code. Guest invitations stay valid |
| **H** | Hide or reveal the current code or temporary demo token |
| **O** | Open the local web console |
| **Q** or **Ctrl+C** | Shut down XR Mix and return to the shell |

**Pair the host first.** On the computer running XR Mix, open [the local console](http://127.0.0.1:8787/) and enter the terminal's eight-digit code. This creates an administrator on the local listener. Keep this code private. With plain logs, run `xr-mix pair` in another terminal using the same private directory. Use [Settings → Sessions](#invite-a-guest) to add other people.

**Upgrading from an earlier preview** preserves active browser cookies as Operators with their existing expiration dates. Unused old codes expire. To become the host admin, press **P** and choose **Settings → Enter a code** in the host browser. Switching sessions replaces access across tabs for that browser profile.

The simulator opens as a demo admin without pairing. To try guest access, create an invitation and open the link in a private window on the same computer. Demo sessions are in memory. Press **H** to show the temporary demo MCP token or use `serve --demo --no-tui` to print it.

The server checks the model, subscribes to changes, reads current settings and renews meter subscriptions over UDP 10024. It does not apply a scene at startup. When a write cannot be verified it stops the batch and resynchronizes. Changes before the failure may already have taken effect. Never assume a disconnected screen reflects the output state.

### Console

- **Mixer** has input banks, DCA and mute groups, buses, FX sends and returns, USB playback and custom layers. Click a fader reading for numeric dB entry. Drag vertically, use arrow keys or hold Shift for fine adjustment. Tapping the track does not jump to a new level.
- **Channel** shows the processing tabs available for the selected strip. Use Left and Right on the tab bar to move between Config, Gate, EQ, Comp and Sends. Config includes gain, low cut, polarity, stereo links and inserts. Check connected equipment before enabling phantom power.
- **A/B & presets** in Channel compares EQ, gate, compressor or all three on an input. Inspect the diff before applying. Presets stay in this browser. **Mix history** tracks up to 50 eligible input edits in this tab, including browser approvals of listening checks. Undo and redo write to the mixer and require matching live values and stereo links.
- **[Insights](docs/insights.md)** shows 15, 30 or 60 seconds of meter history, coverage, changes since the previous window and evidence for each finding. Export a report or use one as a local baseline. Viewing Insights never changes the shared analyzer selection.
- **Analyzer** shows the mixer's shared 100-band RTA and a rolling waterfall. Selecting a source affects other controllers. EQ response plots are estimates.
- **Routing → Signal flow** traces a strip through groups, sends, buses and output assignments. **Studio** builds a stereo send with individual taps, levels and mono pan. Update just the selected sources or replace the mix. Studio also offers a [15-second input soundcheck](docs/studio.md#check-input-levels) for weak signals, clipping and uneven stereo pairs. The bus mute and master level remain unchanged. Review [external return protection](docs/studio.md) before connecting a sampler or external effects.
- **[Effects](docs/effects.md)** covers all 61 algorithms in the selector. Choose a slot to edit its controls, sends, returns and insert routing. Select a numeric readout for precise entry. Controls depend on the mixer’s reported parameters and firmware.
- **Scenes** stores mixes on the host. Compare changes, select individual parameters, recall, and import or export JSON. Existing hardware snapshots expose names and recall scopes. Renaming is immediate. Admins can [recover a backup](docs/studio.md#backup-and-recovery) into a new local scene. Hardware slot operations have a separate [experimental CLI](docs/studio.md#hardware-snapshots).
- **USB** controls the mixer's stereo recorder and player when storage is present. Wi-Fi carries levels and settings. It cannot deliver audio samples for DAW recording.
- **Agents** lets the host admin manage authorization, pending approvals and recent activity. Locking a browser disables its controls only.

![Draggable equalizer in the demo](docs/equalizer.png)

### Connect a phone or another computer

[Preview the phone layout](docs/phone.png)

Run **one copy of XR Mix per mixer** on a computer that stays awake. Each trusted operator uses a browser on the same private network. Only the host needs the executable. The simulator and the default listener are limited to the host computer.

For a live mixer, replace `192.0.2.20` with the **computer's** LAN IP. If XR Mix is already using that port, press **Q** in its dashboard before restarting with LAN access. Use the same private directory as your usual setup. Run `cert` once, then start the server. Keep your usual `--profile` and `--mixer` options if you use them.

```sh
xr-mix cert 192.0.2.20
xr-mix serve --listen 192.0.2.20:8787
```

1. Transfer only the public `xr-mix-root.cer` file to each device over a trusted channel. Verify its origin, then install and trust the certificate on each device. On iOS follow [Apple's certificate trust instructions](https://support.apple.com/en-us/102390). Keep the private key and database on the host.
2. Pair the host browser using its local address and terminal code. In **Settings → Sessions**, confirm that the displayed guest address uses the host's LAN IP and HTTPS.
3. [Invite a guest](#invite-a-guest) for each device. Only the host needs the executable. The other devices use the browser and the public certificate.

For **two physical mixers**, run two servers with different `--home` directories, `--mixer` addresses and listening ports. Use the right profile and certificate for each rig. When using the same host IP, open the consoles in separate browser profiles because cookies are shared across ports.

The server certificate is valid for 180 days. When it expires or the host's LAN IP changes, stop XR Mix and move `server.key`, `server.pem` and `xr-mix-root.cer` to a private backup outside the app directory. Run `cert` with the current address, restart the server and replace the trusted certificate on each device.

If LAN access fails, check [macOS Firewall settings](https://support.apple.com/en-gb/guide/mac-help/-mh11783/mac) and Wi-Fi client isolation. Do not expose this service or UDP 10024 to the public internet. Devices with direct access to the mixer's OSC port can bypass XR Mix controls.

### Invite a guest

1. In the host browser, open **Settings → Sessions**. Enter a recognizable name such as *Sam · drums*, choose a role and select a bus for Monitor.
2. Select **Create invitation**. Ask the guest to scan the QR, open the copied private link, or enter the eight digits at the displayed address. They confirm with **Connect**. Share the invitation privately. Anyone who can reach the console and redeem it first gets that access.
3. Repeat for each person. Up to 16 guest invitations can be pending together. Each has a separate session ID and a single-use code. The ID identifies the session in the list. Only the invitation grants access.

![Host creating a monitor invitation in Settings. The example QR and code are from a stopped local simulator.](docs/sessions.png)

| Role | Access |
| --- | --- |
| Viewer | Inspect the console, meters and stored scenes. No mixer writes. |
| [Monitor](docs/monitor.png) | Adjust input sends 1–16 to one unlinked bus. Linked input channels can move together. No bus masters, Main LR, subgroup controls, FX or returns. |
| Operator | Mix, change routing, manage scenes and control USB transport. |
| Admin | All operator controls plus browser sessions and MCP supervision. Issued only on the host. |

The server enforces each role. Monitor invitations require a confirmed unlinked bus, including when an admin creates them. Settings lists unavailable pairs by name and shows whether they are stereo linked or their link status is unknown. A monitor bus that becomes stereo linked stops accepting monitor edits. All browsers share one physical mix. Each tab has its own view and local lock.

Codes last five minutes. Each failed guest code guess counts against all outstanding guest invitations, which close after eight misses. Stay on the issuing Settings page to show its QR again. If you lose a code, cancel that invitation and create another. Accepted sessions last up to 30 days, including across live server restarts.

Use **Revoke** or **Cancel** next to one name in Settings, or press **4** in the terminal to manage individual sessions. A guest can choose **Leave session**. Sent mixer changes stay in place. To revoke every browser and unused invitation, run `xr-mix unpair` with the server's private directory, then press **P** to pair a new host admin.

### MCP

To inspect your local console from this checkout in Codex, follow the [read-only project setup](docs/mcp.md#codex-project-setup).

The default service includes MCP over Streamable HTTP at `/mcp`. Use `serve --mcp-only` for terminal supervision without the browser or add `--no-tui` for plain text. Start with `xr-mix agent observer --read-only` for telemetry explanations. For supervised listening checks, use `xr-mix agent listener --proposal-only` and **Y**. Direct operator tokens (`xr-mix agent studio`) can change the mix when fully armed. Live control starts disarmed. See the [tool catalog and connection guide](docs/mcp.md).

## Development

```sh
bun test scripts/release.test.ts scripts/publish.test.ts
bun scripts/release.ts check
(cd web && bun install --frozen-lockfile && bun run check && bun run build)
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
(cd web && bun x playwright install chromium webkit && bun run test)
```

After changing the FX catalog, run `bun scripts/fx-types.ts` from the repository root and include the updated `src/fx-types.json`. The web check verifies that Rust and the console agree on every parameter type and choice count. The table also supports Rust-only builds.

Pull requests and manual runs produce previews. After each merge, CI tests the exact commit on `main`, verifies all three archives, then creates the tag and stable release automatically. See [the release guide](docs/releases.md) for version numbering, retries and verification.

### Screenshot manual

The [Documentation workflow](.github/workflows/docs.yml) builds and checks the static site on pull requests. GitHub Actions deploys the Pages artifact on pushes to `main` and manual runs on `main`. Only the deploy job has Pages write access. The repository uses **Settings → Pages → Source → GitHub Actions**.

To reproduce the build from the repository root, run the following commands. The capture script starts a private, temporary simulator and uses example data for sessions, scenes and soundcheck. It never attaches to a running mixer.

```sh
(cd web && bun install --frozen-lockfile && bun run build && bun x playwright install chromium)
cargo build --locked
bun scripts/docs.ts
bun scripts/docs-check.ts
```

Open [the local manual](http://127.0.0.1:8790/xr-mix/). The output in `target/docs-site/` includes the HTML, fonts, notices and screenshots. Edit [tour text](scripts/docs-tour.ts), [FX equipment references](scripts/docs-references.ts) or [site templates](docs/site/) and run `bun scripts/docs.ts --reuse-screens` to preview copy and layout changes. Always regenerate the screenshots after console changes. The terminal image comes from [the existing demo dashboard](docs/terminal.png).

The tests use simulated mixers and loopback sockets. No hardware is required. The console uses Canvas, SVG and native controls with local fonts. Assets are embedded at compile time. Building without `web/dist` supports MCP-only mode.

XR Mix is independent of the mixer manufacturer. See the [X AIR protocol](https://cdn-media.empowertribe.com/fa303061bf2f48a7b07eba14e1c82271/X%20AIR%20Remote%20Control%20Protocol.pdf), [XR16 specifications](https://www.behringer.com/en/products/0605-AAC) and [X AIR FX reference](https://github.com/pmaillot/X32-Behringer/blob/master/XAir_fxparse1.c). The original console was tested on an XR16W running firmware 1.22. The expanded FX panels, sessions and soundcheck have simulator and loopback coverage. Their hardware behavior, physical phone use and USB recording with media still need verification.

[MIT license](LICENSE) · [Bundled frontend notices](web/public/licenses)
