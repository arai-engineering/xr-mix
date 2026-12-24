# Connect an agent to XR Mix

XR Mix exposes a stateless [Model Context Protocol](https://modelcontextprotocol.io/) server over Streamable HTTP at `/mcp`. The console and agents share the same state and mixer connection. Agents can read mixer values and meters. They receive no audio samples.

## First connection

1. Run `xr-mix serve --demo --mcp-only` for a simulation. Press **H** to reveal the temporary demo token, then **H** again to hide it. For a live console, use `xr-mix agent studio` in another terminal with the same XR Mix home directory as the running server. Store the token in the client’s secret store.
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

## Supervise a session

Both `serve` and `serve --mcp-only` open the supervisor in an interactive terminal. MCP-only mode disables the browser endpoints and keeps the terminal controls. Use **Tab** or a number key to switch views. **Enter** confirms an action and **Esc** cancels the prompt.

**Press X to disarm immediately** from any supervisor view or confirmation. The server invalidates the current permission, removes pending proposals and checks authorization before every subsequent agent write. A message already sent to the mixer may still take effect. Check the actual mixer state after any interruption. Disarming preserves read access, browser controls and existing audio levels. To block an agent from reading too, revoke its token.

1. **Approvals** shows one request at a time. Use **←/→** to switch requests. Scroll with **↑/↓**, **Page Up/Down** or **Home/End**. Review the agent, countdown, OSC addresses and original and proposed values. Numeric values use the mixer's raw OSC scale. **A** approves the entire request and **R** rejects it. A changed value is marked **!** and the request becomes stale. Ask the agent to read the mixer again and submit a fresh proposal. Confirmation stays bound to the selected request even if another operator edits the queue.
2. **Agents** lists active credentials, access level, remaining lifetime and time since the last tool call. Use **↑/↓** to select a credential and **V** to revoke it. The list shows authorized agents, including idle ones. MCP requests are stateless.
3. **Activity** shows the newest 100 MCP events retained in the shared 1,000-entry log. Times are UTC. Tool entries record the agent, registered tool name and outcome. The supervisor also records approvals, rejections, permission changes and interrupted writes. Tool arguments, returned content and tokens are excluded from tool entries.

### Expiration and unattended use

- **Write permission** starts disarmed. Use **W**, the host admin's Agents page or `xr-mix arm` to allow edits for 15 minutes. This applies to every control-capable agent. Read-only agents stay read-only. Ordinary edits can take effect immediately. A disconnect also disarms control.
- **Guarded requests** include preamp changes, routing and scene recalls. A pending ID means the request awaits the operator. It expires after two minutes or earlier if write permission ends or the token is replaced, revoked or expires. The server rechecks the proposal against current mixer state before applying it.
- **Agent credentials** expire after 90 days. Rotate a credential by issuing a new one with the same name or revoke it with `xr-mix revoke studio`. Use `xr-mix agent observer --read-only` for inspection only. Keep live tokens out of URLs, prompts and version control.
- **Plain terminals** can use `serve --mcp-only --no-tui` with `arm`, `disarm`, `pending`, `approve ID` and `reject ID` on standard input. Redirected input or output also selects plain mode. Run `xr-mix disarm` with the same home in a separate terminal to interrupt a live batch. The demo has its own in-memory store, so use its terminal directly.

## Tools

| Task | Tools and arguments |
| --- | --- |
| Inspect | `get_mixer_state`, `get_routing`, `get_meter_summary`, `get_spectrum`, `diagnose_mix` accept `{}`. The spectrum follows the mixer’s shared analyzer. |
| Follow a strip | `get_channel` and `trace_signal` accept `{"channel":1}` or a strip such as `{"channel":"/bus/1"}`. |
| Mix | `set_fader` takes `{"channel":1,"db":-18}`. `set_pan` uses `pan` from −100 to +100. `set_mute` uses a boolean `muted` across mixes. |
| Send | `set_send` takes `{"channel":2,"send":1,"db":-90}`. Sends 1–6 are buses and 7–10 feed FX 1–4. A level of −90 switches a level-controlled send off. Subgroups use a separate assignment. |
| Process | `set_eq` takes a band and optional frequency in Hz, gain in dB, Q, shape or EQ enable. `set_dynamics` accepts a gate or compressor and settings in dB and ms. `configure_fx` accepts a slot and an algorithm or a one-based parameter (1–64) and a value. Use 0–1 for continuous controls and a zero-based integer for choices. Read the slot after switching algorithms before submitting parameter edits. See the [FX catalog](../web/src/effects.ts). |
| Batch edits | `validate_changes` and `apply_changes` share a schema, e.g. `{"changes":[{"path":"/ch/01/mix/pan","value":0.5}]}`. Use raw values as reported by `get_channel`. Validation checks a point in time. A batch can partially complete if communication fails. Re-read state before retrying. |
| Local scenes | `save_scene` and `recall_scene` take `{"name":"Rehearsal"}`. These work with local mix settings and leave hardware snapshot slots alone. |

Use `tools/list` for complete argument schemas. Restrict agent access to the MCP endpoint. An agent with independent access to the host shell or the mixer’s UDP port could bypass the console’s controls.
