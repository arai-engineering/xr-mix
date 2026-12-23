<script lang="ts">
  import { onMount } from 'svelte'
  import { ArrowRight, ShieldCheck, RotateCcw, Activity, Link2 } from '@lucide/svelte'
  import { mixer, name, ui, channels, returns, command, number, select, writable, color,
    clamp, position, signed, db, pad, levels, type Change } from './mixer.svelte'

  let pair = $state(1)
  let tap = $state(1)
  let selection = $state<string[]>([])
  let level = $state(-24)
  let peaks = $state(channels.map(()=>-128))
  let clips = $state(channels.map(()=>0))
  let busy = $state(false)

  const pairs=[1,3]
  const taps=['Input','Pre EQ','Post EQ','Pre fader','Post fader']
  const bus = (n:number) => '/bus/'+n
  const send = (id:string,n:number) => id+'/mix/'+pad(n)
  const linked = (i:number) => number('/config/chlink/'+i+'-'+(i+1))===1
  const blocked = (id:string) => mixer.profile?.loops?.some(([source,dest])=>
    id===source && [bus(pair),bus(pair+1)].includes(dest))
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
  let chosen = $derived(groups.filter(g=>selection.includes(g[0]) && !g.some(blocked)).flat())
  let busOn = $derived([pair,pair+1].some(n=>number(bus(n)+'/mix/on')===1))
  let max = $derived(Math.max(...peaks))

  onMount(()=>{
    const timer=setInterval(()=>{
      if (!mixer.connected || !ui.online) return
      for (let i=0;i<16;i++){
        const sample=mixer.meters['1']?.[i]??-128
        if (sample>peaks[i]) peaks[i]=sample
        if (sample>=-0.1) clips[i]++
      }
    },50)
    return ()=>clearInterval(timer)
  })

  async function apply(clear:boolean) {
    if (!ready || !grouped || (!clear && !chosen.length)) return
    const changes:Change[]=[]
    const up:Change[]=[]
    for(const id of [...channels,...returns]) {
      for (const n of [pair,pair+1]){
        const prefix=send(id,n)
        const key=prefix+'/level'
        if(number(key)>0) changes.push({path:key,value:0})
        if(number(prefix+'/grpon')) changes.push({path:prefix+'/grpon',value:0})
        if(!clear && chosen.includes(id)) {
          up.push({path:prefix+'/tap',value:tap},{path:key,value:position(level)})
        }
      }
    }
    if (!changes.length && !up.length) return
    const summary=clear?'Clear all sends':('Replace all sends with '+chosen.map(name).join(', ')+' at '+level+' dB')
    if(!confirm(summary+' on AUX '+pair+'–'+(pair+1)+'? Bus mutes and master levels stay unchanged.')) return
    busy=true
    try {
      const result=await command({action:'set',changes:[...changes,...up],confirm:true},clear?'Sends cleared':'Send mix applied')
      if(result && clear) selection=[]
    } finally {busy=false}
  }
</script>

