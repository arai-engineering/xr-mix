import { designs, type PanelDesign } from '../web/src/fxDesign'

type Source = {
  device: string
  kind: 'Documented inspiration' | 'Functional equivalent'
}

// Keep equipment names in the documentation, outside the console bundle.
// Documented sources are the X AIR manual and XR16 product information linked in the device index.
const documented = (device: string): Source => ({ device, kind: 'Documented inspiration' })
const equivalent = (device: string): Source => ({ device, kind: 'Functional equivalent' })
const sources: Record<PanelDesign['archetype'], Source> = {
  'reverb-studio': documented('Lexicon 480L + LARC'),
  'reverb-compact': documented('Lexicon PCM70'),
  'reverb-vintage': documented('EMT 250'),
  'reverb-room': documented('Quantec QRS'),
  'delay-twin': equivalent('Eventide TimeFactor'),
  'delay-multitap': equivalent('Yamaha D5000'),
  'delay-rhythm': documented('TC Electronic D-Two'),
  'modulation-chorus-flanger': equivalent('TC Electronic 1210'),
  'modulation-phase-pan': equivalent('Eventide ModFactor'),
  'modulation-dimension': documented('Roland SDD-320 Dimension D'),
  'modulation-filter': documented('Minimoog Model D'),
  'modulation-rotary': documented('Leslie rotating speakers'),
  'octave-sub': equivalent('BOSS OC-2'),
  'delay-modulation': equivalent('Eventide H9 Max / SpaceTime'),
  'eq-graphic': equivalent('dbx 1231'),
  'dynamics-deesser': documented('SPL 1219'),
  'eq-program': documented('Pultec EQP-1A'),
  'eq-midrange': documented('Pultec MEQ-5'),
  'dynamics-transient': documented('SPL Transient Designer'),
  'dynamics-limiter': documented('Sony Oxford Dynamics'),
  'dynamics-multiband': equivalent('TC Electronic DBMAX'),
  'dynamics-vari-mu': documented('Fairchild 670'),
  'dynamics-optical': documented('Teletronix LA-2A'),
  'dynamics-fet': documented('UREI 1176LN Rev. E'),
  'enhance-spectrum': documented('SPL Stereo Vitalizer MK2'),
  'enhance-harmonics': documented('Aphex Aural Exciter'),
  'image-stereo': documented('Behringer Edison EX1'),
  'enhance-contour': documented('BBE Sonic Maximizer 482i'),
  'amp-direct': documented('Tech 21 SansAmp family'),
  'amp-tube': equivalent('Thermionic Culture Vulture'),
  'pitch-harmonizer': equivalent('Eventide H3000 Ultra-Harmonizer')
}

const envelope = documented('Lexicon 480L + LARC or Lexicon 300')
const trueEq = documented('Behringer UltraCurve DEQ2496')
const exceptions: Partial<Record<number, Source>> = {
  8: envelope,
  9: envelope,
  12: equivalent('TC Electronic D-Two'),
  29: trueEq,
  30: trueEq
}

