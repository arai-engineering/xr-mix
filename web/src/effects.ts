// /fx/N/type is the array index. /fx/N/par/01 is params[0].
// X AIR IDs and integer choices: https://github.com/pmaillot/X32-Behringer/blob/master/XAirSetScene.h#L1480-L1546
// Parameter order, scales and resolution: XR18/16/12 v1.14, "effect parameters"
// https://www.scribd.com/document/819735371/Parameters
// Also checked against https://github.com/pmaillot/X32-Behringer/blob/master/XAir_fxparse1.c
// and https://github.com/pmaillot/X32-Behringer/blob/master/XAir_fxparse.c
// Firmware may expose fewer controls. Only offer edits for reported parameters.
export type FxParam = {
  label: string
  group: string
  min?: number
  max?: number
  unit?: string
  log?: boolean
  steps?: number // Number of normalized float positions, including both endpoints
  options?: string[] // Only for OSC integers. The value is the zero-based index.
}
export type Effect = {
  name: string
  family: 'reverb'|'delay'|'modulation'|'eq'|'dynamics'|'vintage'|'utility'|'amp'|'pitch'
  params: FxParam[]
}

type Setting = Omit<FxParam, 'group'>
function range(label: string, min: number, max: number, steps: number, unit = ''): Setting {
  return {label, min, max, steps, unit}
}
function curve(label: string, min: number, max: number, steps: number, unit: string): Setting {
  return {...range(label, min, max, steps, unit), log: true}
}
const hz = (label: string, min: number, max: number, steps = 51) => curve(label,min,max,steps,'Hz')
const ms = (label: string, min: number, max: number, steps = 51) => curve(label,min,max,steps,'ms')
const db = (label: string, min = -12, max = 12) => range(label,min,max,1 + 2*(max-min),'dB')
const pct = (label: string, steps = 51) => range(label,0,100,steps,'%')
const bipolar = (label: string, steps = 41) => range(label,-100,100,steps,'%')
const choice = (label: string, ...options: string[]): Setting => ({label,options})
const toggle = (label: string) => choice(label,'Off','On')
const group = (group: string, ...params: Setting[]): FxParam[] => params.map(p=>({...p,group}))
const effect = (name: string, family: Effect['family'], ...groups: FxParam[][]): Effect =>
  ({name, family, params: groups.flat()})

// Dual processors usually have two consecutive banks. Keep names distinct even
// outside the faceplate, e.g. for an accessibility label or numeric editor.
function dual(params: FxParam[]): FxParam[] {
  const singleGroup = params.every(p=>p.group === params[0].group)
  return ['A','B'].flatMap(side=>params.map(p=>({
    ...p, label:p.label+' '+side, group:singleGroup ? 'Channel '+side : side+' · '+p.group
  })))
}

const preDelay = range('Pre-delay',0,200,101,'ms')
const damping = hz('Damping',1000,20000,25)
const size = range('Size',2,100,50)
const diffusion = range('Diffusion',1,30,30)
const level = db('Level')
const lowCut = hz('Low cut',10,500)
const highCut = hz('High cut',200,20000)
const bass = curve('Bass mult.',0.5,2,51,'×')
const spread = range('Spread',0,50,51)
const shape = range('Shape',0,250,51)
const modSpeed = range('Mod speed',0,100,21)
const space = (min: number,max: number) => group('Space',preDelay,curve('Decay',min,max,51,'s'),
  size,damping,diffusion,level)
function reflections(kind: 'plate'|'room'|'chamber') {
  const plate = kind==='plate'
  return [
    ...group('Space',preDelay,curve('Decay',0.3,29,51,'s'),
      plate ? range('Size',4,39,36,'m') : range('Size',4,76,37,'m'),damping,pct('Diffusion',26),level),
    ...group('Tone & motion',lowCut,highCut,curve('Bass mult.',0.25,4,53,'×'),spread,
      plate ? range('Attack',0,100,51) : shape,pct('Spin',21)),
    ...(kind==='chamber'
      ? group('Reflections',range('Delay L',0,500,101,'ms'),range('Delay R',0,500,101,'ms'),
        pct('Level L'),pct('Level R'))
      : group('Stereo echo',range('Echo L',0,1200,241,'ms'),range('Echo R',0,1200,241,'ms'),
        bipolar('Feedback L',101),bipolar('Feedback R',101)))
  ]
}
const shelf = [lowCut,hz('Shelf freq.',200,20000),db('Shelf gain',-30,0)]

