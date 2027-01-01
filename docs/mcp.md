# Connect an agent to XR Mix

XR Mix exposes a stateless [Model Context Protocol](https://modelcontextprotocol.io/) server over Streamable HTTP at `/mcp`. The console and agents share the same state and mixer connection. Agents can read mixer values and meters. They receive no audio samples.

## First connection

1. Run `xr-mix serve --demo --mcp-only` for a simulation. Press **H** to reveal the temporary demo token, then **H** again to hide it. For a live console, start with `xr-mix agent observer --read-only` in another terminal with the same XR Mix home directory as the running server. Store the token in the client’s secret store.
2. Configure a Streamable HTTP client with the URL `http://127.0.0.1:8787/mcp` and the header `Authorization: Bearer <token>` on every request. For LAN access use the server's HTTPS address, trust the local pairing certificate on the client and keep the service on your private network.
3. Ask the agent to read the mixer model, check for signals near clipping and trace input 1 to its destinations. Check `demo` and `connected` before making any change. An unknown value appears as `null` or is omitted.

For a quick read-only check, set `XR_MIX_TOKEN` to the demo token in a second terminal and run the following command.

```sh
curl --fail-with-body http://127.0.0.1:8787/mcp \
  -H "Authorization: Bearer $XR_MIX_TOKEN" \
  -H 'Content-Type: application/json' \
  -H 'Accept: application/json, text/event-stream' \
  -H 'MCP-Protocol-Version: 2025-11-25' \
  -d '{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"get_mixer_state","arguments":{}}}'
```

## Codex project setup

The [project configuration](../.codex/config.toml) connects to the live console on `127.0.0.1:8787`. It uses a read-only credential and allows only inspection and validation tools. Use a trusted checkout on macOS or Linux with a [Codex client](https://developers.openai.com/codex/mcp/) that supports `http_headers_helper`.

1. Build the release executable with `bun scripts/build.ts` if needed. Run `./scripts/setup-mcp.sh` from the repository root. This creates the `project-viewer` credential in `.local`. Repeating setup keeps the existing token.
2. Keep one live console running with the same home. Use **XR Mix.command** on macOS or `./target/release/xr-mix --home .local serve` with your usual mixer and profile options. Demo mode has separate credentials.
3. Open a new Codex session in this project. Ask it to call `xr_mix` → `get_mixer_state` and check for `token_role: viewer`, `demo: false` and `connected: true`. Browser pairing uses a separate code.

The helper reads `.local/mcp-headers.json`, an owner-only file ignored by Git. Keep it private. After 90 days, run `./scripts/setup-mcp.sh --rotate` and reconnect. To revoke access, use `./target/release/xr-mix --home .local revoke project-viewer`. The setup script never starts the mixer, arms writes or applies a scene.

## Telemetry and listening checks

An existing MCP client can explain [Insights](insights.md). XR Mix computes the findings locally with fixed rules. It does not host a language model. A connected client can receive channel names and settings, so use a client you trust. For a read-only session leave the server disarmed. Try this prompt.

> Get a 30-second mix report. Group the observations by input. Quote the measured values and window coverage, distinguish inferences, list the unknowns and suggest one listening check. If evidence is insufficient, say what is missing. Do not edit the mix.

To let an agent request a listening check, issue a separate token with `xr-mix agent listener --proposal-only`. In the terminal press **Y** and confirm, use the admin's **Allow proposals only** button, or run `xr-mix arm --proposals-only` in the same home. This 15-minute mode disables direct agent writes, including for previously armed operators. It leaves local operator controls available.

1. Call `get_mix_report` with `{"seconds":30}`. An empty `review_options` array is normal. Do not invent a substitute. When eligible, the server includes a one-use `report_id` for this advisor credential.
2. Call `propose_processing` with `{"report_id":"<id>","option":1}` to nominate the first check. Only a listed option is accepted. The client cannot supply an address, value or explanation. A new report replaces the unused ID. The original two-minute deadline also applies to the pending request.
3. Review the evidence, limitation and exact single change in **Approvals** or the host's **Agents** page. Reject it if the signal, monitoring path or musical context is uncertain. Only explicit approval can send the change. The server checks authorization, current measurements and settings again. If a hardware check times out, request a fresh report after checking the mixer.
4. Listen quietly and verify levels. A successful approval in the browser can be reversed from **Mix history** in that same tab when the readback and context still match. Terminal approvals have no browser history. No automatic rollback or further adjustment follows.

**A standard operator token is broader.** Issuing `xr-mix agent studio` without a restriction and using **W** or plain `xr-mix arm` permits immediate routine edits. A proposal-only token stays restricted even in this mode. Disarm with **X**.

## Supervise a session

Both `serve` and `serve --mcp-only` open the supervisor in an interactive terminal. MCP-only mode disables the browser endpoints and keeps the terminal controls. Use **Tab** or a number key to switch views. **Enter** confirms an action and **Esc** cancels the prompt.

**Press X to disarm immediately** from any supervisor view or confirmation. The server invalidates the current permission, removes pending proposals and checks authorization before every subsequent agent write. A message already sent to the mixer may still take effect. Check the actual mixer state after any interruption. Disarming preserves read access, browser controls and existing audio levels. To block an agent from reading too, revoke its token.

1. **Approvals** shows one request at a time. Use **←/→** to switch requests. Scroll with **↑/↓**, **Page Up/Down** or **Home/End**. Review the agent, countdown, OSC addresses and original and proposed values. Numeric values use the mixer's raw OSC scale. **A** approves the entire request and **R** rejects it. A changed value is marked **!** and the request becomes stale. Ask the agent to read the mixer again and submit a fresh proposal. Confirmation stays bound to the selected request even if another operator edits the queue.
2. **Agents** lists active credentials, access level, remaining lifetime and time since the last tool call. Use **↑/↓** to select a credential and **V** to revoke it. The list shows authorized agents, including idle ones. MCP requests are stateless.
3. **Activity** shows the newest 100 MCP events retained in the shared 1,000-entry log. Times are UTC. Tool entries record the agent, registered tool name and outcome. The supervisor also records approvals, rejections, permission changes and interrupted writes. Tool arguments, returned content and tokens are excluded from tool entries.

### Expiration and unattended use

- **Write permission** starts disarmed. Use **W**, the host admin's Agents page or `xr-mix arm` to allow edits for 15 minutes. This enables all operator credentials. Viewer and advisor restrictions still apply. Ordinary edits can take effect immediately. A disconnect also disarms control.
- **Guarded requests** include preamp changes, routing and scene recalls. A pending ID means the request awaits the operator. It expires after two minutes or earlier if write permission ends or the token is replaced, revoked or expires. The server rechecks the proposal against current mixer state before applying it.
- **Agent credentials** expire after 90 days. Rotate a credential by issuing a new one with the same name or revoke it with `xr-mix revoke studio`. Use `xr-mix agent observer --read-only` for inspection only. Keep live tokens out of URLs, prompts and version control.
- **Plain terminals** can use `serve --mcp-only --no-tui` with `arm --proposals-only`, `arm`, `disarm`, `pending`, `approve ID` and `reject ID` on standard input. Redirected input or output also selects plain mode. Run `xr-mix disarm` with the same home in a separate terminal to interrupt a live batch. The demo has its own in-memory store, so use its terminal directly.

## Tools

| Task | Tools and arguments |
| --- | --- |
| Inspect | `get_mixer_state`, `get_routing`, `get_meter_summary`, `get_spectrum`, `diagnose_mix` accept `{}`. The spectrum follows the mixer’s shared analyzer. |
| Review telemetry | `get_mix_report` accepts `{}` or `{"seconds":15}`, with 30 and 60 also supported. `propose_processing` accepts a report ID and one-based option number from an armed advisor. |
| Follow a strip | `get_channel` and `trace_signal` accept `{"channel":1}` or a strip such as `{"channel":"/bus/1"}`. |
| Mix | `set_fader` takes `{"channel":1,"db":-18}`. `set_pan` uses `pan` from −100 to +100. `set_mute` uses a boolean `muted` across mixes. |
| Send | `set_send` takes `{"channel":2,"send":1,"db":-90}`. Sends 1–6 are buses and 7–10 feed FX 1–4. A level of −90 switches a level-controlled send off. Subgroups use a separate assignment. |
| Process | `set_eq` takes a band and optional frequency in Hz, gain in dB, Q, shape or EQ enable. `set_dynamics` accepts a gate or compressor and settings in dB and ms. `configure_fx` accepts a slot and an algorithm or a one-based parameter (1–64) and a value. Use 0–1 for continuous controls and a zero-based integer for choices. Read the slot after switching algorithms before submitting parameter edits. See the [FX catalog](../web/src/effects.ts). |
| Batch edits | `validate_changes` and `apply_changes` share a schema, e.g. `{"changes":[{"path":"/ch/01/mix/pan","value":0.5}]}`. Use raw values as reported by `get_channel`. Validation checks a point in time. A batch can partially complete if communication fails. Re-read state before retrying. |
| Local scenes | `save_scene` and `recall_scene` take `{"name":"Rehearsal"}`. These work with local mix settings and leave hardware snapshot slots alone. |

### XR16 and XR16W input gain

Read `get_channel` after patching and use the gain path in its `preamp` object. The strip number can differ from the physical socket. Inputs 1–8 use mic preamps 01–08. Line inputs 9–16 use digital trims 17–24. The mixer can echo values for unused mic preamp slots 09–16, so XR Mix rejects those addresses. Update any saved commands that referenced them.

For example, socket 9 uses `/headamp/17/gain`. Line trim spans −12 to +20 dB in 0.5 dB steps. Convert dB to a raw value with `(dB + 12) / 32`. Unity is `0.375`. Gain changes need operator approval. Check the returned values and the meters on both sides of a stereo pair.

Check `/config/linkcfg/preamp` and the channel links in `get_routing` before adjusting a single side. With preamp linking enabled, a trim change can affect both sides. Enabling it again can copy the left trim to the right. This setting affects all linked pairs and is separate from fader and mute linking.

Use `tools/list` for complete argument schemas. Restrict agent access to the MCP endpoint. An agent with independent access to the host shell or the mixer’s UDP port could bypass the console’s controls.