// Each tip follows the controls on one specific algorithm, indexed by /fx/N/type.
const notes: Record<number, string> = {
  0: 'Set Decay for the length of the tail. Increase Pre-delay to leave space for the first syllable or drum hit.',
  1: 'Lower Tail gain to keep the room sound close. Adjust Modulation separately to add movement.',
  2: 'Set the plate decay first, then stagger Echo L and Echo R. Each side has its own feedback control.',
  3: 'Choose Size and Decay for the room, then use Shape and Spin to adjust how the tail develops.',
  4: 'Set Delay L and Delay R for the first reflections. Bring up their levels separately against the reverb tail.',
  5: 'Start with Decay and Damping, then try a small amount of Mod depth and adjust Mod speed by ear.',
  6: 'Compare Front and Rear under Output, then toggle Vintage while keeping Decay fixed.',
  7: 'Use ER left, ER right and ER level to place the early reflections. Adjust Rev delay and Decay for the tail.',
  8: 'Use Attack to shape the start and Decay to fit the gated tail between drum hits.',
  9: 'Adjust Rise to shape the swell, then set Decay in milliseconds to fit the phrase.',
  10: 'Tap twice to set the shared Time. Choose a factor on each side and use Offset for finer timing differences.',
  11: 'Set the base Time and pan first. Give taps A and B different factors, then balance their gains and pan positions.',
  12: 'Set the base Time, then choose factors and gains for taps A, B and C. The X AIR manual calls this Rhythm Delay.',
  13: 'Set Speed and Mix in the center. Try different left and right delays before increasing Spread.',
  14: 'Choose the sweep speed and depth, then raise Flanger FB gradually. Use the feedback cuts to narrow the range of frequencies that repeat.',
  15: 'Choose Stages and Base before adjusting Resonance. The phase diagram illustrates the Phase setting.',
  16: 'Try the four mode buttons individually or in combination. Dry and Active switch independently.',
  17: 'Choose the filter Mode and Slope, then sweep Base with Resonance low. Add movement with Depth or Env mod.',
  18: 'Set the low and high speeds, then switch between Slow and Fast to check acceleration. The Leslie 122 is a representative example of this family.',
  19: 'Set Speed and Depth, then adjust Phase to change the timing between sides. The X AIR manual calls this Stereo Tremolo.',
  20: 'Choose Range for each channel. Start with Dry and blend in the first lower octave before adding the second.',
  21: 'Choose a delay Pattern and set Decay, then balance the echoes against the tail. The PCM70 reference applies to the reverb section.',
  22: 'Set chorus Speed and Depth before blending in the reverb with Balance. The PCM70 reference applies to the reverb section.',
  23: 'Adjust Flanger FB and reverb Damping separately, then set Balance and Mix. The PCM70 reference applies to the reverb section.',
  24: 'Set Time and Pattern for the repeats. Adjust chorus Speed and Depth independently before setting Balance.',
  25: 'Choose a delay Pattern and use Speed to set the flanger sweep. The X AIR manual names the D-Two, while the XR16 product sheet names the Lexicon PCM70.',
  26: 'Compare Serial and Parallel under Routing with Time and Decay held constant. Use Balance and Mix to refine the blend.',
  27: 'Select channel A or B before adjusting a band. Its Master fader stays in view as you scroll through the 31 bands.',
  28: 'Use the center line as the 0 dB reference. One set of 31 bands and a Master fader adjusts both sides together.',
  29: 'Scroll through the frequency bands in each channel independently. Master stays in view so you can match the two output levels.',
  30: 'Select a value under a fader to enter its gain in dB. The stereo bank shares all 31 band settings and Master.',
  31: 'Choose a Voice setting for each channel and adjust its Low and High reduction controls separately.',
  32: 'Choose Stereo or Mid/side detection with Mode. Listen to the Main and Side settings as you adjust each reduction band.',
  33: 'Choose the low frequency before combining boost and attenuation. Use High width to shape the upper boost.',
  34: 'Choose low and high frequencies independently for A and B. Use each channel’s Gain to match levels when comparing Active settings.',
  35: 'Choose the middle frequency to cut, then use the low and high boosts to shape the frequencies on either side.',
  36: 'Set each channel’s mid cut frequency and amount separately. Compare the low and high boosts with the individual Active switches.',
  37: 'Start with Attack and Sustain centered. Adjust the initial hit with Attack and the sound that follows with Sustain.',
  38: 'Set Input and Squeeze, then adjust Attack and Release. The Oxford reference comes from digital console processing.',
  39: 'Use Solo band to isolate a range while setting its Threshold and Gain. Meter selects a mixer setting and supplies no live band readings to XR Mix.',
  40: 'Choose A or B before adjusting the five band strips. Each channel has its own crossover controls, band locks and Meter selection.',
  41: 'Adjust Input and Threshold together, then compare the six Time programs. Use Gain to match the output level.',
  42: 'Set independent thresholds and Time programs for Mid and Side. The shared Active switch affects both banks.',
  43: 'Choose a Time program for each channel and set its Input and Threshold. A and B have separate Active switches.',
  44: 'Choose Compress or Limit, then balance Reduction against Gain. Use Output for the final level adjustment.',
  45: 'Select Compress or Limit separately for A and B. Match each channel’s output while adjusting Reduction.',
  46: 'Set Input and Output, then compare the Ratio settings, including All. Use Attack and Release to shape the response.',
  47: 'Choose the ratio and timing for each channel. Adjust Output separately on A and B when comparing input settings.',
  48: 'Set the bass and high frequencies for each channel, then use Mid Q to shape the middle band. Spread is available only on Stereo Enhancer.',
  49: 'Balance the bass, mid and high gains before increasing Spread. Use Output to match the level for comparison.',
  50: 'Use Solo on one channel at a time to hear changes to Tune and Harmonics. Return to the full signal to set Mix.',
  51: 'Set Tune and Peak first. Adjust Timbre and Harmonics while listening to the effect, then blend it back with Mix.',
  52: 'Adjust Mono pan and Stereo pan separately, then set Balance. Choose a shelf frequency before adjusting its gain and Q.',
  53: 'Check the Input and Output formats before changing Spread. Use LMF spread to adjust the lower frequencies separately.',
  54: 'Set Low contour and Process on each channel. Match Gain before using Active to compare the sound.',
  55: 'Set Preamp and Drive independently on A and B, then compare their Cabinet settings. The SansAmp Classic is a representative model.',
  56: 'Set Preamp and Drive, then adjust Buzz, Punch and Crunch one at a time. The SansAmp Classic is a representative model.',
  57: 'Choose Drive for each channel, then compare Even and Odd harmonics at a matched output level.',
  58: 'Balance Even and Odd harmonics before adjusting the low and high shelves. Use Gain to compensate for level changes.',
  59: 'Set pitch, delay, gain and pan for each voice. Mix and High cut affect both voices.',
  60: 'Set the interval in Semitones and fine-tune it with Cents. Use Delay and Mix to blend the shifted sound with the original.'
}

export function reference(id: number): Source & { note: string } {
  if (!designs[id] || !notes[id]) throw new RangeError(`Missing reference for FX ${id}`)
  return { ...(exceptions[id] ?? sources[designs[id].archetype]), note: notes[id] }
}
