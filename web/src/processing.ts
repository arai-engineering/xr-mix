import type { Change, Values } from './mixer.svelte'

// Preset files never supply OSC paths. Only these relative controls can move
// between inputs. Keep physical inputs, levels, sends and sidechain keys local.
const timing=['mode','thr','attack','hold','release','filter/on','filter/type','filter/f']
const processor=(id:string,fields:string[])=>[...fields,'on'].map(f=>id+'/'+f)
const eq=processor('eq',[1,2,3,4].flatMap(b=>['type','f','q','g'].map(key=>b+'/'+key)))
const gate=processor('gate',[...timing,'range'])
const dyn=processor('dyn',[...timing,'det','env','auto','ratio','knee','mix','mgain'])
export const scopes={
  EQ:eq, Gate:gate, Compressor:dyn, 'All processing':[...eq,...gate,...dyn]
}
export type Scope=keyof typeof scopes
const supported=new Set([...scopes['All processing'],'mix/fader','mix/pan','mix/on'])

export interface Edit {
  paths:string[]
  before:Values
  after:Values
  at:number
  continuous:boolean
}

export const equal=(a:Values,b:Values)=>Object.keys(a).every(k=>
  typeof a[k]==='number' && typeof b[k]==='number' ? Math.fround(a[k])===Math.fround(b[k]) : a[k]===b[k])

// Include stereo topology and signal identity in optimistic concurrency checks.
// Only one strip is written. Asymmetric linked values cannot safely be restored.
export function snapshot(values:Values, paths:string[]) {
  if(!paths.length) return
  const id=paths[0].slice(0,6)
  if(!/^\/ch\/(0[1-9]|1[0-6])$/.test(id)) return
  const ch=Number(id.slice(-2))
  const odd=ch%2?ch:ch-1
  const pair='/config/chlink/'+odd+'-'+(odd+1)
  const sibling='/ch/'+String(ch===odd?ch+1:odd).padStart(2,'0')
  const expected:Values={}
  const targets=new Set<string>()
  const take=(key:string)=>expected[key]=values[key]
  const linked=take(pair)
  if(linked!==0 && linked!==1) return
  for(const path of paths){
    const field=path.slice(7)
    if(!path.startsWith(id+'/') || !supported.has(field)) return
    const section=field.split('/')[0]
    const group=section==='mix'?'fdrmute':section==='eq'?'eq':'dyn'
    const paired=linked && field!=='mix/pan' && take('/config/linkcfg/'+group)
    for(const strip of paired?[id,sibling]:[id]){
      take(strip+'/config/insrc')
      if(section==='dyn'||section==='gate')take(strip+'/'+section+'/keysrc')
      const target=strip+'/'+field
      if(take(target)!==values[path]) return
      targets.add(target)
    }
  }
  if(!Object.values(expected).every(Number.isFinite)) return
  return {expected,targets:[...targets]}
}

// Only store server-confirmed values, including quantization and linked peers.
// No speculative rollback is possible after a failed or incomplete readback.
export function receipt(context:ReturnType<typeof snapshot>, paths:string[], result:{before_values?:Values,applied_values?:Values}, direct:boolean):Edit|undefined {
  const {before_values:before,applied_values:after}=result
  if(!context||!before||!after) return
  const keys=context.targets
  if(keys.length!==Object.keys(before).length || keys.length!==Object.keys(after).length ||
     keys.some(k=>!Number.isFinite(before[k])||!Number.isFinite(after[k]))) return
  const previous={...context.expected,...before}
  const next={...context.expected,...after}
  if(!snapshot(previous,paths)||!snapshot(next,paths)) return
  const continuous=direct && paths.length===1 && /\/(fader|pan|g|q|f|thr|attack|hold|release|knee|mgain|mix|range)$/.test(paths[0])
  return {paths,before:previous,after:next,at:performance.now(),continuous}
}

export function record(history:Edit[], edit:Edit) {
  const last=history.at(-1)
  // Group a burst of slider events only when their readbacks are contiguous.
  if(last?.continuous && edit.continuous && edit.at-last.at<550 && last.paths[0]===edit.paths[0] && equal(last.after,edit.before)){
    history.pop()
    edit.before=last.before
  }
  if(!equal(edit.before,edit.after)) history.push(edit)
  if(history.length>50) history.shift()
}

export const changesTo=(paths:string[], before:Values, after:Values):Change[]=>paths
  .filter(path=>before[path]!==after[path])
  .map(path=>({path,value:after[path]}))
