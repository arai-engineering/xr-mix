# Connect an agent to XR Mix

XR Mix exposes a stateless [Model Context Protocol](https://modelcontextprotocol.io/) server over Streamable HTTP at `/mcp`. The console and agents share the same state and mixer connection. Agents can read mixer values and meters. They receive no audio samples.

## First connection

1. Run `xr-mix serve --demo --mcp-only` for a simulation. The server prints a temporary token. For a live console, use `xr-mix agent studio` in another terminal with the same XR Mix home directory as the running server. Store the token in the client’s secret store.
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

## Control and approvals

- **Disarmed** is the startup state. Agents can inspect the mixer and validate edits. The operator arms control for 15 minutes using the console or `xr-mix arm`. Arming applies to **all control-capable agents**.
- **Armed** agents can adjust ordinary mix parameters immediately. A guarded batch, including preamp changes, routing or a scene recall, returns a pending ID if it needs approval. The operator has two minutes to review it. Verify the resulting state after approval. Rejection, expiration, changed parameters or loss of connection may prevent a change.
- **Terminal mode** accepts `arm`, `disarm`, `pending`, `approve ID` and `reject ID` on the server's standard input when using `--mcp-only`. Use these commands for the in-memory demo.
- **Revoke access** with `xr-mix revoke studio`. Live tokens expire after 90 days. Issuing another token with the same name replaces the previous one. Disarm before rotating credentials. Issue an inspection-only token using `xr-mix agent observer --read-only` to keep that agent read-only even while armed. Keep tokens out of URLs, prompts and version control.

## Tools

| Task | Tools and arguments |
| --- | --- |
| Inspect | `get_mixer_state`, `get_routing`, `get_meter_summary`, `get_spectrum`, `diagnose_mix` accept `{}`. The spectrum follows the mixer’s shared analyzer. |
| Follow a strip | `get_channel` and `trace_signal` accept `{"channel":1}` or a strip such as `{"channel":"/bus/1"}`. |
| Mix | `set_fader` takes `{"channel":1,"db":-18}`. `set_pan` uses `pan` from −100 to +100. `set_mute` uses a boolean `muted` across mixes. |
| Send | `set_send` takes `{"channel":2,"send":1,"db":-90}`. Sends 1–6 are buses and 7–10 feed FX 1–4. A level of −90 switches a level-controlled send off. Subgroups use a separate assignment. |
| Process | `set_eq` takes a band and optional frequency in Hz, gain in dB, Q, shape or EQ enable. `set_dynamics` accepts a gate or compressor and settings in dB and ms. `configure_fx` accepts a slot and an algorithm or a one-based parameter and normalized value. |
| Batch edits | `validate_changes` and `apply_changes` share a schema, e.g. `{"changes":[{"path":"/ch/01/mix/pan","value":0.5}]}`. Use raw values as reported by `get_channel`. Validation checks a point in time. A batch can partially complete if communication fails. Re-read state before retrying. |
| Local scenes | `save_scene` and `recall_scene` take `{"name":"Rehearsal"}`. These work with local mix settings and leave hardware snapshot slots alone. |

Use `tools/list` for complete argument schemas. Restrict agent access to the MCP endpoint. An agent with independent access to the host shell or the mixer’s UDP port could bypass the console’s controls.
