// Layout only. Every number is a zero-based index into the algorithm's original
// params array. A repeated bank offsets the same layout, never the OSC paths.
type Material = 'slate' | 'steel' | 'plum' | 'olive' | 'warm' | 'enamel' | 'blue' | 'nickel' | 'black'
type Mode = 'single' | 'stereo' | 'dual' | 'mid-side'
type Plate = { category:string, material:Material }
const plate = (category:string, material:Material):Plate => ({category,material})

const plates = {
  'reverb-studio': plate('Digital reverb','slate'),
  'reverb-compact': plate('Compact reverb','steel'),
  'reverb-vintage': plate('Vintage reverb','warm'),
  'reverb-room': plate('Room simulator','black'),
  'delay-twin': plate('Digital delay','steel'),
  'delay-multitap': plate('Multi-tap delay','slate'),
  'delay-rhythm': plate('Rhythm delay','steel'),
  'modulation-chorus-flanger': plate('Modulation','plum'),
  'modulation-phase-pan': plate('Modulation','plum'),
  'modulation-dimension': plate('Spatial modulation','blue'),
  'modulation-filter': plate('Modulated filter','olive'),
  'modulation-rotary': plate('Rotating speaker','olive'),
  'octave-sub': plate('Subharmonics','enamel'),
  'delay-modulation': plate('Multi-effect','slate'),
  'eq-graphic': plate('Graphic equalizer','black'),
  'dynamics-deesser': plate('De-esser','steel'),
  'eq-program': plate('Program EQ','blue'),
  'eq-midrange': plate('Midrange EQ','blue'),
  'dynamics-transient': plate('Transient shaper','olive'),
  'dynamics-limiter': plate('Dynamics','slate'),
  'dynamics-multiband': plate('Multiband dynamics','black'),
  'dynamics-vari-mu': plate('Variable-mu','warm'),
  'dynamics-optical': plate('Optical dynamics','nickel'),
  'dynamics-fet': plate('FET dynamics','black'),
  'enhance-spectrum': plate('Tone shaping','olive'),
  'enhance-harmonics': plate('Harmonic processing','steel'),
  'image-stereo': plate('Stereo matrix','plum'),
  'enhance-contour': plate('Contour','nickel'),
  'amp-direct': plate('Direct amp','enamel'),
  'amp-tube': plate('Tube saturation','enamel'),
  'pitch-harmonizer': plate('Pitch shift','slate')
}

type Archetype = keyof typeof plates
export type Section = { title:string, indices:number[], kind?:'tap'|'strip' }
type Bank = { title?:string, sections:Section[] }
export type PanelDesign = Plate & {
  archetype:Archetype
  mode:Mode
  banks:Bank[]
  featured:number[]
  readouts:number[]
}

const group = (title:string, ...indices:number[]):Section => ({title,indices})
const tap = (title:string, ...indices:number[]):Section => ({title,indices,kind:'tap'})
const span = (start:number, length:number) => Array.from({length},(_,i)=>start+i)

function panel(archetype:Archetype, mode:Mode, featured:number[], ...sections:Section[]):PanelDesign {
  return {...plates[archetype],archetype,mode,featured,readouts:featured.slice(0,2),banks:[{sections}]}
}

// Stereo and dual editions with identical controls per channel. Discontinuous
// layouts (De-Esser, Fair M/S, Pitch) are described separately below.
function dual(source:PanelDesign):PanelDesign {
  const {sections} = source.banks[0]
  const size = sections.reduce((n,s)=>n+s.indices.length,0)
  const offset = (index:number)=>index+size
  return {
    ...source, mode:'dual',
    banks:[
      {title:'Channel A',sections},
      {title:'Channel B',sections:sections.map(s=>({...s,indices:s.indices.map(offset)}))}
    ],
    featured:[...source.featured,...source.featured.map(offset)],
    readouts:source.readouts.length ? [source.readouts[0],offset(source.readouts[0])] : []
  }
}

const space = group('Space',0,1,2,4)
const tone = group('Tone',3,6,7,8)
const studio = (end:string) => panel('reverb-studio','single',[0,1],
  space,tone,group('Motion & level',9,10,11,5),group(end,12,13,14,15))
const routing = group('Routing',12,13,14)
const stereoMod = (tone:Section) => panel('modulation-chorus-flanger','stereo',[0,5],
  group('Left',1,3),group('Modulation',0,5,8),group('Right',2,4),tone)
