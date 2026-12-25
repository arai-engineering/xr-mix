# XR Mix — Vintage FX Rack Design Guide

**Implementation brief · 25 December 2026**  
**Target:** [arai-engineering/xr-mix](https://github.com/arai-engineering/xr-mix)  
**Scope:** FX rack appearance and interaction, not mixer DSP or the underlying control protocol.

## 1. Objective

Redesign the existing FX editors as an original, cohesive collection of vintage-inspired studio processors. The user should recognise the type of processor instantly, find important controls without searching, and operate the mixer with the same precision and safety as today.

Use the current XR Mix console as the foundation. Aim for the clarity and physicality associated with well-designed studio plug-ins, including UAD, without reproducing any manufacturer's faceplate, GUI, logo, or proprietary artwork. The project is a controller for FX implemented by the mixer, not a collection of independently developed DSP emulations.

### Scope and success criteria

- Preserve the existing four-slot rack, routing strip, selection workflow, send/return levels, insert controls, connectivity, confirmation dialogs, and responsive console.
- Replace the largely family-coloured generic panel treatment with **31 reusable XR Mix faceplate archetypes**, covering **all 61 existing algorithm IDs (0–60)**.
- Support each actual stereo, dual-mono and M/S configuration with its own parameter arrangement in a shared visual family.
- Keep every existing exposed parameter, unit, step count, value and control path compatible.
- Use only original, locally generated UI graphics and licensed components. The reference links below are research material; they are not distributable assets.
- Preserve the application's existing fonts, licence notices and visual shell.

The 31 count is a proposed design-system grouping, not a specification from Behringer. The existing XR Mix catalog, rather than a count of the named effects in the manual, determines coverage.

## 2. Intellectual-property boundaries

XR Mix is a public MIT-licensed repository. Open-source licensing does not grant rights to third-party hardware designs, trademarks, plug-in interfaces, product photographs or typefaces.

| Use | Required treatment |
|---|---|
| Common functional controls (rotary knobs, sliders, meters, switches, displays) | Design original XR Mix primitives. Common conventions are acceptable; a distinctive overall composition may still be protected. |
| Vintage equipment as visual reference | Use general material, control type, era and function. Create a different overall impression: own grid, typography, geometry, colours, groupings, labels and panel proportions. |
| Original device names | Use in factual technical documentation, clearly distinguished from proposed functional equivalents. In the actual rack, use the existing XR effect name and XR Mix identity. Avoid marketing implying an official licensed emulation or endorsement. |
| Manufacturer logos, marks, brand typefaces, exact faceplate graphics | Do not reproduce without the relevant permission. Do not rely on removing a logo from an otherwise identical panel. |
| Existing UAD or other software plugin interfaces | Use only as a broad quality/style benchmark. Never trace, screenshot, extract, replicate pixel for pixel or make a visually indistinguishable interface. |
| Third-party photographs and manual illustrations | Link to their source for research. Do not bundle, hotlink into the running application, trace, texture-map or redistribute without verified rights. |
| Original assets | Use self-authored CSS, vector shapes, or independently designed graphics. Record origin and licence, including fonts, icons and any commissioned/generated assets. |

Legal rationale for the EU and Netherlands:

- Copyright can protect original visual expression, photographs and artwork even when users can inspect them on the internet. Ideas, effects and controls should be independently implemented rather than reproducing protected expression. See [Your Europe — Copyright](https://europa.eu/youreurope/business/growing/protecting-intellectual-property/copyright/) and [EUIPO Copyright Knowledge Centre](https://www.euipo.europa.eu/en/copyright-knowledge-centre).
- Design rights can protect the appearance and overall impression of products, including eligible digital designs. A feature dictated exclusively by technical function is treated differently from discretionary visual styling. See [EUIPO design FAQ](https://www.euipo.europa.eu/en/help-centre/design/faq-basic-questions), [BOIP design guidance](https://www.boip.int/en/entrepreneurs/designs/designs), and [EU Design Regulation](https://eur-lex.europa.eu/eli/reg/2002/6/2026-07-01/eng).
- Article 14 of the EU Trade Mark Regulation permits certain necessary or referential trademark uses subject to honest commercial practices. This is not a blanket right to name/brand your product after another manufacturer. See [Regulation (EU) 2017/1001, Article 14](https://eur-lex.europa.eu/eli/reg/2017/1001/oj/eng).
- Use [BOIP's design and trademark resources](https://www.boip.int/en) and [EUIPO](https://www.euipo.europa.eu/) to investigate relevant registered rights before public distribution. A design being old, a product being discontinued, or an app being free is not proof that all rights have expired.

Proposed documentation disclaimer: "XR Mix is an independent mixer-control application and is not affiliated with or endorsed by the manufacturers referenced in the design documentation. Third-party names identify reference equipment; some references are functional analogues, not confirmed emulations."

This is a risk-reduction design policy, not legal clearance. Seek qualified IP advice if a particular design is intended to closely resemble a branded product or if questions arise about public distribution.

## 3. Visual direction: XR Mix vintage rack

### 3.1 Preserve the product identity

- Current application shell: near-black background, neutral graphite surfaces, cyan interactive state, restrained category accents, Inter for interface text and IBM Plex Mono for precise values.
- Use the existing rack structure, four-slot selection, visible algorithm names, send/insert routing and existing navigation.
- Treat the faceplate as a functional editor, not a photograph of equipment. Expand the editor to the available space; do not force a 19-inch rack ratio on a phone.
- Current starting point: [existing FX screenshot](https://github.com/arai-engineering/xr-mix/blob/main/docs/effects.png), [FX documentation](https://github.com/arai-engineering/xr-mix/blob/main/docs/effects.md), [app.css](https://github.com/arai-engineering/xr-mix/blob/main/web/src/app.css), and [FxPanel.svelte](https://github.com/arai-engineering/xr-mix/blob/main/web/src/FxPanel.svelte).

### 3.2 Design language

Use a restrained late-1960s to 1990s studio-industrial aesthetic. Different processor types can convey different eras within one design system.

| Material/element | XR Mix direction |
|---|---|
| Shell and rack chrome | Graphite, matte; preserve existing cyan status and interaction semantics. |
| Analogue dynamics | Warm charcoal, ivory text, subtle metal bevels, amber readouts, large functional controls. |
| Vintage EQ | Slate blue or warm grey, contrasting rotary selectors, clear boost/cut grouping; original palette and geometry. |
| Digital time-based FX | Muted steel, small dark LCD-style readouts, crisp numeric scales; category accents for reverb and delay. |
| Modulation and stereo processing | Muted plum, olive, slate; readable rate/depth/phase labels and meaningful diagrams. |
| Amp, octave and saturation | Warm dark enamel, limited copper or amber accents, clear drive and tone grouping. |
| Texture | Very subtle procedural grain or brushed-metal direction. No photographic scratches, artificial branding, oversized rack screws or fake controls. |
| Typography | Inter for names/labels, IBM Plex Mono for values and units. Do not mimic proprietary manufacturer lettering. |
| Hierarchy | Large essential controls, smaller supporting controls, clear subgroups, generous spacing. |

The styling should be clearly XR Mix even if all the device references are removed. A designer must be able to recognise each processor's function from its control hierarchy, not from copied branding.

### 3.3 Tokens and component language (proposed)

Retain current application tokens; extend them locally for rack panels. Suggested starting values, not mandated colours:

| Token | Suggested value/use |
|---|---|
| app background | #101216 (existing) |
| app text | #E4E9EF (existing) |
| interactive accent | #5BE2CE (existing) |
| faceplate base | #2D3339 |
| analogue faceplate | #302D27 |
| plate ink | #F0E7D5 |
| LCD well | #111B1D |
| amber readout | #FFD18A |
| steel | #58636B |
| active/warning/clip | Preserve existing semantics. Never reuse warning red as decoration. |

Choose a modest set of material and geometry variants rather than 31 bespoke drawing systems. Propose a standard knob size of 56–72 CSS px at desktop, 72–84 for key controls where space permits, and at least 44 px touch hit targets; these are design targets. Use a minimum 4.5:1 contrast for normal-size text wherever possible, and verify contrast after applying textures. Avoid tiny hardware-style lettering.

### 3.4 Reusable primitives

- **Faceplate:** header with FX slot, algorithm name, category, channel mode and honest engine state; material tokens, group grid, usable width; no manufacturer branding.
- **Rotary control:** own cap, pointer, scale and persistent numerical value; current vertical relative drag, keyboard input, fine adjustment and exact numeric entry.
- **Selector:** detented positions for real enum choices; labels remain accessible and match the current index values.
- **Switch:** explicit on/off text, pressed state and clear focus; do not mimic power states that the device does not report.
- **Fader bank:** graphic EQ and appropriate digital controls; meaningful centre position/scale, keyboard editing, master gain where present.
- **Readout:** numerical LCD or amber display driven by real controller state. A parameter value is not a signal-level meter.
- **Meter:** use existing live mixer telemetry only, with units and source labels. The rack's FX return meters are not compressor gain-reduction meters, particularly in insert mode. Do not invent VU, GR, phase correlation, clipping, spectral balance or band meters.
- **Diagram:** use restrained original illustrations of relationships, e.g. delay taps or LFO phase, only when they reflect available parameter values. Label illustrative graphics as such; they are not measured audio or an exact transfer-function model.
- **Channel-bank layout:** one shared stereo bank, two independent A/B banks, or Mid/Side banks according to the effect catalog. Put shared parameters outside independent banks only when the catalog defines them as shared.
- **Unavailable state:** preserve disabled controls, dash readout and explanatory compatibility status. No attractive but inert controls that look writable.

## 4. Complete faceplate and reference matrix

**D = documented inspiration** in the uploaded X AIR manual or XR16 product information document.  
**E = functional equivalent**, proposed because the available controls or processing design are similar; not claimed as the actual Behringer model.  
The following URLs point to hardware photographs, product galleries, scanned brochures, period advertisements, or manufacturer diagrams. Use them as design research only. For unavailable original hardware, a related reference or documentation is identified explicitly.

IDs and exact algorithm labels come from the current [web/src/effects.ts catalog](https://github.com/arai-engineering/xr-mix/blob/main/web/src/effects.ts). Numbers are zero-based OSC algorithm IDs, not user-facing numbering.

| Panel ID / original XR Mix archetype | Algorithms (ID — existing UI name) | Reference devices and image links | Original faceplate direction / essential interactions |
|---|---|---|---|
| reverb-studio | 0 Hall; 1 Ambience; 2 Rich Plate; 3 Room; 4 Chamber; 8 Gated Reverb; 9 Reverse Reverb | **D:** [Lexicon 480L + LARC — photos](https://retrogearshop.com/products/lexicon-480l-v3-01-larc); [Lexicon 300 — photos](https://studiorepair.com/gallery/Lexicon/300/) (alternative documented reference for gated/reverse) | Studio digital reverb; graphite/slate, clear decays and large time readouts, separate space/tone/motion groups. Rich Plate/Room expose stereo echo; Chamber exposes reflections; Gated/Reverse expose envelope controls. |
| reverb-compact | 5 Plate; 21 Delay + Reverb; 22 Chorus + Reverb; 23 Flanger + Reverb | **D:** [Lexicon PCM70 — front-panel photo gallery](https://studiorepair.com/gallery/Lexicon/PCM_70/index.html), [Lexicon product archive](https://lexiconpro.com/en-US/products/pcm70) | Compact digital panel with original two-zone layout. Plate has space/tone; combined effects have two independently identifiable functional sections and balance/mix. PCM70 attribution for combined chamber algorithms concerns the reverb component. |
| reverb-vintage | 6 Vintage Reverb | **D:** [EMT 250 — original 1976 brochure with photograph](https://tile.loc.gov/storage-services/master/mbrs/recording_preservation/manuals/EMT%20Courier%2026%20%28June%201976%29.pdf#page=1) | Warm metal, broad time/tone controls, front/rear output choice, vintage toggle; a restrained original lever-inspired control treatment, not the iconic EMT housing. |
| reverb-room | 7 Vintage Room | **D:** [Quantec QRS — front panel gallery](https://retrogearshop.com/products/quantec-qrs-room-simulator-serviced) | Technical room simulator, narrow dark readout; distinguish early reflections from tail and tone. Expose freeze only as catalog-defined. |
| delay-twin | 10 Stereo Delay | **E:** [Eventide TimeFactor — product photos](https://www.eventideaudio.com/pedals/timefactor/) | Shared large time and tap button; L/R factors, offset, per-side feedback, routing mode and filters. Original L/R timing lanes; not a pedal clone. |
| delay-multitap | 11 3-Tap Delay | **E:** [Yamaha D5000 — period product photograph](https://www.worldradiohistory.com/Archive-All-Audio/Mix-Magazine/90s/95/Mix%201995-06.pdf#page=37); [operating manual, independent tap time/level/pan](https://usa.yamaha.com/files/download/other_assets/3/319313/D5000E1.pdf#page=11) | Original three-column timing matrix (base, A, B) with gains and pan; master feedback and filters; show cross-feed, mono and dry switches. |
| delay-rhythm | 12 4-Tap Delay; 24 Delay + Chorus; 25 Delay + Flanger | **E for 12, D for 24/25:** [TC Electronic D-Two — brochure with front panel](https://www.fullcompass.com/common/files/382-tcelectronicDTwoBrochure.pdf#page=1); [hardware manual](https://mediadl.musictribe.com/download/software/tcelectronic/tc_electronic_d-two_manual_english.pdf#page=22) | Rhythm-oriented readout and repeated tap columns for ID 12. For combinations, one delay section and a separate modulation section, balance and pattern. Use clear fractional timing labels. |
| modulation-chorus-flanger | 13 Chorus; 14 Flanger | **E:** [TC Electronic 1210 — hardware photos](https://reverb.com/item/73358959-tc-electronic-1210-spatial-expander-stereo-chorus-flanger-rack-unit-late-80s); [manufacturer manual](https://service-tcgroup.tcelectronic.com/media/1210_MANUAL.pdf) | Stereo modulation, central rate/mix, L/R depth/delay paired controls, tone. Flanger adds feedback and feedback cuts; chorus uses wave and spread. |
| modulation-phase-pan | 15 Phaser; 19 Panner | **E:** [Eventide ModFactor — product photos](https://www.eventideaudio.com/pedals/modfactor/); [TremoloPan functional reference](https://cdn.eventideaudio.com/manuals/h9000/2.2.11/content/appendix/algorithms/92_ModFactor.html) | Original oscillator/phase display, rate/depth, modulation envelope. Phaser has stages/resonance/base; panner has envelope speed and depth. Do not show unsupported waveform or parameter. |
| modulation-dimension | 16 Dimensional Chorus | **D:** [Roland SDD-320 Dimension D — front photo](https://commons.wikimedia.org/wiki/File%3ARoland_SDD-320_Dimension_D.jpg) | Compact original four-mode button bank with independent toggles, signal mode, active and dry. No copied Roland panel or exact switch appearance. |
| modulation-filter | 17 Mood Filter | **D:** [Minimoog Model D — museum hardware photo](https://commons.wikimedia.org/wiki/File%3AMinimoog_model_D_%28early_1970s%29%2C_MIM_PHX.jpg); [manufacturer manual](https://api.moogmusic.com/sites/default/files/2022-11/Minimoog_Model_D_Manual.pdf#page=15) | Synth-inspired filter section plus modulation and input groups. Prioritise cutoff/base, resonance, filter type, slope, drive, envelope and sidechain. No keyboard or unrelated synth controls. |
| modulation-rotary | 18 Rotary | **D:** Leslie rotating-speaker family; [Leslie 122 — cabinet photo](https://commons.wikimedia.org/wiki/File%3ALeslie_122.jpg) (representative model, not named by Behringer) | Original cabinet-inspired grille texture used sparingly; prominent Slow/Fast and Run/Stop choices; acceleration, low/high speed, distance, balance and mix. |
| octave-sub | 20 Sub Octaver | **E:** [BOSS OC-2 — original pedal reference](https://www.boss.info/global/products/oc-2/); [manufacturer illustration](https://cdn.roland.com/assets/media/pdf/OC-2_PSA_OM.pdf#page=1) | Two independent compact octave strips with Dry, −1 and −2 octave gains, range and active. Adapt to rack form, not a BOSS pedal silhouette. |
| delay-modulation | 26 Modulation Delay | **E:** [Eventide H9 Max — product photo](https://www.eventideaudio.com/pedals/h9-max/); [SpaceTime algorithm functional reference](https://cdn.eventideaudio.com/manuals/h90/1.8.5/content/algorithms/multi.html) | Original modular delay/modulation/reverb sections; visible serial/parallel arrangement controlled by real routing. SpaceTime is a functional analogue, not evidence of origin. |
| eq-graphic | 27 Dual GEQ; 28 Stereo GEQ; 29 Dual True EQ; 30 Stereo True EQ | **E for GEQ:** [dbx 1231 — hardware product photos](https://dbxpro.com/en-US/products/1231); **D for TruEQ:** [Behringer UltraCurve DEQ2496 — front-panel photo](https://www.gear4music.com/Recording-and-Computers/Behringer-DEQ2496-Ultracurve-Processor/6FP) | Shared high-density fader geometry, 31 bands + master per bank. Distinct GEQ and True EQ material or header treatments; retain correct labels/calibration. Full A/B banks for dual, one bank for stereo. |
| dynamics-deesser | 31 Dual De-Esser; 32 Stereo De-Esser | **D:** [SPL 1219 — Analog Elemental Series manufacturer front-panel illustrations](https://spl.audio/wp-content/uploads/Analog_Elementals_BA_E.pdf#page=1); [related SPL De-Esser hardware photo](https://spl.audio/wp-content/uploads/DeEsser_Keyboards.pdf#page=1) | Two reduction bands per logical side, voice selector(s), stereo/M/S detection choice where provided. No fake sibilance detection lights or GR meter. |
| eq-program | 33 Stereo EQP; 34 Dual EQP | **D:** [Pultec EQP-1A — manufacturer product photos](https://pulsetechniques.com/products/eqp-1a) | Analogue programme equaliser: original low section (boost/frequency/attenuation), high section (width/boost/frequency/attenuation), gain, active, transformer. Duplicate bank for dual. |
| eq-midrange | 35 Stereo PQ5; 36 Dual PQ5 | **D:** [Pultec MEQ-5 — manufacturer product photos](https://pulsetechniques.com/products/meq-5) | Original three-section passive EQ layout with low boost, mid cut and high boost; clearly distinguish frequency selectors. Match EQP material but not its control layout. |
| dynamics-transient | 37 Wave Designer | **D:** [SPL Transient Designer — manufacturer-hosted rack photograph](https://spl.audio/wp-content/uploads/TD4_Recording.pdf#page=1) | Two A/B banks, bipolar attack and sustain, gain. Strong centre indicators. No imaginary waveform or GR. |
| dynamics-limiter | 38 Precision Limiter | **D:** Sony Oxford Dynamics; [Sony OXF-R3 console photo and history](https://www.sony.co.jp/en/Products/proaudio/en/history/); [Oxford Dynamics lineage](https://sonnox.com/products/sonnox-oxford-r3-bundle) | Original precision-console style: gain, squeeze, knee, time constants, stereo link, auto gain. Use console lineage rather than reproducing the current Sonnox software interface. No claim that a separate original Oxford limiter rack exists. |
| dynamics-multiband | 39 Stereo Combinator; 40 Dual Combinator | **E:** [TC Electronic DBMAX — period hardware front panel](https://www.worldradiohistory.com/Archive-All-BC-Engineering/BE/90s/BE-1999-02.pdf#page=68) | Original digital mastering panel with global compression/crossover/SBC settings and five aligned band strips (threshold, gain, lock). Two full banks for dual; collapse or tab banks on narrow layouts without hiding access. Meter chooser remains functional; no invented band telemetry. |
| dynamics-vari-mu | 41 Stereo Fair Compressor; 42 Fair Compressor M/S; 43 Dual Fair Compressor | **D:** [Fairchild 670 — original hardware photo](https://commons.wikimedia.org/wiki/File%3AFairchild_Model_670_Compressor.jpg) | Warm vintage treatment; large Input/Threshold controls, six-position Time selector, smaller Bias/Balance/Gain. Stereo one bank; M/S two named banks and shared active; Dual A/B with own active. Amber state readout only unless true telemetry exists. |
| dynamics-optical | 44 Stereo Leisure Compressor; 45 Dual Leisure Compressor | **D:** [Teletronix LA-2A — Universal Audio hardware catalogue, p. 5](https://media.uaudio.com/downloads/UA_Catalog.pdf#page=5) | Spacious two-control hierarchy for Gain and Reduction, Compress/Limit choice, output and active. Original warm neutral panel; no duplicate LA-2A scale artwork or VU meter. |
| dynamics-fet | 46 Stereo Ultimo Compressor; 47 Dual Ultimo Compressor | **D:** [UREI 1176LN Rev. E — original hardware photos](https://retrogearshop.com/products/urei-1176ln-vintage-rev-e) | Dark metal and bright legible values; Input/Output prominent; Attack/Release controls and actual ratio selector (including All). Avoid exact numbered badge, ratio-button arrangement and logo. |
| enhance-spectrum | 48 Dual Enhancer; 49 Stereo Enhancer | **D:** [SPL Stereo Vitalizer MK2 — manufacturer photo](https://spl.audio/en/spl-produkt/stereo-vitalizer-mk2-2/) | Three independently labelled tone sections, output and solo; spread control only in stereo variant. Respect the existing Dual Enhancer layout guard. |
| enhance-harmonics | 50 Dual Exciter; 51 Stereo Exciter | **D:** [Aphex Aural Exciter — original hardware brochure](https://www.preservationsound.com/wp-content/uploads/2011/01/Aphex_exciter.pdf#page=3) | Clear tune/peak/zero-fill, timbre/harmonics and mix/solo zones; original temperature-neutral palette and readable bipolar marks. |
| image-stereo | 52 Stereo Imager; 53 Edison | **D:** [Behringer Edison EX1 — front panel illustration](https://manuals.plus/m/e371de9dadc28a11bc42103f8e11f9ef4b0ebaaecf475f1d3f2d8663409ad7d7.pdf#page=1); [hardware photos](https://reverb.com/en-nl/item/94165250-behringer-edison-ex-1-stereo-image-enhancer) | Original stereo matrix panel; Stereo Imager groups balance/pan and shelf controls. Edison groups stereo/M/S I/O and spread/centre. A derived schematic may describe routing but never impersonate a live correlation meter. |
| enhance-contour | 54 Sound Maxer | **D:** [BBE Sonic Maximizer 482i — manufacturer product photo](https://www.bbesound.com/products/sonic-maximizers/482i.aspx) | Two clean channels with low contour, process, gain and active. Distinct original panel/knob geometry. |
| amp-direct | 55 Dual Guitar Amp; 56 Stereo Guitar Amp | **D:** Tech 21 SansAmp family; [SansAmp Classic — manufacturer hardware photo](https://www.tech21nyc.com/products/sansamp-2/classic/) (representative model, not a confirmed exact revision) | Direct amp interface: preamp/drive, character (buzz/punch/crunch), low/high EQ, level, cabinet toggle. Do not invent amp models or cab choices. |
| amp-tube | 57 Dual Tube Stage; 58 Stereo Tube Stage | **E:** [Thermionic Culture Vulture — manufacturer product photo](https://www.thermionicculture.com/products/culture-vulture.html) | Warm graphite/copper original faceplate with drive, separately editable even/odd harmonics, gain; separate filter and shelving section. No fictitious triode/pentode hardware switches. |
| pitch-harmonizer | 59 Dual Pitch; 60 Stereo Pitch | **E:** [Eventide H3000 Ultra-Harmonizer — original hardware archive](https://www.eventideaudio.com/rackmount/h3000/); [manufacturer front-panel documentation](https://cdn.eventideaudio.com/uploads/2024/05/04252024113325-0001-1.pdf#page=8) | Clear signed semitone/cents values, delay, mix and cuts; show gain/pan for dual voices as catalogued. Keep the two voice banks and shared controls in the actual catalog order. |

### Attribution caveats

- The X AIR user manual (§10, printed pp. 35–42) is the main source of documented inspirations. The XR16 product information PDF (printed pp. 5–12) supplies additional associations, such as SPL 1219, Sony Oxford Dynamics and the Roland Dimension D.
- Behringer's documents conflict on Delay + Flanger: the X AIR user manual identifies TC Electronic D-Two, whereas the XR16 product information document identifies Lexicon PCM70. The design matrix uses D-Two as the reference and records the discrepancy.
- The manual calls ID 12 Rhythm Delay and ID 19 Stereo Tremolo; the application calls these 4-Tap Delay and Panner. It also labels the combined chamber effects more generally as "+ Reverb". Retain the application's exact labels and bindings.
- Graphic EQ and True EQ deliberately share one layout concept with different reference devices. If a separate surface treatment is desirable, implement it as a variant, not another parameter editor.
- Some references are representative family models, not exact revisions. Oxford Dynamics is a digital processor lineage, not a standalone original rack faceplate. Treat the displayed product photographs and software-related documentation solely as research material.

## 5. Codebase integration

References were checked against public repository main on 25 December 2026. Re-check the actual branch before work; do not assume the reference revision is still current.

| Current file | Role / redesign instruction |
|---|---|
| [web/src/effects.ts](https://github.com/arai-engineering/xr-mix/blob/main/web/src/effects.ts) | Source of truth for 61 algorithm IDs, parameter indices, groups, labels, wire options, physical units, steps. Never reorder array entries or parameter positions to match a visual layout. |
| [web/src/FxPanel.svelte](https://github.com/arai-engineering/xr-mix/blob/main/web/src/FxPanel.svelte) | Existing editor and safety guards. Extract view layout from interaction/binding logic; keep common editor and availability checks. |
| [web/src/fxDisplay.ts](https://github.com/arai-engineering/xr-mix/blob/main/web/src/fxDisplay.ts) | Existing family finishes, normalized/physical/display conversions. Retain conversion behaviour; add separate design metadata if necessary. |
| [web/src/Control.svelte](https://github.com/arai-engineering/xr-mix/blob/main/web/src/Control.svelte) | Existing rotary, fader and band behavior. Extend CSS and rendering variants without forking interaction or altering values. |
| [web/src/Rack.svelte](https://github.com/arai-engineering/xr-mix/blob/main/web/src/Rack.svelte) | Slot selector and routing. Preserve current replacement confirmation, selected slot, send/insert state and FX return meter source. |
| [web/src/mixer.svelte.ts](https://github.com/arai-engineering/xr-mix/blob/main/web/src/mixer.svelte.ts) | Central mixer state and write path. Retain existing state synchronization, permission and connectivity logic. |
| [src/fx-types.json](https://github.com/arai-engineering/xr-mix/blob/main/src/fx-types.json) | Existing backend catalog of wire parameter types. Design changes must not modify this unless a separate verified protocol correction is underway. |
| [web/tests/effects.spec.ts](https://github.com/arai-engineering/xr-mix/blob/main/web/tests/effects.spec.ts) | Existing automated coverage for all 61 algorithms, scales, writable values and compatibility. Extend; do not weaken. |
| [docs/effects.md](https://github.com/arai-engineering/xr-mix/blob/main/docs/effects.md) | Existing usage and firmware compatibility notes. Update screenshots and documentation after implementation. |

### Proposed architecture

Keep effect definition (what exists), binding (how it is controlled), and panel presentation (how it looks) separate. A catalog of visual metadata may associate IDs with an archetype, material, layout mode and selected parameter groups. Example shape:

```ts
type PanelMode = 'single' | 'stereo' | 'dual' | 'mid-side';

type PanelDesign = {
  archetype: string;
  mode: PanelMode;
  material: 'digital' | 'analogue' | 'filter' | 'utility' | 'amp';
  // Optional parameter display order and UI sections use existing indices,
  // never new OSC indices or invented mixer parameters.
  featuredIndices?: readonly number[];
};
```

- Store metadata in a proposed `web/src/fxDesign.ts` or similar. Use zero-based algorithm IDs from `effects.ts` and immutable parameter indices for every control.
- Design within a shared `FxPanel` plus composition primitives; do not create 61 independent controllers or 31 almost identical Svelte state implementations.
- Each parameter has one canonical binding, even if a featured readout repeats its value. Never bind a knob by its position after sorting the array visually.
- A visual grouping may reorder presentation only, without reordering `effect.params` or modifying the existing OSC mapping `/fx/N/par/01` to `params[0]`.
- Preserve keyboard accessibility, exact-value dialogs, arrow keys and quantisation via existing `physical`/ `normalized`/ `display` functions. Use the existing numeric stale-value protection and guarded `fxType` command.
- Retain compatibility guards for Fair Compressor M/S (ID 42) and Dual Enhancer (ID 48). Current documentation states that the expected 13 and 16 controls must not be writable when firmware exposes an incompatible longer layout.
- Existing software has a simulated demo rack; visual tests may use the simulator, but the simulator does not produce actual effect audio. Do not infer emulation quality from a UI screenshot.

### Responsive composition

- Desktop: preserve rack's selection/routing context; use horizontal functional grouping rather than a wall of equally sized controls. Central panel may wrap naturally.
- Tablet: use two or more groups where they fit; preserve live state, bank labels and important actions. Adapt control spacing before shrinking fonts.
- Mobile: stack groups; use clear tabs or segmented navigation for very dense independent banks (especially combiner and graphic EQ), with obvious access to both A and B. Preserve each parameter's identity and context. Only an intentional EQ fader area may scroll horizontally; the rest of the app must not overflow.
- Offer full text labels and visible units; use keyboard-focus indicators and accessible names. Use larger hit areas where touch is likely. Respect reduced motion.
- Ensure all text is readable at 100% and 200% zoom. Do not compress controls into decorative fixed-ratio device renderings.

## 6. Implementation sequence

1. **Baseline.** Run the current simulator and review the existing desktop, tablet and phone views. Capture visual baseline and run current tests. Verify repository instructions and actual branch.
2. **Mapping.** Create the design registry and a coverage test for exactly IDs 0–60, each mapped once. Record device inspirations in documentation only. Verify each visual parameter resolves to the current catalog index.
3. **Primitives.** Implement shared finish tokens, faceplate structure, knobs, selectors, switches, readouts, fader and bank compositions using existing dependencies and fonts.
4. **Prototype contrasting families.** Build Hall/Rich Plate, Stereo Delay, Stereo Fair Compressor, Dual Fair Compressor, Stereo EQP, Stereo Leisure Compressor, Dual GEQ and Stereo Tube Stage. Review originality, readability, exact values and responsiveness before applying the style throughout.
5. **Expand.** Implement all remaining archetypes using shared components. Complete all 61 IDs, including the dense dual bank cases.
6. **Testing and release.** Run build/check and Playwright coverage. Extend snapshot/interaction tests, update documentation/screenshots, and perform a safe live-hardware check only when authorised. Keep changes scoped to presentation unless a separately reviewed bug is discovered.

## 7. Definition of done

- [ ] All 61 algorithm IDs render the intended design; registry has no missing or duplicate ID mappings.
- [ ] Every catalogued parameter has a reachable control or an intentional read-only/unavailable state; label, unit, current value and choice index remain correct.
- [ ] All existing write guards, stale numeric-entry protections, slot-change confirmations, routing and insert behaviors are preserved.
- [ ] Stereo, dual A/B and Fair M/S layouts correctly reflect independent/shared parameter banks. Graphic EQ has 32 controls per bank; dual GEQ/True EQ expose all 64 parameters. Dual Combinator exposes both 29-parameter banks.
- [ ] Existing simulator tests pass; extend the coverage loop to assert archetype/mode and no unreachable controls. Keep the existing algorithm-switch and scale reversibility tests.
- [ ] Validate `bun run check`, `bun run build` and `bun run test:e2e` in `web/`, using the project’s simulator/test prerequisites. Do not change protocol tables merely to make styling tests pass.
- [ ] Capture screenshots at representative widths (1440, 1024, 768 and 390 CSS px) and with long labels / dense banks; 200% browser zoom, dark theme, keyboard-only and touch testing.
- [ ] No clipped text, overlapping controls, hidden parameters, misleading telemetry, fake signal lights or unjustified scroll traps.
- [ ] Original visual identity confirmed by side-by-side inspection against reference hardware and UAD; no third-party branding, exact compositions, copied textures, photographs or extracted assets in the shipped app.
- [ ] Asset provenance and licences recorded; existing MIT licence and third-party font/icon notices preserved.
- [ ] Update `docs/effects.md` and screenshot(s) using the new XR Mix UI only.

## Sources

1. Uploaded X AIR User Manual, `M_BE_0605-AAA_X-AIR_EN.pdf`, section 6.10 and section 10 (printed pp. 23 and 35–42).
2. Uploaded XR16 Product Information Document, `behringer_xr16_manual.pdf`, printed pp. 4–12.
3. [XR Mix repository](https://github.com/arai-engineering/xr-mix), main; [current FX catalog](https://github.com/arai-engineering/xr-mix/blob/main/web/src/effects.ts) and [compatibility documentation](https://github.com/arai-engineering/xr-mix/blob/main/docs/effects.md). Repo's documentation reports 61 FX IDs and 898 parameter positions across nine existing panel families.
4. Manufacturer and archive image references are linked in the device matrix; they are research links, not asset licences.
5. Legal sources are linked in section 2. No individual trademark, design registration, or copyright clearance has been performed.

