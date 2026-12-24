<script lang="ts">
  import { ArrowRight, ShieldCheck, Link2 } from '@lucide/svelte'
  import Soundcheck from './Soundcheck.svelte'
  import { mixer, name, channels, returns, command, number, writable, color,
    position, signed, db, pad, type Change } from './mixer.svelte'

  let pair = $state(1)
  let tap = $state(1)
  let selection = $state<string[]>([])
  let level = $state(-24)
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
  const protectedAux = $derived([...new Set(mixer.profile?.loops?.map(([,dest])=>dest.split('/').pop()))].sort())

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
  <p>
    {#if protectedAux.length}
      <strong>Profile loaded · Return guard configured for AUX {protectedAux.join(', ')}.</strong>
      Verify the physical cables match the profile.
    {:else}
      <strong class="hot">{mixer.profile?'Profile loaded without external returns.':'No studio profile loaded.'}</strong>
      Check external returns before raising sends. External feedback paths are unguarded.
    {/if}
    {#if !grouped}Link buses {pair} and {pair+1} to use the stereo builder.
    {:else}Choose instruments for a direct feed, returns for wet-only, or both for a blend. This replaces existing sends to the pair.{/if}
  </p>
</section>
<Soundcheck/>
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
  code{text-align:right;font-size:11px}
  .hot{color:#ff8868}
</style>
