<script lang="ts">
  import { ArrowRight, ShieldCheck, Link2 } from '@lucide/svelte'
  import Soundcheck from './Soundcheck.svelte'
  import { mixer, name, channels, returns, command, number, writable, color,
    position, signed, db, pad, notify, defined, type Change, type Values } from './mixer.svelte'

  let pair = $state(1)
  let tap = $state(1)
  type Setting = {level?:number,tap?:number,pan?:number}
  let selection = $state<Record<string,Setting>>({})
  let level = $state(-24)
  let busy = $state(false)

  const pairs=[1,3]
  const taps=['Input','Pre EQ','Post EQ','Pre fader','Post fader']
  const bus = (n:number) => '/bus/'+n
  const send = (id:string,n:number) => id+'/mix/'+pad(n)
  const linked = (i:number) => number('/config/chlink/'+i+'-'+(i+1))===1
  const blocked = (id:string) => channels.includes(id) && mixer.profile?.loops?.some(([source,dest])=>
    (!defined(id+'/config/insrc') || channels[number(id+'/config/insrc')]===source) &&
    [bus(pair),bus(pair+1)].includes(dest))
  const groups = $derived.by(()=>{
    const list:string[][]=[]
    for(let i=0;i<16;i++){
      if (i%2===0 && linked(i+1)){list.push([channels[i],channels[i+1]]);i++}
      else list.push([channels[i]])
    }
    return [...list,...returns.map(id=>[id])]
  })
  let ready = $derived(writable() && !busy)
  let grouped = $derived(number('/config/buslink/'+pair+'-'+(pair+1))===1)
  let chosen = $derived(groups.filter(g=>selection[g[0]] && !g.some(blocked)))
  const settings=(id:string)=>({
    tap:selection[id]?.tap??tap,level:selection[id]?.level??level,pan:selection[id]?.pan
  })
  let busOn = $derived([pair,pair+1].some(n=>number(bus(n)+'/mix/on')===1))
  const protectedAux = $derived([...new Set(mixer.profile?.loops?.map(([,dest])=>dest.split('/').pop()))].sort())

  async function apply(mode:'update'|'replace'|'clear') {
    const clear=mode==='clear'
    if (!ready || !grouped || (!clear && !chosen.length)) return
    const cuts:Change[]=[]
    const patch:Change[]=[]
    const up:Change[]=[]
    const expected:Values={}
    const watch=(path:string)=>expected[path]=mixer.values[path]
    watch('/config/buslink/'+pair+'-'+(pair+1))
    watch('/config/linkcfg/fdrmute')
    for (const n of [pair,pair+1]){
      watch(bus(n)+'/mix/on')
      watch(bus(n)+'/mix/fader')
      watch('/routing/aux/'+pad(n)+'/src')
      watch('/routing/aux/'+pad(n)+'/pos')
    }
    const removed:string[]=[]
    for(const group of groups){
      const source=group[0]
      const include=!clear && chosen.includes(group)
      if(!include && mode==='update')continue
      const setting=settings(source)
      if(include && (setting.level< -60 || setting.level>0 || !Number.isFinite(setting.level) ||
        (setting.pan!=null && (!Number.isFinite(setting.pan)||Math.abs(setting.pan)>100)))) {
        return notify('Use −60 to 0 dB and a pan from −100 to +100.',true)
      }
      const prefixes=group.flatMap(id=>[send(id,pair),send(id,pair+1)])
      const repatch=include && prefixes.some(path=>number(path+'/tap',-1)!==setting.tap)
      let cut=false
      for(const id of group){
        if(channels.includes(id)){
          watch(id+'/config/insrc')
          const first=Math.floor(channels.indexOf(id)/2)*2+1
          watch('/config/chlink/'+first+'-'+(first+1))
        }
        for(const n of [pair,pair+1]){
          const prefix=send(id,n)
          const key=prefix+'/level'
          const current=watch(key)
          const oldTap=watch(prefix+'/tap')
          const groupKey=prefix+'/grpon'
          if(!include || repatch){
            if(current!==0) {cuts.push({path:key,value:0});cut=true}
            if((defined(groupKey)||oldTap===5) && watch(groupKey)===1){
              cuts.push({path:groupKey,value:0})
              cut=true
            }
          }
          if(!include)continue
          if(oldTap!==setting.tap)patch.push({path:prefix+'/tap',value:setting.tap})
          if(n===pair && group.length===1 && setting.pan!=null){
            const value=setting.pan/200+.5
            if(watch(prefix+'/pan')!==value)patch.push({path:prefix+'/pan',value})
          }
          const value=position(setting.level)
          if(repatch || current!==value)up.push({path:key,value})
        }
      }
      if(cut && !include)removed.push(name(source))
    }
    if(!Object.values(expected).every(Number.isFinite))return notify('Waiting for complete send and link settings.',true)
    const changes=[...cuts,...patch,...up]
    if(!changes.length)return notify('These sends already match.')
    const summary=clear?'Clear sends':(mode==='replace'?'Replace all sends':'Update selected sends')
    const rows=clear?[]:chosen.map(group=>{
      const {tap,level,pan}=settings(group[0])
      return group.map(name).join(' / ')+' · '+taps[tap]+' · '+level+' dB'+(pan==null||group.length>1?'':' · Pan '+pan)
    })
    if(removed.length)rows.push('Clear '+removed.join(', '))
    if(!confirm([summary+' on AUX '+pair+'–'+(pair+1)+'?', ...rows,
      'Bus mutes and master levels stay unchanged.'].join('\n')))return
    busy=true
    try {
      const result=await command({action:'set',changes,expected,epoch:mixer.epoch,confirm:true},clear?'Sends cleared':'Send mix applied')
      if(result && clear) selection={}
    } finally {busy=false}
  }