<section class="card">
  <div class="row">
    <h2>Stereo send builder</h2>
    <div class="line">
      {#each pairs as n}
        <button class={{enabled: pair===n}} onclick={()=>{pair=n;selection=[];tap=n===1?1:4}}>
          AUX {n}–{n+1}
        </button>
      {/each}
    </div>
  </div>
  <div class="route">
    <strong>{chosen.length?chosen.map(name).join(' + '):'Select sources'}</strong>
    <ArrowRight size={16}/><span>{taps[tap]}</span>
    <ArrowRight size={16}/><strong>{name(bus(pair))} / {name(bus(pair+1))}</strong>
    <code class={{hot: busOn}}>{busOn?'Output enabled':'Muted'}</code>
  </div>
  <div class="tiles">
    {#each groups as group}
      {const id = $derived(group[0])}
      {const locked = $derived(group.some(blocked))}
      {const active = $derived(selection.includes(id))}
      {const current = $derived(Math.max(...group.flatMap(s=>[number(send(s,pair)+'/level'),number(send(s,pair+1)+'/level')])))}
      <button style:--tint={color(id)} class={{active}} aria-pressed={active} disabled={locked||busy}
        onclick={()=>selection=active?selection.filter(item=>item!==id):[...selection,id]}>
        <b>{name(id)} {#if group.length===2}<Link2 size={13}/>{/if}</b>
        {#if locked}<span><ShieldCheck size={12}/> Return locked</span>
        {:else}<span>Live &nbsp; {signed(db(current))} dB</span>{/if}
      </button>
    {/each}
  </div>
  <div class="row">
    <div class="line">
      <select aria-label="Source tap" bind:value={tap}>
        {#each taps as label,n}<option value={n}>{label}</option>{/each}
      </select>
      <input type="range" min="-60" max="0" step="1" bind:value={level} aria-label="Send level"/>
      <code>{level} dB</code>
    </div>
    <div class="line">
      <button disabled={!ready||!grouped} onclick={()=>apply(true)}>Clear sends</button>
      <button class="primary" disabled={!ready||!grouped||!chosen.length} onclick={()=>apply(false)}>Replace sends</button>
    </div>
  </div>
  {#if !grouped}<p>Link buses {pair} and {pair+1} to use the stereo builder.</p>
  {:else if !mixer.profile?.loops?.length}<p>Check your external return connections before raising sends. No external return profile is loaded.</p>
  {:else}<p>Select instruments for a direct feed, returns for wet-only, or both for a blend. Existing sends to this pair will be replaced.</p>{/if}
</section>
<section class="card">
  <div class="row">
    <div class="line"><Activity size={18}/><h2>Gain staging</h2></div>
    <div class="line">
      <code>Peak {max<=-90?'—':signed(max)+' dBFS'}</code>
      <button onclick={()=>{peaks.fill(-128);clips.fill(0)}}><RotateCcw size={14}/>Reset</button>
    </div>
  </div>
  <p>Play the loudest section. Watch the pre-fader peaks and open a strip to adjust gain. The shaded range marks −18 to −12 dBFS. History starts when you open this view.</p>
  <div class="levels">
    {#each channels as id,i}
      {const p = $derived(peaks[i])}
      {const v = $derived(levels(id)[0]??-128)}
      <button class="channel" onclick={()=>select(id,'Config')}>
        <small>{pad(i+1)}</small><b>{name(id)}</b>
        <span class="meter">
          <i style:width={clamp(1+v/60)*100+'%'}></i>
          <em style:left={clamp(1+p/60)*100+'%'}></em>
        </span>
        <code class={{hot: p>-6}}>{clips[i]?'CLIP ×'+clips[i]:p<=-90?'—':signed(p)}</code>
      </button>
    {/each}
  </div>
</section>
<style>
  .route{display:flex;align-items:center;gap:12px;flex-wrap:wrap;background:#12181e;border:1px solid #303944;padding:12px;border-radius:6px;color:#a6b0bd}
  .route strong{color:var(--cyan);font-size:13px}
  .route code{margin-left:auto}
  .tiles{display:grid;grid-template-columns:repeat(auto-fit,minmax(125px,1fr));gap:7px}
  .tiles button{display:grid;text-align:left;justify-content:stretch;gap:6px;padding:12px;border-left:3px solid var(--tint)}
  .tiles b,.tiles span{display:flex;align-items:center;gap:6px}
  .tiles span{font:500 10px var(--mono);color:#afb6c4}
  .tiles .active{background:color-mix(in srgb,var(--tint) 17%,#15191c);border-color:var(--tint)}
  input{accent-color:var(--cyan);padding:0}
  .levels{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(410px,100%),1fr));gap:4px}
  .channel{display:grid;gap:8px;grid-template-columns:18px 90px 1fr 62px;background:#191e23;border-color:#31373c;text-align:left}
  .channel b{overflow:hidden;text-overflow:ellipsis}
  .meter{height:9px;position:relative;background:linear-gradient(to right,#0e1216 70%,#254543 70% 80%,#0e1216 80%)}
  .meter i{height:100%;display:block;background:var(--cyan)}
  .meter em{position:absolute;background:white;width:2px;inset-block:0}
  code{text-align:right;font-size:11px}
  .hot{color:#ff8868}
</style>