const mix = pct('Mix')
const time = range('Time',1,3000,3000,'ms')
const factor = (side: string) => choice('Factor '+side,'1/4','3/8','1/2','2/3','1','4/3','3/2','2','3')
const feedLow = hz('FB low cut',10,500)
const feedHigh = hz('FB high cut',200,20000)
const tapMode = group('Routing',toggle('Cross-feed'),toggle('Mono'),toggle('Dry'))
const phase = range('Phase',0,180,37,'°')
const speed = hz('Speed',0.05,5,101)
const wave = range('Wave',-50,50,21)
const feedback = range('Flanger FB',-90,90,37,'%')
const envelope = group('Envelope',ms('Attack',10,1000),ms('Hold',1,2000),ms('Release',10,1000))
function modulation(max: number) {
  return group('Modulation',speed,pct('Depth L',21),pct('Depth R',21),
    ms('Delay L',0.5,max),ms('Delay R',0.5,max),mix)
}
const octaves = group('Octaves',toggle('Active'),choice('Range','Low','Mid','High'),
  pct('Dry'),pct('Octave −1'),pct('Octave −2'))

const patterns = ['1/4','1/3','3/8','1/2','2/3','3/4','1']
const blend = range('Balance',-100,100,41)
const comboDelay = group('Delay',time,choice('Pattern',...patterns,...patterns.map(p=>p+'X')),
  hz('FB high cut',1000,20000),pct('Feedback'),pct('Cross-feed'),blend)
const comboReverb = group('Reverb',preDelay,curve('Decay',0.1,5,51,'s'),size,
  hz('Damping',1000,20000),lowCut,mix)
function comboMod(kind: 'Chorus'|'Flanger', last: Setting) {
  const chorus = kind==='Chorus'
  return group(kind,hz('Speed',0.05,4,101),pct('Depth',21),ms('Delay',0.5,chorus?50:20),
    phase,chorus ? pct('Wave',21) : feedback,last)
}

const bands = ['20','25','31.5','40','50','63','80','100','125','160','200','250','315',
  '400','500','630','800','1k','1.25k','1.6k','2k','2.5k','3.15k','4k','5k','6.3k','8k',
  '10k','12.5k','16k','20k','Master']
const graphic = group('Stereo',...bands.map(b=>db(b,-15,15)))
const voice = (label: string) => choice(label,'Female','Male')
const reduction = (side: string) => group('Reduction '+side,
  range('Low '+side,0,50,51),range('High '+side,0,50,51))
const active = toggle('Active')
const transformer = toggle('Transformer')
const eqDial = (label: string) => range(label,0,10,101)
const eqp = group('Program EQ',active,db('Gain'),eqDial('Low boost'),
  choice('Low freq.','20 Hz','30 Hz','60 Hz','100 Hz'),eqDial('Low atten.'),eqDial('High width'),
  eqDial('High boost'),choice('High freq.','3 kHz','4 kHz','5 kHz','8 kHz','10 kHz','12 kHz','16 kHz'),
  eqDial('High atten.'),choice('Atten freq.','5 kHz','10 kHz','20 kHz'),transformer)
const pq5 = group('Midrange EQ',active,db('Gain'),
  choice('Low freq.','200 Hz','300 Hz','500 Hz','700 Hz','1 kHz'),eqDial('Low boost'),
  choice('Mid freq.','200 Hz','300 Hz','500 Hz','700 Hz','1 kHz','1.5 kHz','2 kHz','3 kHz','4 kHz','5 kHz','7 kHz'),
  eqDial('Mid cut'),choice('High freq.','1.5 kHz','2 kHz','3 kHz','4 kHz','5 kHz'),eqDial('High boost'),transformer)

