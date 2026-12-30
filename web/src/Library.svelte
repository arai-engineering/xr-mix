<script lang="ts">
  import { Download,Trash2,Upload,Save } from '@lucide/svelte'
  import { mixer,ui,command,notify,seq,pad,number,writable,type Values,type Value } from './mixer.svelte'
  import Param from './Param.svelte'
  import Sessions from './Sessions.svelte'
  import Backup from './Backup.svelte'
  import Identity from './Identity.svelte'
  let title=$state('')
  let selected=$state('')
  let scene=$state<Values>({})
  // OSC floats are 32-bit. JSON round trips may change their last double-precision digits.
  const comparable=(v:Value)=>typeof v==='number'?Math.fround(v):v
  let changed=$derived(Object.entries(scene).filter(([k,v])=>comparable(mixer.values[k])!==comparable(v)))
  let skipped = $state<string[]>([])
  let included = $derived(changed.filter(([k])=>!skipped.includes(k)).map(([k])=>k))
  let file=$state<HTMLInputElement>()
  const fmt=(v:Value)=>typeof v==='number'?String(+v.toFixed(5)):v??'—'
  async function load(name:string) {
    const data=await command({action:'scene',name})
    if (data) {selected=name; scene=data; skipped=[]}
  }
  async function save(name:string,values?:Values) {
    const replace=mixer.scenes.includes(name)
    if (!name || (replace&&!confirm('Overwrite “'+name+'”?'))) return
    const result=await command({action:values?'import':'save',name,values,confirm:replace},'Saved '+name)
    if (result) {title='';await load(name)}
  }
  async function restore() {
    if (!confirm('Recall “'+selected+'”? This applies mix changes immediately.')) return
    await command({action:'recall',name:selected,paths:included,confirm:true,target:scene,epoch:mixer.epoch,generation:mixer.generation},'Recalled '+selected)
  }
  async function remove() {
    if (!confirm('Delete “'+selected+'”?')) return
    if (await command({action:'delete',name:selected,confirm:true},'Deleted '+selected)) {
      selected='';scene={}
    }
  }
  function download() {
    const a=document.createElement('a')
    a.href=URL.createObjectURL(new Blob([JSON.stringify({name:selected,values:scene},null,2)],{type:'application/json'}))
    a.download=selected+'.json'
    a.click()
    setTimeout(()=>URL.revokeObjectURL(a.href),1000)
  }
  async function upload() {
    try {
      const doc=file?.files?.[0]
      if (!doc || doc.size>1024*1024) throw new Error()
      const data=JSON.parse(await doc.text())
      if(typeof data.name!=='string' || !data.values || typeof data.values!=='object') throw new Error()
      await save(data.name,data.values)
    } catch {notify('Select an XR Mix scene JSON file up to 1 MB',true)}
    finally {if(file) file.value=''}
  }
  const warning='Change the shared console configuration?'

  // X AIR stores a 59-position recall mask on each hardware slot.
  const numbered=(label:string,count:number)=>seq(count).map(n=>label+' '+n)
  const scopeLabels=[
    ...numbered('Input',16),'Aux return',...numbered('FX return',4),...numbered('Bus',6),
    ...numbered('FX send master',4),'Main LR',...numbered('DCA',4),...numbered('FX',4),
    'Source','Input settings','Configuration','EQ','Dynamics',...numbered('Bus send',6),
    ...numbered('FX send',4),'Faders and pan','Mutes','Routing','Console configuration'
  ]
  function snapshotScope(value:Value) {
    if(typeof value!=='string' || value.length!==scopeLabels.length) return 'Recall scope unavailable'
    const included=scopeLabels.filter((_,i)=>value[i]==='+')
    if(!included.length) return 'Recall scope is empty'
    if(included.length===scopeLabels.length) return 'Full recall scope'
    return 'Recall scope · '+included.join(', ')
  }
  const snapshots=$derived(seq(64).map(n=>{
    const slot=pad(n)
    const path='/-snap/'+slot+'/name'
    return {slot,path,name:String(mixer.values[path]??''),scope:snapshotScope(mixer.values['/-snap/'+slot+'/scope'])}
  }).filter(s=>s.name.trim()))
  let editing=$state<{path:string,original:string,name:string}>()
  async function renameSnapshot(slot:string) {
    if(!editing || !writable()) return
    const {path,original}=editing
    const value=editing.name.trim()
    if(mixer.values[path]!==original) {
      editing=undefined
      return notify('This snapshot changed. Check its current name and try again.',true)
    }
    if(!value || value===original) return
    if(new TextEncoder().encode(value).length>31) return notify('Snapshot names can use up to 31 UTF-8 bytes.',true)
    if(!confirm('Rename slot '+slot+' from “'+original+'” to “'+value+'”? This changes the name on the mixer immediately.')) return
    if(await command({action:'set',changes:[{path,value}],confirm:true},'Renamed snapshot '+slot)) editing=undefined
  }