const envelope = group('Envelope',6,7,8)
const combo = (first:string, second:string) => panel(
  second==='Reverb'?'reverb-compact':'delay-rhythm','single',[0,second==='Reverb'?7:6],
  group(first,0,1,2,3,4),group(second,6,7,8,9,10),group('Blend',5,11))

const graphic = panel('eq-graphic','stereo',[],group('Frequency · Hz',...span(0,32)))
const trueEq = {...graphic,material:'blue' as const,category:'True EQ'}
const program = panel('eq-program','stereo',[2,6],
  group('Low shelf',2,3,4),group('High boost',5,6,7),group('High cut',8,9),group('Output',1,10,0))
const midrange = panel('eq-midrange','stereo',[3,5,7],
  group('Low boost',2,3),group('Mid cut',4,5),group('High boost',6,7),group('Output',1,8,0))
const combinator = panel('dynamics-multiband','stereo',[11,12],
  group('Compression',11,10,3,4,5),group('Crossover',8,9,7,6),group('Output',12,2,1,28,0),
  ...['Low','Low mid','Mid','High mid','High'].map((title,i):Section=>({title,indices:span(13+i*3,3),kind:'strip'})))
const fair = panel('dynamics-vari-mu','stereo',[1,2],
  group('Compression',1,2,3),group('Trim',4,6,5,0))
const optical = panel('dynamics-optical','stereo',[1,2],
  group('Compression',1,2),group('Output',3,4,0))
const fet = panel('dynamics-fet','stereo',[1,2],
  group('Level',1,2),group('Timing',3,4),group('Compression',5,0))
const enhancer = (spread:boolean) => {
  const start = spread ? 2 : 1
  return panel('enhance-spectrum','stereo',[start,start+2,start+4],
    group('Bass',start,start+1),group('Mid',start+2,start+3),group('High',start+4,start+5),
    group('Output',0,...(spread?[1]:[]),start+6))
}
const exciter = panel('enhance-harmonics','stereo',[0,4],
  group('Tuning',0,1,2),group('Harmonics',3,4),group('Blend',5,6))
const amp = panel('amp-direct','stereo',[0,4],
  group('Drive',0,4),group('Character',1,2,3),group('Tone',6,7),group('Output',5,8))
const tube = panel('amp-tube','stereo',[0,3],
  group('Tube',0,1,2,3),group('Filters',4,5),group('Low shelf',6,7),group('High shelf',8,9))