const combinator = [
  ...group('Compression',active,choice('Solo band','Off','1','2','3','4','5'),mix,
    range('Attack',0,19,20),ms('Release',20,3000),toggle('Auto release')),
  ...group('Crossover',range('SBC speed',1,10,10),toggle('SBC'),range('Spacing',-50,50,51),
    choice('Slope','12 dB/oct','48 dB/oct'),
    choice('Ratio','1.1','1.2','1.3','1.5','1.7','2','2.5','3','3.5','4','5','7','10','Limit'),
    db('Threshold',-40,0),db('Gain',-10,10)),
  ...['Low','Low mid','Mid','High mid','High'].flatMap((name,i)=>group('Band '+(i+1)+' · '+name,
    db('Threshold '+(i+1),-10,10),db('Gain '+(i+1),-10,10),toggle('Lock '+(i+1)))),
  ...group('Display',choice('Meter','Gain reduction','SBC','Peak'))
]
const fairControls = [range('Input',-20,0,41,'dB'),range('Threshold',0,10,101),range('Time',1,6,6),
  pct('Bias'),db('Gain',-18,6),bipolar('Balance')]
const fair = group('Stereo',active,...fairControls)
const leisure = group('Stereo',active,range('Gain',0,100,51),range('Reduction',0,100,51),
  choice('Mode','Compress','Limit'),db('Output',-18,6))
const ultimo = group('Stereo',active,range('Input',-48,0,49,'dB'),range('Output',-48,0,49,'dB'),
  range('Attack',1,7,61),range('Release',1,7,61),choice('Ratio','4:1','8:1','12:1','20:1','All'))

const enhancer = [pct('Bass gain'),range('Bass freq.',1,50,50),pct('Mid gain'),range('Mid Q',1,50,50),
  pct('High gain'),range('High freq.',1,50,50),toggle('Solo')]
const exciter = group('Stereo',hz('Tune',1000,10000),pct('Peak'),pct('Zero fill'),
  range('Timbre',-50,50,51),pct('Harmonics'),mix,toggle('Solo'))
const amp = group('Amplifier',...['Preamp','Buzz','Punch','Crunch','Drive','Level','Low','High']
  .map(label=>range(label,0,10,41)),toggle('Cabinet'))
const tube = [
  ...group('Tube',pct('Drive',21),range('Even',0,50,26,'%'),range('Odd',0,50,26,'%'),db('Gain')),
  ...group('Tone',hz('Low cut',20,200),hz('High cut',4000,20000),db('Low gain'),hz('Low freq.',50,400),
    db('High gain'),hz('High freq.',1000,10000))
]
const pitch = [range('Semitones',-12,12,25),range('Cents',-50,50,101),ms('Delay',1,500,101)]
const pitchHigh = hz('High cut',2000,20000)

