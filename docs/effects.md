# Effects rack

Open **Effects** and select a slot by name. Its arrow opens the algorithm list. **Changing the algorithm resets that slot**, so switch algorithms in the simulator for exploration. Selecting a slot without opening its list only changes the view.

![Dual Fair Compressor in the simulator with separate controls for channels A and B](effects.png)

- Drag a control vertically, use the arrow keys, or click its value for numeric entry. The dialog previews the closest supported setting. A second operator changing that value invalidates the open editor.
- **Rich Plate** separates space, tone and motion, and stereo echoes. **Stereo Delay** supports tap tempo. Tap twice to set the base time in milliseconds. The L and R factors scale that time.
- **Dual Fair Compressor** has independent A and B controls. The amber display shows the two input gain settings. The six time positions are program choices. **Precision Limiter** separates its gain and timing controls from stereo link and auto gain.
- Graphic equalizers scroll horizontally through 31 bands and a master per bank. Dual banks extend through parameter 64.
- **Insert** changes routing. Check where the processor is inserted before enabling a side or changing gain. The two meters in the routing strip show the FX return. They cannot measure insert gain reduction.

## Compatibility

The catalog maps 61 algorithm IDs to 898 parameter positions across nine panel families. A slot displays only the selected algorithm. The server checks its current ID, the reported OSC type and the permitted range before sending an edit. Missing or incompatible controls stay disabled. Wait for the mixer to report the new parameters after changing algorithms. A simulator can verify the layout and protocol handling, but it cannot reproduce the sound of the hardware.

The physical units and step counts are reference conversions. Compare them with your firmware before relying on precise values. For Fair Compressor M/S and Dual Enhancer, published layouts disagree. XR Mix expects 13 and 16 controls respectively and blocks edits for the slot if a longer layout is reported.

The panel designs take cues from classic rack hardware, including the 480L-style reverb controls and the Fairchild-style compressor described in the [X AIR manual, pages 35–40](https://www.recordcase.de/media/pdf/4f/22/83/Behringer-X-AIR-XR16-User-Manual-EN.pdf#page=35). Parameter mappings use the [XR parameter reference](https://www.scribd.com/document/819735371/Parameters), [X AIR algorithm list](https://github.com/pmaillot/X32-Behringer/blob/master/XAirSetScene.h#L1480-L1546) and [effect parser](https://github.com/pmaillot/X32-Behringer/blob/master/XAir_fxparse1.c). See the [catalog](../web/src/effects.ts) for the exact order, choices and scales.