</script>
{#if ui.page==='Scenes'}
  <div class="row"><h1>Scenes</h1>
    <input type="file" accept=".json,application/json" hidden bind:this={file} onchange={upload}/>
    <button disabled={!writable()} onclick={()=>file?.click()}><Upload size={15}/>Import</button>
  </div>
  <section class="card">
    <form class="line" onsubmit={e=>{e.preventDefault();void save(title.trim())}}>
      <input placeholder="Scene name" aria-label="Scene name" maxlength={80} bind:value={title}/>
      <button class="primary" disabled={!writable() || !title.trim()}><Save size={15}/>Save mix</button>
    </form>
    <p>Scenes store supported mix settings on the server. Routing, headamps, links, FX algorithms and recorder transport stay unchanged.</p>
    <div class="line">
      {#each mixer.scenes as key}
        <button class={[{ enabled: key===selected }]} onclick={()=>load(key)}>{key}</button>
      {:else}<small>No saved scenes yet</small>{/each}
    </div>
  </section>
  {#if selected}
    <section class="card">
      <div class="row">
        <h2>{selected}</h2>
        <div class="line">
          <button disabled={!writable()} onclick={remove}><Trash2 size={15}/>Delete</button>
          <button onclick={download}><Download size={15}/>Export</button>
          <button class="primary" disabled={!included.length||!writable()} onclick={restore}>Recall {included.length} changes</button>
        </div>
      </div>
      {#if changed.length}
        <div class="line">
          <button onclick={()=>skipped=[]}>Select all</button>
          <button onclick={()=>skipped=changed.map(([k])=>k)}>Clear selection</button>
          <small>Stereo links can also affect the paired strip.</small>
        </div>
        <div class="list">
          {#each changed as [k,v]}
            <label class="row">
              <span class="line"><input type="checkbox" checked={!skipped.includes(k)}
                onchange={e=>skipped=e.currentTarget.checked?skipped.filter(key=>key!==k):[...skipped,k]}/><code>{k}</code></span>
              <code>{fmt(mixer.values[k])} → {fmt(v)}</code>
            </label>
          {/each}
        </div>
      {:else}<p>Current mix matches this scene.</p>{/if}
    </section>
  {/if}
  {#if mixer.session.role==='admin'}<Backup {load}/>{/if}
  <details class="card">
    <summary>Hardware snapshots · {snapshots.length} named slots</summary>
    <p>Renaming a snapshot updates the mixer immediately. Its saved mix and recall scope stay unchanged. Save, load and delete are separate offline maintenance operations in the host CLI.</p>
    {#each snapshots as snap (snap.slot)}
      <div class="row">
        <div class="line"><code>Slot {snap.slot}</code><h2>{snap.name}</h2></div>
        {#if editing?.path===snap.path}
          <form class="line" onsubmit={e=>{e.preventDefault();void renameSnapshot(snap.slot)}}>
            <input aria-label={'Snapshot '+snap.slot+' name'} maxlength={31} required bind:value={editing.name}/>
            <button type="button" onclick={()=>editing=undefined}>Cancel</button>
            <button class="primary" disabled={!writable() || !editing.name.trim() || editing.name.trim()===editing.original}>Apply name</button>
          </form>
        {:else}
          <button disabled={!writable()} aria-label={'Rename snapshot '+snap.slot}
            onclick={()=>editing={path:snap.path,original:snap.name,name:snap.name}}>Rename</button>
        {/if}
      </div>
      <small>{snap.scope}</small>
    {:else}
      <small>{mixer.connected?'No named snapshots on this mixer.':'Waiting for mixer data.'}</small>
    {/each}
  </details>
{:else if ui.page==='Agents' && mixer.session.role==='admin'}
  <h1>Agent access</h1>
  <section class="card">
    <div class="row">
      <h2>{mixer.armed?(mixer.proposals_only?'Proposals only':'Agent writes enabled'):'Read-only access'}</h2>
      {#if !mixer.armed && mixer.reviewers.length}
        <button class="primary" disabled={!writable()} onclick={()=>command({action:'arm',proposals_only:true})}>Allow proposals only · 15 min</button>
      {/if}
      <button class={[{ danger: mixer.armed }]} disabled={ui.locked} onclick={()=>{
        if (mixer.armed || confirm('Allow authorized agents to edit the mix for 15 minutes?')) command({action:mixer.armed?'disarm':'arm'})
      }}>{mixer.armed?'Disarm':'Arm for 15 minutes'}</button>
    </div>
    <p>Proposals only keeps direct agent writes disabled. Full arming lets operators adjust the mix directly. Advisors can only propose processing changes. Review the evidence before approving. Requests expire within two minutes.</p>
    {#each mixer.agents as agent}
      <div class="row">
        <div class="line">{agent}<small>{mixer.viewers.includes(agent)?'Read only':mixer.reviewers.includes(agent)?'Proposal only':'Operator'}</small></div>
        <button disabled={ui.locked} onclick={()=>{
          if(confirm('Revoke access for '+agent+'?')) command({action:'revoke',name:agent})
        }}>Revoke</button>
      </div>
    {:else}<small>No authorized agents</small>{/each}
  </section>
  <section class="card">
    <h2>Pending requests</h2>
    {#each mixer.pending as req}
      <h3>{req.agent} · {req.changes.length} changes</h3>
      {#if req.review}
        <p>{req.review.check.evidence}</p>
        <strong>{req.review.check.suggestion}</strong>
        <p>{req.review.check.limitation}</p>
      {/if}
      <div class="list">
        {#each req.changes as c}
          <div class="row"><code>{c.path}</code><code>{fmt(mixer.values[c.path])} → {fmt(c.value)}</code></div>
        {/each}
      </div>
      <div class="line">
        <button disabled={ui.locked} onclick={()=>command({action:'reject',id:req.id,confirm:true})}>Reject</button>
        <button class="primary" disabled={!writable()} onclick={()=>{
          if(confirm('Apply all '+req.changes.length+' requested changes from '+req.agent+'?')) command({action:'approve',id:req.id,confirm:true})
        }}>Approve</button>
      </div>
    {:else}<small>No requests to review</small>{/each}
  </section>
{:else}
  <div class="row"><h1>Settings</h1><code>XR Mix {mixer.version}</code></div>
  <Identity/>
  {#if mixer.session.role==='admin'}<Sessions/>{/if}
  <div class="grid">
    <section class="card">
      <h2>{mixer.model || 'Mixer'} · {mixer.firmware}</h2>
      <p>{mixer.demo?'Local simulation · no mixer connected':mixer.connected&&ui.online?'Connected':'Synchronizing with mixer'}</p>
      {#if mixer.mixer_ip}
        <p>Mixer IP <code>{mixer.mixer_ip}</code><br/>To switch mixers, start XR Mix with <code>serve --choose</code> next time.</p>
      {/if}
      <code>{Object.keys(mixer.values).length} parameters · {Object.keys(mixer.meters).length} meter banks</code>
      <p>Drag vertically to adjust controls. Hold Shift or enable Fine for precise changes. Double-click to center a pan or set a fader to unity.</p>
      <div class="line">
        <label>Peak hold
          <select bind:value={ui.peakHold}>
            <option value={500}>0.5 s</option><option value={1300}>1.3 s</option><option value={3000}>3 s</option><option value={Infinity}>Until reset</option>
          </select>
        </label>
        <label>Clip alert
          <select bind:value={ui.clipAt}>
            {#each [-6,-3,-1,-0.1,0] as threshold}<option value={threshold}>{threshold} dBFS</option>{/each}
          </select>
        </label>
      </div>
      {#if mixer.session.role==='viewer'}
        <p>Viewer access is read-only. You can choose layers and run a soundcheck on this browser.</p>
      {:else}
        <p>Click a fader reading to enter dB. Use number keys for views, [ and ] for banks, L to lock and R to clear peaks.</p>
        <p>The console lock prevents edits from this screen. Other devices and armed agents remain independent.</p>
      {/if}
    </section>
    <section class="card">
      <h2>Stereo link preferences</h2>
      <div class="line">
        {#each ['fdrmute','preamp','dyn','eq'] as pref,i}
          <Param path={'/config/linkcfg/'+pref} label={['Fader & mute','Preamp','Dynamics','EQ'][i]} {warning}/>
        {/each}
      </div>
      <h2>Automix groups</h2>
      <div class="line">
        {#each ['X','Y'] as group}<Param path={'/config/amixenable/'+group} label={'Enable '+group} {warning}/><Param path={'/config/amixlock/'+group} label={'Lock '+group} {warning}/>{/each}
      </div>
    </section>
  </div>
{/if}
{#if ui.page!=='Scenes' && mixer.session.role==='admin'}
  <section class="card">
    <h2>Recent activity</h2>
    <div class="list">
      {#each mixer.activity as event}<code>{event}</code>{:else}<small>No recent changes</small>{/each}
    </div>
  </section>
{/if}

<style>
  .list{display:flex;flex-direction:column;gap:9px;overflow:auto;max-height:40dvh}
  h2{overflow-wrap:anywhere}
  summary{cursor:pointer}
  summary+p{margin-top:12px}
</style>
