# Reading a mix report

Open **Insights** with the console locked or use [get_mix_report over MCP](mcp.md#telemetry-and-listening-checks). Play a representative passage and leave the controls unchanged for 15, 30 or 60 seconds. Choose a channel to see peak history and the previous window's peak. A second complete window enables comparison. For example, a 30-second comparison needs about a minute of steady telemetry. Read the meter coverage first.

## What was measured

The host keeps up to two minutes of OSC measurements in memory. In each 100 ms interval it retains the highest reported level and the last dynamics, analyzer and detail readings. No audio is recorded. Repeated packets in one interval cannot fill a gap elsewhere.

A usable bank needs readings in at least 90% of the intervals and near both ends. A one-second gap starts a new series. An edit affecting the signal path restarts collection after a short settling period. Missing values stay unknown. A near-zero dBFS meter reading deserves a check, but sampled peaks can miss short transients. Meter values cannot establish true peak, loudness, phase, timbre or intent.

| Observation | Evidence | What to check |
| --- | --- | --- |
| Low headroom | A reported peak at or above −3 dBFS | Check upstream gain during a loud passage. |
| Weak input | A peak above −90 and below −36 dBFS | Confirm the source is in use. |
| Level change | Peak shifts by at least 10 dB across adjacent windows | Repeat the same passage before attributing the difference to the setup. |
| Stereo imbalance | Linked peaks differ by at least 6 dB | Try identical material on both sides. Peaks may occur at different times. |
| Compressor activity | Enabled compressor reaches at least 8 dB reduction at the 95th percentile | Listen for changes to articulation. This can be intentional. |
| Gate activity | Enabled gate attenuates at least 1 dB in 90% of intervals | Check pauses, sidechain and note tails. |
| Persistent spectral peak | A local maximum above −60 dBFS stands at least 6 dB above both flanks three bins away in 80% of intervals | Change notes or phrases. A sustained note or analyzer decay may explain the reading. |

**Analyzer** uses the mixer's shared 100-band RTA. Changing its source affects other controllers. Insights follows that selection without changing it. The server checks source, tap and detector freshness. RTA and detail packets carry no source ID, so attribution remains inferred. Frequency labels assume logarithmic spacing from 20 Hz to 20 kHz. A persistent peak alone cannot identify feedback or justify a correction. The optional eight channel detail readings never authorize edits.

## What an advisor can suggest

Reports are read-only. The server can list two small listening checks for an active, unlinked input with an open path to Main LR, usable levels and no report warnings.

- Raise an existing self-keyed compressor's threshold by 1 dB if median reduction is at least 8 dB and the wet mix is active. This may raise output peaks.
- Reduce an existing parametric band by 1 dB when its center is within 0.17 octaves of a persistent pre-EQ peak on that input. Frequency and Q stay unchanged.

These checks are optional. No simple rule can decide how a mix should sound. A proposal-only token can nominate one listed change. The host must approve it and the mixer must pass fresh checks. An external controller can still change state during a UDP exchange. Keep other controllers idle while evaluating a change.

## Compare sessions

**Export report** saves the current window as JSON with channel names, input assignments, coverage and findings. Keep it private. Load a previous export locally as a baseline for the same model, simulator mode, window and input. Compare similar passages and verify that the physical source still matches. A baseline never feeds the advisor or changes the live mix.
