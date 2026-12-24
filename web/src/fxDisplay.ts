import type { Effect, FxParam } from './effects'

export const finishes:Record<Effect['family'],{label:string,color:string}> = {
  reverb:{label:'Digital reverb',color:'#87edcd'},
  delay:{label:'Digital delay',color:'#ffad68'},
  modulation:{label:'Modulation',color:'#cfafff'},
  eq:{label:'Equalizer',color:'#84cfff'},
  dynamics:{label:'Dynamics',color:'#a5d6ff'},
  vintage:{label:'Vintage',color:'#ffda96'},
  utility:{label:'Stereo processing',color:'#dbdf94'},
  amp:{label:'Amplification',color:'#ffac88'},
  pitch:{label:'Pitch shift',color:'#f9a7cf'}
}

// Physical scales are for the panel only. Float controls use 0…1 on the wire.
export function physical({min=0,max=100,log,steps}:FxParam, raw:number) {
  const n = steps ? Math.round(raw*(steps-1))/(steps-1) : raw
  if (n===0 || n===1) return n===0 ? min : max
  return log ? min*(max/min)**n : min+(max-min)*n
}

export function normalized({min=0,max=100,log,steps}:FxParam, v:number) {
  const n = log ? Math.log(v/min)/Math.log(max/min) : (v-min)/(max-min)
  return Math.min(1,Math.max(0,steps?Math.round(n*(steps-1))/(steps-1):n))
}

export function display(p:FxParam, n:number) {
  if (p.options) return p.options[n] ?? '—'
  const unit = p.unit ?? '%'
  const value = physical(p,n)
  const digits = unit==='Hz' && value>=100 || unit==='ms' && value>=100 ? 0
    : Math.abs(value)<1 ? 3 : unit==='s' || Math.abs(value)<10 ? 2 : 1
  return Number(value.toFixed(digits)) + (unit && unit!=='%' && unit!=='×' && unit!=='°'?' ':'') + unit
}