// Indexed by /fx/N/type, like effects.ts. Explicit keys keep insertions from
// silently moving an existing design to a different algorithm.
export const designs:Readonly<Record<number,PanelDesign>> = {
  0: panel('reverb-studio','single',[0,1],space,tone,group('Motion & level',9,10,11,5)),
  1: panel('reverb-studio','single',[0,1],space,group('Tone',3,6,7),group('Tail',8,9,5)),
  2: studio('Stereo echo'),
  3: studio('Stereo echo'),
  4: studio('Reflections'),
  5: panel('reverb-compact','single',[0,1],
    group('Space',0,1,2,4,5),group('Tone & motion',3,6,7,8,9,10,11)),
  6: panel('reverb-vintage','single',[1,0,8,9],
    group('Space',0,1,2),group('Tone',6,7,8,9),group('Output',3,4,5)),
  7: panel('reverb-room','single',[0,1],
    group('Early reflections',10,11,4),group('Tail',0,1,2,3,12),group('Tone & level',6,7,8,9,5)),
  8: panel('reverb-studio','single',[0,1],
    group('Envelope',0,1,2),group('Space',3,4,9),group('Tone & level',6,7,8,5)),
  9: panel('reverb-studio','single',[0,1],
    group('Envelope',0,1,2),group('Space',3,4,5),group('Tone',6,7,8)),
  10: panel('delay-twin','stereo',[1,0],
    group('Timing',1,0,5,2),group('Left',3,9),group('Right',4,10),group('Filters',6,7,8,11)),
  11: panel('delay-multitap','single',[0,3],
    tap('Base',0,1,2),tap('Tap A',6,7,8),tap('Tap B',9,10,11),
    group('Feedback & filters',3,4,5),routing),
  12: panel('delay-rhythm','single',[0,2],
    tap('Base',0,1),tap('Tap A',6,7),tap('Tap B',8,9),tap('Tap C',10,11),
    group('Feedback & filters',2,3,4,5),routing),
  13: stereoMod(group('Tone & space',6,7,9,10)),
  14: stereoMod(group('Tone & feedback',6,7,9,10,11)),
  15: panel('modulation-phase-pan','single',[0,1],
    group('Oscillator',0,1,6,7),group('Phaser',2,3,4,5),group('Envelope',8,9,10,11)),
  16: panel('modulation-dimension','single',[],group('Modes',3,4,5,6),group('Signal',1,0,2)),
  17: panel('modulation-filter','single',[3,2,11],
    group('Filter',3,2,4,12),group('Modulation',0,1,6,7),group('Envelope',8,9,10),group('Input',11,13,5)),
  18: {...panel('modulation-rotary','single',[0,1],
    group('Motor',7,6),group('Rotor',0,1,2),group('Placement',3,4,5)),readouts:[7,6]},
  19: panel('modulation-phase-pan','stereo',[0,3],
    group('Oscillator',0,3,1,2),group('Envelope modulation',4,5),envelope),
  20: dual(panel('octave-sub','single',[3,4],group('Octaves',2,3,4),group('Signal',1,0))),
  21: combo('Delay','Reverb'),
  22: combo('Chorus','Reverb'),
  23: combo('Flanger','Reverb'),
  24: combo('Delay','Chorus'),
  25: combo('Delay','Flanger'),
  26: {...panel('delay-modulation','single',[0,5,9],
    group('Delay',0,1,2,3,4),group('Modulation',5,6),group('Reverb',8,9,10),group('Routing',7,11,12)),
    readouts:[0,7]},
  27: dual(graphic),
  28: graphic,
  29: dual(trueEq),
  30: trueEq,
  31: {...panel('dynamics-deesser','dual',[0,1,2,3]),banks:[
    {title:'Channel A',sections:[group('Reduction',0,1,4)]},
    {title:'Channel B',sections:[group('Reduction',2,3,5)]}
  ]},
  32: panel('dynamics-deesser','stereo',[0,1,2,3],
    group('Main',0,1),group('Side',2,3),group('Detection',4,5)),
  33: program,
  34: dual(program),
  35: midrange,
  36: dual(midrange),
  37: dual(panel('dynamics-transient','single',[0,1],group('Shape',0,1,2))),
  38: panel('dynamics-limiter','single',[0,2],
    group('Level',0,1),group('Limiting',2,3),group('Timing',4,5),group('Mode',6,7)),
  39: combinator,
  40: dual(combinator),
  41: fair,
  42: {...fair,mode:'mid-side',featured:[1,2,7,8],readouts:[1,7],banks:[
    {title:'Shared',sections:[group('Mode',0)]},
    {title:'Mid',sections:[group('Compression',1,2,3),group('Trim',4,6,5)]},
    {title:'Side',sections:[group('Compression',7,8,9),group('Trim',10,12,11)]}
  ]},
  43: dual(fair),
  44: optical,
  45: dual(optical),
  46: fet,
  47: dual(fet),
  48: dual(enhancer(false)),
  49: enhancer(true),
  50: dual(exciter),
  51: exciter,
  52: panel('image-stereo','stereo',[0,1,2],group('Stereo image',0,1,2),group('Shelf & level',3,4,5,6)),
  53: panel('image-stereo','stereo',[3,6],group('Matrix',1,2,0),group('Image',3,4,5,6,7)),
  54: dual(panel('enhance-contour','single',[1,2],group('Contour',1,2,3,0))),
  55: dual(amp),
  56: amp,
  57: dual(tube),
  58: tube,
  59: {...panel('pitch-harmonizer','dual',[0,1,6,7]),readouts:[0,6],banks:[
    {title:'Voice A',sections:[group('Pitch',0,1,2),group('Image',3,4)]},
    {title:'Shared',sections:[group('Blend',5)]},
    {title:'Voice B',sections:[group('Pitch',6,7,8),group('Image',9,10)]},
    {title:'Shared',sections:[group('Filter',11)]}
  ]},
  60: panel('pitch-harmonizer','stereo',[0,1],group('Pitch',0,1,2),group('Filters & mix',3,4,5))
}