</script>

<section class="card">
  <div class="row">
    <h2>Stereo send builder</h2>
    <div class="line">
      {#each pairs as n}
        <button class={{enabled: pair===n}} disabled={busy} onclick={()=>{pair=n;selection={};tap=n===1?1:4}}>
          AUX {n}–{n+1}
        </button>
      {/each}
    </div>
  </div>
  <div class="route">
    <strong>{chosen.length?chosen.map(g=>name(g[0])).join(' + '):'Select sources'}</strong>
    <ArrowRight size={16}/><strong>{name(bus(pair))} / {name(bus(pair+1))}</strong>
    <code class={{hot: busOn}}>{busOn?'Output enabled':'Muted'}</code>
  </div>
  <div class="tiles">
    {#each groups as group}
      {const id = $derived(group[0])}
      {const locked = $derived(group.some(blocked))}
      {const active = $derived(!!selection[id])}
      {const current = $derived(Math.max(...group.flatMap(s=>[number(send(s,pair)+'/level'),number(send(s,pair+1)+'/level')])))}
      <button style:--tint={color(id)} class={{active}} aria-pressed={active} disabled={locked||busy}
        onclick={()=>{if(active)delete selection[id];else selection[id]={}}}>
        <b>{name(id)} {#if group.length===2}<Link2 size={13}/>{/if}</b>
        {#if locked}<span><ShieldCheck size={12}/> Return locked</span>
        {:else}<span>Live &nbsp; {signed(db(current))} dB</span>{/if}
      </button>
    {/each}
  </div>
  <div class="line">
      <h3>Defaults</h3>
      <select aria-label="Source tap" bind:value={tap}>
        {#each taps as label,n}<option value={n}>{label}</option>{/each}
      </select>
      <input type="range" min="-60" max="0" step="1" bind:value={level} aria-label="Send level"/>
      <code>{level} dB</code>
  </div>
  {#each chosen as group (group[0])}
    {const id=$derived(group[0])}
    {const options=$derived(settings(id))}
    <div class="line individual">
      <strong>{group.map(name).join(' / ')}</strong>
      <select aria-label={name(id)+' send tap'} value={options.tap} onchange={e=>selection[id].tap=Number(e.currentTarget.value)}>
        {#each taps as label,n}<option value={n}>{label}</option>{/each}
      </select>
      <label>Level <input type="number" step="0.5" min="-60" max="0" aria-label={name(id)+' send dB'}
        value={options.level} onchange={e=>selection[id].level=e.currentTarget.valueAsNumber}/> dB</label>
      {#if group.length===1 && defined(send(id,pair)+'/pan')}
        <label>Pan <input type="number" min="-100" max="100" step="1" aria-label={name(id)+' send pan'}
          value={options.pan??Math.round(number(send(id,pair)+'/pan')*200-100)} onchange={e=>selection[id].pan=e.currentTarget.valueAsNumber}/></label>
      {:else}
        <small>Keep pan</small>
      {/if}
      <button onclick={()=>selection[id]={}}>Use defaults</button>
    </div>
  {/each}
  <div class="line">
    <button disabled={!ready||!grouped} onclick={()=>apply('clear')}>Clear sends</button>
    <button disabled={!ready||!grouped||!chosen.length} onclick={()=>apply('replace')}>Replace sends</button>
    <button class="primary" disabled={!ready||!grouped||!chosen.length} onclick={()=>apply('update')}>Update selected</button>
  </div>
  <p>
    {#if protectedAux.length}
      <strong>Profile loaded · Return guard configured for AUX {protectedAux.join(', ')}.</strong>
      Verify the physical cables match the profile.
    {:else}
      <strong class="hot">{mixer.profile?'Profile loaded without external returns.':'No studio profile loaded.'}</strong>
      Check external returns before raising sends. External feedback paths are unguarded.
    {/if}
    {#if !grouped}Link buses {pair} and {pair+1} to use the stereo builder.
    {:else}Update selected keeps other sends. Replace sends clears unselected sources. Changing a tap briefly cuts that send. Linked inputs keep their pan settings.{/if}
  </p>
</section>
<Soundcheck/>
<style>
  .route{display:flex;align-items:center;gap:12px;flex-wrap:wrap;background:#12181e;border:1px solid #303944;padding:12px;border-radius:6px;color:#a6b0bd}
  .individual{border-top:1px solid var(--line);padding-top:12px}
  .individual strong{flex:1 1 124px;font-size:13px;color:var(--cyan)}
  .individual label{font-size:12px;color:var(--subtle)}
  .individual input{width:82px;color:#e4e9ef}
  .route strong{color:var(--cyan);font-size:13px}
  .route code{margin-left:auto}
  .tiles{display:grid;grid-template-columns:repeat(auto-fit,minmax(125px,1fr));gap:7px}
  .tiles button{display:grid;text-align:left;justify-content:stretch;gap:6px;padding:12px;border-left:3px solid var(--tint)}
  .tiles b,.tiles span{display:flex;align-items:center;gap:6px}
  .tiles span{font:500 10px var(--mono);color:#afb6c4}
  .tiles .active{background:color-mix(in srgb,var(--tint) 17%,#15191c);border-color:var(--tint)}
  input{accent-color:var(--cyan);padding:0}
  code{text-align:right;font-size:11px}
  .hot{color:#ff8868}
</style>
