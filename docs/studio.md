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

## Build a stereo send

In **Routing → Studio**, select a linked AUX pair. Choose the sources and set the default level and tap. Override them for individual sources and adjust mono pan where supported. **Update selected** preserves unselected sends. **Replace sends** clears unselected sends to that pair. Review each source and the list of cleared sends before confirming. Repatching a tap cuts that send first. The operation can stop partway through if verification fails. Check the actual sends before retrying.

Use **Routing → Signal flow** to follow the input switch, DCA and mute groups, taps and output assignments. An unknown tap cannot establish whether the stored level is active. Check subgroup switches separately. The monitor section includes mono and dim attenuation.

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
5. On a failed readback, keep outputs muted. Inspect the console and read back again before retrying. Backups contain the parameters accessible to this driver. They do not capture every setting in an X AIR scene or store audio. Use **Backup and recovery** to restore selected mix values. Restore physical routing, gains, link settings and effect algorithms separately.

Setup is intended for a trusted local operator. It cannot be invoked by the web API or agents. Keep private patches, backup JSON, TLS credentials and browser data out of public repositories.

## Backup and recovery

A host admin can use **Scenes → Backup and recovery → Download backup** for a JSON copy of known mixer settings. The file can include private labels and USB filenames. The CLI's `xr-mix backup --mixer 192.0.2.10` also saves a timestamped state file. Keep both private.

**Review backup** accepts either file up to 1 MB from the same model and simulator mode. Inspect the excluded settings. Choose an unused name and **Create recovery scene**. This only saves a scene on the host. Review the differences and select the changes to recall. A confirmed recall can change audible levels, mutes and sends, including linked strips. A backup cannot recreate a hardware snapshot or automatically restore headamps, phantom power, the physical patch, links, FX slots or transport.

## Hardware snapshots

The console shows named slots and recall scopes and supports renaming existing slots. Saving, loading and deleting are **experimental host CLI operations** tested on a loopback simulator. Avoid using them during a session. Loading can change outputs, routing and phantom power. Deletion is permanent. If the console's behavior is uncertain, use the manufacturer's editor.

Preview an operation using the mixer's address. Each command below only reads the mixer.

```sh
xr-mix snapshot --mixer 192.0.2.10 save 12 --name "Soundcheck"
xr-mix snapshot --mixer 192.0.2.10 load 12 --name "Soundcheck"
xr-mix snapshot --mixer 192.0.2.10 delete 12 --name "Soundcheck"
```

Saving requires an empty slot name. Independently confirm the slot is unused, since an empty label alone cannot prove it. Loading or deleting requires the exact existing name. Inspect the scope and slot on the mixer first. Preserve a separate manufacturer backup of anything you need to keep.

To apply, stop transport and other controllers, mute Main LR, all six buses and phones, and physically isolate outputs and phantom-sensitive inputs. Only then add both `--isolated` and `--apply`. XR Mix backs up current parameters, checks slot metadata and output state again, and sends the trigger once. The save operation stages a temporary name on the mixer. Inspect the mixer after any failure before attempting another operation. Keep equipment isolated until you verify the patch, phantom power, mutes and levels.

The implementation expects the [X AIR snapshot addressing](https://schwiftything.com/blogs/code-tips-tricks/x-air-m-air-osc-commands) under `/-snap/` and a 59-position scope. It stops on missing or unexpected preflight data. UDP readback can only check metadata. A matching name and index cannot establish that all parameters were recalled, especially if the same slot was already selected.
