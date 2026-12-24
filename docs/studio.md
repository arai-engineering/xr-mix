# Studio profiles and commissioning

A profile is private JSON. It describes the physical return sockets that can feed an external device back into itself and the layers used by the browser. Keep it outside version control. The following example connects both sides of a stereo processor to AUX 1 and 2, returning on physical inputs 15 and 16.

```json
{
  "layers": {
    "PLAY": ["/ch/01", "/ch/03", "/ch/15", "/dca/1"],
    "OUT": ["/bus/1", "/bus/3", "/lr"]
  },
  "groups": ["Voice", "Band", "FX", "All"],
  "loops": [
    ["/ch/15", "/bus/1"],
    ["/ch/15", "/bus/2"],
    ["/ch/16", "/bus/1"],
    ["/ch/16", "/bus/2"]
  ]
}
```

Load it with `xr-mix serve --profile /path/to/profile.json` or `XR_PROFILE`. Include all four combinations for each stereo device. Match the physical cables and patch AUX n to bus n. A profile with external returns locks input source changes, aux patching and stereo link edits through the console. The service checks for direct feedback and cycles through other configured returns and internal FX sends, even when a bus is muted. It cannot detect an unlisted cable or control changes made outside the service.

## Check input levels

Open **Routing → Studio**. Verify that the profile lists the expected guarded AUX outputs. Confirm that the actual return cables and input patches match the profile. A profile describes the wiring you expect. XR Mix cannot sense a cable.

1. Choose **Start 15 s soundcheck** and keep Studio open. Play the loudest section on one source. For a stereo pair, send comparable material to both sides. The check works with the browser locked and does not change gain, mutes or routing.
2. Review the held peaks. The shaded band marks −18 to −12 dBFS. The guide flags readings at or below −90 dBFS as no signal, below −36 as weak, at or above −3 as near clipping, and at or above −0.1 as CLIP. Unused inputs also show no signal.
3. Check any linked pair with a missing side or a peak difference of at least 6 dB. The two peaks can occur at different times, and wide stereo material can differ intentionally. Recheck with the same signal on both sides before changing the patch.
4. Select an input to open **Channel → Config** for manual adjustments. Run the check again after any changes. **Reset** clears the hold and resumes live peak tracking. An interrupted measurement needs a fresh run.

![Simulator input peaks and stereo warnings during a soundcheck](soundcheck.png)

Meter samples can miss brief transients. These readings cannot establish analog calibration or tell you what the audio sounds like.

## Applying a patch

Use the separate `setup` command for a one-time installation. The same file can contain profile fields and these extra fields.

```json
{
  "model": "XR16W",
  "firmware": "1.22",
  "changes": [
    {"path": "/ch/01/config/name", "value": "Vocal"},
    {"path": "/ch/01/config/color", "value": 1}
  ],
  "verify": [
    {"path": "/headamp/01/phantom", "value": 0}
  ]
}
```

1. Check cables, stop USB transport, close other controllers and turn down physical monitors and headphones. Make a separate manufacturer scene backup if you require complete recall.
2. Run `xr-mix backup`, then `xr-mix setup patch.json` to preview. Both read the mixer. Patch values use the raw OSC types in the backup, including normalized floats. The preview checks the model, firmware, addresses, types and bounds.
3. Review the ordered changes. With `--apply`, the installer saves another timestamped backup, mutes Main LR, the monitor and six bus masters, lowers input and return sends, clears subgroup sends and writes the patch. It re-reads on a fresh socket before reporting success. Setup does not enable phantom power. It is disruptive even for a label-only patch.
4. After a successful install start the console with the profile. Check input meters one source at a time. Verify both sides of each stereo link, monitor quietly, and bring up each output separately. Start external sends fully down. Verify each physical return before raising a send.
5. On a failed readback, keep outputs muted. Inspect the console and read back again before retrying. Backups contain the parameters accessible to this driver. They do not capture every setting in an X AIR scene or store audio. To restore selected mix values, create a JSON scene with a new `name` and the backup's `values` map, import it, inspect the differences and select what to recall. Restore physical routing, gains, link settings and effect algorithms separately.

Setup is intended for a trusted local operator. It cannot be invoked by the web API or agents. Keep private patches, backup JSON, TLS credentials and browser data out of public repositories.
