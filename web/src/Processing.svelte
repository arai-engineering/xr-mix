<script lang="ts">
  import {SlidersHorizontal, X} from '@lucide/svelte'
  import {command,edits,mixer,name,label,writable,type Values} from './mixer.svelte'
  import {changesTo,equal,scopes,snapshot,type Scope} from './processing'
  import EditDiff from './EditDiff.svelte'
  let {id}:{id:string}=$props()
  let dialog:HTMLDialogElement
  type Preset={title:string, fields:Values}
  type Side='A'|'B'
  const sides=['A','B'] as const
  let scope=$state<Scope>('EQ')
  let slots=$state<Partial<Record<Side,Values>>>({})
  let presets=$state<Preset[]>([])
  let title=$state('')
  let selected=$state('')
  let warning=$state('')
  let busy=$state(false)
  let review=$state<{title:string,before:Values,after:Values}>()
  const key=$derived('xr.presets.v1.'+(mixer.demo?'demo':'live')+'.'+scope)
  const paths=$derived(scopes[scope].map(field=>id+'/'+field))
  const current=$derived(snapshot(mixer.values,paths))
  const linked=$derived(current?.targets.some(k=>!k.startsWith(id+'/')))
  const ready=$derived(writable() && !edits.pending && !busy && !!current)
  const stale=$derived(review && !equal(review.before,mixer.values))
  const match=(side:Side)=>!!slots[side] && equal(slots[side],mixer.values)

  function load() {
    selected=''
    presets=[]
    warning=''
    try {
      const records=JSON.parse(localStorage.getItem(key)??'[]')
      if(!Array.isArray(records) || records.some(p=>typeof p?.title!=='string' || !p.title.trim() ||
        !scopes[scope].every(field=>Number.isFinite(p.fields?.[field])))) throw Error()
      presets=records
      selected=presets[0]?.title??''
    } catch {warning='Browser presets unavailable. Check your storage permissions or saved data.'}
  }
  function save(list:Preset[], selection:string) {
    try {
      localStorage.setItem(key,JSON.stringify(list))
      presets=list
      selected=selection
      title=''
      warning=''
    } catch {warning='Could not save browser presets.'}
  }
  function store() {
    const next=title.trim()
    if(!next || !current || !ready || warning) return
    const others=presets.filter(p=>p.title!==next)
    if(others.length!==presets.length && !confirm('Overwrite “'+next+'” on this browser?'))return
    const {expected}=current
    const fields=Object.fromEntries(scopes[scope].map(field=>[field,expected[id+'/'+field]]))
    save([{title:next,fields},...others],next)
  }
  function capture(side:Side) {
    if(!ready || !current) return
    if(slots[side] && !confirm('Replace capture '+side+' with current settings?'))return
    const opposite=side==='A'?'B':'A'
    const other=slots[opposite]
    if(other && !Object.keys(other).every(path=>current.targets.includes(path) || other[path]===current.expected[path])){
      delete slots[opposite]
    }
    slots[side]=current.expected
  }
  function preview(title:string, fields:Values) {
    if(!ready || !current) return
    const before=current.expected
    const after={...before}
    for(const path of current.targets) after[path]=fields[path.slice(7)]
    review={title,before,after}
  }
  function compare(side:Side) {
    const values=slots[side]
    if(!values || !match(side==='A'?'B':'A'))return
    preview('Capture '+side,Object.fromEntries(paths.map(path=>[path.slice(7),values[path]])))
  }
  async function apply() {
    if(!ready || stale || !review)return
    const changes=changesTo(paths,review.before,review.after)
    if(!changes.length)return
    busy=true
    try {
      const result=await command({action:'set',changes,expected:review.before,epoch:mixer.epoch})
      if(result) review=undefined
      else dialog.close() // Expose the server error in the console.
    } finally {busy=false}
  }
</script>

<button onclick={()=>{load();review=undefined;dialog.showModal()}}><SlidersHorizontal size={15}/>A/B &amp; presets</button>
<dialog bind:this={dialog} aria-label="Input processing">
  <div class="row">
    <h2>{label(id)} · {name(id)}</h2>
    <button class="icon" aria-label="Close processing" onclick={()=>dialog.close()}><X size={16}/></button>
  </div>
  <div class="row">
    <select aria-label="Processing scope" value={scope} disabled={!!review||busy} onchange={event=>{
      scope=event.currentTarget.value as Scope
      slots={}
      load()
    }}>
      {#each Object.keys(scopes) as option}<option>{option}</option>{/each}
    </select>
    {#if linked}<code>Linked controls affect both inputs</code>{/if}
  </div>
  {#if !current}
    <p class="warn">Missing input settings or unequal linked controls. Check the patch and stereo links.</p>
  {/if}
  {#if review}
    <h3>Review · {review.title}</h3>
    <EditDiff before={review.before} after={review.after}/>
    {#if stale}<p class="warn">Mix changed. Cancel and review the current settings.</p>{/if}
    <p>Changes affect the live mix immediately. Sidechain sources, input gain, levels and routing stay unchanged.</p>
    <div class="row">
      <button disabled={busy} onclick={()=>review=undefined}>Cancel</button>
      <button class="primary" disabled={!ready || stale || equal(review.before,review.after)} onclick={apply}>Apply processing</button>
    </div>
  {:else}
    <section>
      <h3>Compare settings</h3>
      <p>Capture A, edit the strip and capture B. Both slots clear when you leave this input, change scope or reconnect.</p>
      {#each sides as side}
        <div class="row">
          <button disabled={!ready} onclick={()=>capture(side)}>Capture {side}</button>
          <code>{!slots[side]?'Empty':match(side)?'Current':'Saved'}</code>
          <button disabled={!ready || !slots[side] || match(side) || !match(side==='A'?'B':'A')} onclick={()=>compare(side)}>Review {side}</button>
        </div>
      {/each}
      {#if slots.A && slots.B && !match('A') && !match('B')}
        <p class="warn">The mix differs from both captures. Capture the current settings first.</p>
      {/if}
    </section>
    <section>
      <h3>Browser presets · {scope}</h3>
      <p>Save these settings for other inputs on this browser. Sidechain sources stay with each strip.</p>
      {#if warning}<p class="warn">{warning}</p>{/if}
      <form class="line" onsubmit={e=>{e.preventDefault();store()}}>
        <input aria-label="Preset name" placeholder="Preset name" maxlength={36} bind:value={title}/>
        <button disabled={!ready || !!warning || !title.trim()}>Save preset</button>
      </form>
      {#if presets.length}
        <div class="line">
          <select aria-label="Processing preset" bind:value={selected}>
            {#each presets as preset}<option value={preset.title}>{preset.title}</option>{/each}
          </select>
          <button disabled={!writable() || !selected} onclick={()=>{
            if(confirm('Delete “'+selected+'” from this browser?')){
              const rest=presets.filter(p=>p.title!==selected)
              save(rest,rest[0]?.title??'')
            }
          }}>Delete</button>
          <button disabled={!ready || !selected} onclick={()=>{
            const choice=presets.find(p=>p.title===selected)
            if(choice) preview(choice.title,choice.fields)
          }}>Review preset</button>
        </div>
      {/if}
    </section>
  {/if}
</dialog>
<style>
  dialog{width:534px}
  section{display:grid;gap:12px;border-top:1px solid var(--line);padding-top:16px}
  .line input,.line select{flex:1;min-width:min(100%,165px)}
  h3{overflow-wrap:anywhere}
  .warn{color:#ffd28c}
</style>
