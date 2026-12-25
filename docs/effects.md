# Effects rack

The [illustrated catalog](https://xr-mixer.arai.engineering/catalog.html) has a screenshot, algorithm ID and complete control list for every effect. Use the [device index](https://xr-mixer.arai.engineering/devices.html) to find algorithms by their equipment references.

Open **Effects** and select one of the four slots by name. Selecting a slot only changes the view. Each slot’s arrow opens the same list of algorithms grouped by category. Look under **Vintage** for the EQP, PQ5 and Fair, Leisure and Ultimo compressors. **Changing the algorithm resets that slot.** Use the simulator to explore the choices.

![Dual Fair Compressor in the simulator with separate controls for channels A and B](effects.png)

## Adjust a processor

Drag a knob or fader vertically, or focus it and use the arrow keys. Hold **Shift** during a drag for finer control. Select the value beneath a control for numeric entry. The dialog previews the closest supported setting. If another operator changes that parameter while the dialog is open, reopen it to review the new value.

The larger knobs highlight the main settings. Marks below a menu show the selected position among the available choices. The display above the controls repeats parameter settings. For example, the amber values on **Dual Fair Compressor** are input gain settings. Its six **Time** positions select programs. The phase diagram on Phaser and Panner illustrates the phase setting.

- **[Rich Plate](effects-plate.png)** groups space, tone, motion and level, and stereo echo. Set Pre-delay and Decay in Space.
- **[Stereo Delay](effects-delay.png)** has a shared base time. Tap **Tap tempo** twice to set it in milliseconds. Use each side’s factor to scale that time and its feedback control to adjust repeats.
- **Insert** changes routing. Check where the processor is inserted before enabling a side or changing gain. The two meters in the routing strip show the FX return in dBFS. They cannot measure insert gain reduction.

## Work with banks

Stereo processors share one bank. Dual processors have independent A and B controls. **Fair Compressor M/S** has separate Mid and Side controls with one shared Active switch. **Dual Pitch** shares Mix and High cut across its two voices.

On narrow screens, dense processors show **Channel A** and **Channel B** tabs. Tap a tab or focus it and use Left or Right to switch banks. Switching tabs leaves both channels’ settings intact.

- **[Graphic EQ and True EQ](effects-geq.png)** have 31 frequency bands and a fixed master per bank. Scroll horizontally or use the arrows above the bands. The center line is 0 dB. Dual banks extend through parameter 64.
- **Dual Combinator** has 29 settings per channel. Each of its five bands has a threshold, gain and lock. The Meter menu selects the mixer setting. XR Mix has no per-band meter data to display.

## Compatibility

The [catalog](../web/src/effects.ts) maps 61 algorithm IDs to 898 parameter positions across nine families. The [31 faceplate designs](../web/src/fxDesign.ts) group those controls by function while retaining their original parameter numbers. The server checks the current algorithm ID, reported OSC type and permitted range before sending an edit. Missing or incompatible controls display a dash and stay disabled. Wait for the mixer to report the new parameters after changing algorithms.

The physical units and step counts are reference conversions. Compare them with your firmware before relying on precise values. For Fair Compressor M/S and Dual Enhancer, published layouts disagree. XR Mix expects 13 and 16 controls respectively and blocks edits for the slot if a longer layout is reported.

Parameter mappings use the [XR parameter reference](https://www.scribd.com/document/819735371/Parameters), [X AIR algorithm list](https://github.com/pmaillot/X32-Behringer/blob/master/XAirSetScene.h#L1480-L1546) and [effect parser](https://github.com/pmaillot/X32-Behringer/blob/master/XAir_fxparse1.c). See the [X AIR manual, pages 35–40](https://www.recordcase.de/media/pdf/4f/22/83/Behringer-X-AIR-XR16-User-Manual-EN.pdf#page=35) for processor descriptions.

## Artwork and credits

The faceplates, dial scales, switches and phase diagram are original XR Mix CSS and SVG under the [MIT license](../LICENSE). The screenshots show the XR Mix simulator, which exercises the controls without processing audio. The console uses [Inter](../web/public/licenses/Inter.txt) and [IBM Plex Mono](../web/public/licenses/IBM-Plex-Mono.txt) under the SIL Open Font License, with [Lucide icons and notices](../web/public/licenses/Lucide.txt).

XR Mix is an independent mixer controller. The manufacturers mentioned in the device index have no affiliation with XR Mix and do not endorse it. The index distinguishes documented inspirations from comparisons based on similar controls. The mixer performs the audio processing.