export const effects: Effect[] = [
  // 0–9
  effect('Hall','reverb',space(0.2,5),
    group('Tone & motion',lowCut,highCut,bass,spread,shape,modSpeed)),
  effect('Ambience','reverb',space(0.2,7.3),
    group('Tail',lowCut,highCut,pct('Modulation'),pct('Tail gain'))),
  effect('Rich Plate','reverb',reflections('plate')),
  effect('Room','reverb',reflections('room')),
  effect('Chamber','reverb',reflections('chamber')),
  effect('Plate','reverb',space(0.5,10),
    group('Tone & motion',lowCut,highCut,bass,hz('Crossover',10,500),range('Mod depth',1,50,50),modSpeed)),
  effect('Vintage Reverb','reverb',
    group('Space',range('Pre-delay',0,120,61,'ms'),range('Decay',0.4,4.5,42,'s'),pct('Modulation'),
      toggle('Vintage'),choice('Output','Front','Rear'),level),
    group('Tone',lowCut,hz('High cut',10000,20000),curve('Low mult.',0.5,2,51,'×'),curve('High mult.',0.25,1,51,'×'))),
  effect('Vintage Room','reverb',
    group('Space',range('Rev delay',0,200,101,'ms'),curve('Decay',0.1,20,51,'s'),
      size,range('Density',1,30,30),pct('ER level'),level),
    group('Tone',curve('Low mult.',0.1,10,51,'×'),curve('High mult.',0.1,10,51,'×'),lowCut,highCut),
    group('Reflections',range('ER left',0,200,101,'ms'),range('ER right',0,200,101,'ms'),toggle('Freeze'))),
  effect('Gated Reverb','reverb',
    group('Envelope',preDelay,range('Decay',140,1000,51,'ms'),range('Attack',0,30,31),
      range('Density',1,50,50),range('Spread',0,100,51),level),group('Tone',...shelf,diffusion)),
  effect('Reverse Reverb','reverb',
    group('Envelope',preDelay,ms('Decay',140,1000),range('Rise',0,50,51),diffusion,
      range('Spread',0,100,51),level),group('Tone',...shelf)),

  // 10–20
  effect('Stereo Delay','delay',
    group('Timing',mix,time,choice('Mode','Stereo','Cross-feed','Mono'),factor('L'),factor('R'),
      range('Offset',-100,100,201,'ms')),
    group('Tone & feedback',lowCut,highCut,feedLow,pct('Feedback L'),pct('Feedback R'),feedHigh)),
  effect('3-Tap Delay','delay',
    group('Master',time,pct('Gain'),bipolar('Pan'),pct('Feedback'),lowCut,highCut),
    group('Taps',...['A','B'].flatMap(s=>[factor(s),pct('Gain '+s),bipolar('Pan '+s)])),tapMode),
  effect('4-Tap Delay','delay',
    group('Master',time,pct('Gain'),pct('Feedback'),lowCut,highCut,range('Spread',0,6,7)),
    group('Taps',...['A','B','C'].flatMap(s=>[factor(s),pct('Gain '+s)])),tapMode),
  effect('Chorus','modulation',modulation(50),
    group('Tone',lowCut,highCut,phase,pct('Wave',21),pct('Spread',21))),
  effect('Flanger','modulation',modulation(20),
    group('Tone & feedback',lowCut,highCut,phase,feedLow,feedHigh,feedback)),
  effect('Phaser','modulation',
    group('Phaser',speed,pct('Depth'),range('Resonance',0,80,41,'%'),range('Base',0,50,26),
      range('Stages',2,12,11),mix),
    group('Modulation',wave,phase,bipolar('Env mod')),envelope),
  effect('Dimensional Chorus','modulation',
    group('Signal',active,choice('Mode','Mono','Stereo'),toggle('Dry')),
    group('Modes',...[1,2,3,4].map(n=>toggle('Mode '+n)))),
  effect('Mood Filter','modulation',
    group('Filter',hz('Speed',0.05,20,151),pct('Depth'),pct('Resonance',21),hz('Base',20,15000,101),
      choice('Mode','Low pass','High pass','Band pass','Notch'),mix),
    group('Modulation',choice('Wave','Triangle','Sine','Saw','Reverse saw','Ramp','Square','Random'),
      phase,bipolar('Env mod',101),ms('Attack',10,250),ms('Release',10,500)),
    group('Input',pct('Drive'),choice('Slope','2 pole','4 pole'),toggle('Sidechain'))),
  effect('Rotary','modulation',
    group('Rotor',hz('Low speed',0.1,4,101),hz('High speed',2,10,101),pct('Accel.'),pct('Distance'),bipolar('Balance'),mix),
    group('Motor',choice('Motor','Run','Stop'),choice('Speed','Slow','Fast'))),
  effect('Panner','modulation',
    group('Modulation',speed,phase,wave,pct('Depth',21),pct('Env speed',21),pct('Env depth',21)),envelope),
  effect('Sub Octaver','pitch',dual(octaves)),

  // 21–26
  effect('Delay + Reverb','delay',comboDelay,comboReverb),
  effect('Chorus + Reverb','modulation',comboMod('Chorus',blend),comboReverb),
  effect('Flanger + Reverb','modulation',comboMod('Flanger',blend),comboReverb),
  effect('Delay + Chorus','delay',comboDelay,comboMod('Chorus',mix)),
  effect('Delay + Flanger','delay',comboDelay,comboMod('Flanger',mix)),
  effect('Modulation Delay','delay',
    group('Delay',time,choice('Factor','1','1/2','2/3','3/2'),pct('Feedback'),feedLow,feedHigh),
    group('Modulation',pct('Depth',21),hz('Speed',0.05,10,101),choice('Routing','Parallel','Serial')),
    group('Reverb',choice('Type','Ambience','Small','Large'),range('Decay',1,10,19),
      hz('Damping',1000,20000),blend,mix)),

  // 27–36
  effect('Dual GEQ','eq',dual(graphic)),
  effect('Stereo GEQ','eq',graphic),
  effect('Dual True EQ','eq',dual(graphic)),
  effect('Stereo True EQ','eq',graphic),
  effect('Dual De-Esser','dynamics',reduction('A'),reduction('B'),group('Voice',voice('Voice A'),voice('Voice B'))),
  effect('Stereo De-Esser','dynamics',reduction('Main'),reduction('Side'),
    group('Detection',voice('Voice'),choice('Mode','Stereo','Mid/side'))),
  effect('Stereo EQP','vintage',eqp),
  effect('Dual EQP','vintage',dual(eqp)),
  effect('Stereo PQ5','vintage',pq5),
  effect('Dual PQ5','vintage',dual(pq5)),

  // 37–47
  effect('Wave Designer','dynamics',dual(group('Shape',bipolar('Attack',101),bipolar('Sustain',101),db('Gain',-24,24)))),
  effect('Precision Limiter','dynamics',
    group('Gain',db('Input',0,18),db('Output',-18,0)),
    group('Limiter',pct('Squeeze'),range('Knee',0,10,11,'dB'),ms('Attack',0.05,1),ms('Release',20,2000)),
    group('Mode',toggle('Stereo link'),toggle('Auto gain'))),
  effect('Stereo Combinator','dynamics',combinator),
  effect('Dual Combinator','dynamics',dual(combinator)),
  effect('Stereo Fair Compressor','vintage',fair),
  // The M/S processor shares one activation switch. Dual has one per side.
  effect('Fair Compressor M/S','vintage',group('Mode',active),
    ...['Mid','Side'].map(side=>group(side,...fairControls.map(p=>({...p,label:p.label+' '+side}))))),
  effect('Dual Fair Compressor','vintage',dual(fair)),
  effect('Stereo Leisure Compressor','vintage',leisure),
  effect('Dual Leisure Compressor','vintage',dual(leisure)),
  effect('Stereo Ultimo Compressor','vintage',ultimo),
  effect('Dual Ultimo Compressor','vintage',dual(ultimo)),

  // 48–60
  effect('Dual Enhancer','utility',dual(group('Tone',db('Output'),...enhancer))),
  effect('Stereo Enhancer','utility',group('Tone',db('Output'),pct('Spread'),...enhancer)),
  effect('Dual Exciter','utility',dual(exciter)),
  effect('Stereo Exciter','utility',exciter),
  effect('Stereo Imager','utility',group('Image',bipolar('Balance',101),bipolar('Mono pan',101),bipolar('Stereo pan',101)),
    group('Shelf',db('Shelf gain',0,12),hz('Shelf freq.',100,1000,25),curve('Shelf Q',1,10,25,''),db('Output'))),
  effect('Edison','utility',group('Matrix',active,choice('Input','Stereo','Mid/side'),choice('Output','Stereo','Mid/side')),
    group('Image',...['Spread','LMF spread','Balance','Center dist.'].map(s=>range(s,-50,50,51)),db('Gain'))),
  effect('Sound Maxer','utility',dual(group('Tone',active,range('Low contour',0,10,51),range('Process',0,10,51),db('Gain')))),
  effect('Dual Guitar Amp','amp',dual(amp)),
  effect('Stereo Guitar Amp','amp',amp),
  effect('Dual Tube Stage','amp',dual(tube)),
  effect('Stereo Tube Stage','amp',tube),
  // Dual Pitch puts the shared mix and high cut at the ends of the two voice banks.
  effect('Dual Pitch','pitch',...['A','B'].map((side,i)=>group('Voice '+side,
    ...[...pitch,pct('Gain'),bipolar('Pan')].map(p=>({...p,label:p.label+' '+side})),i===0?mix:pitchHigh))),
  effect('Stereo Pitch','pitch',group('Stereo',...pitch,lowCut,pitchHigh,mix))
]
