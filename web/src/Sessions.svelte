<script lang="ts">
  import { onMount } from 'svelte'
  import { Copy, QrCode, UserPlus, Users, X } from '@lucide/svelte'
  import { api, busLink, mixer, name, notify, pad, roleNames, seq, standaloneBus, ui, type Session } from './mixer.svelte'

  interface Entry extends Session { expires:number, pending:boolean, online:boolean }
  interface List { sessions:Entry[], url:string, lan:boolean }
  interface Invite { id:string, code:string, url:string, qr:{size:number,path:string}, expires:number }
  let list = $state<List>()
  let guest = $state('')
  let role = $state<'viewer'|'monitor'|'operator'>('viewer')
  let bus = $state(0)
  let busy = $state(false)
  let error = $state('')
  let offline = $state(false)
  let now = $state(Math.floor(Date.now()/1000))
  // Invitations are displayed only in the tab that issued them. The server
  // lists public session ids, never the original code or private link.
  let invitations = $state<Record<string,Invite>>({})
  let selected = $state('')
  const active = $derived(invitations[selected])
  const remaining = $derived(active ? Math.max(0,active.expires-now) : 0)
  const connected = $derived(ui.online && (mixer.connected || mixer.demo))
  const choices = $derived(connected ? seq(6).filter(standaloneBus) : [])
  const unavailable = $derived([1,3,5].filter(n=>!standaloneBus(n)))
  const allLinked = $derived(unavailable.length===3 && unavailable.every(n=>busLink(n)===1))
  // Don't silently restore a previous choice if a pair is linked and later split.
  $effect(()=>{if (bus && !choices.includes(bus)) bus=0})
  const disabled = $derived(!ui.online || ui.locked || busy)
  const valid = $derived(guest.trim() && (role!=='monitor' || choices.includes(bus)))
  let revision = 0

  async function refresh() {
    const request = ++revision
    try {
      const current:List = await api('sessions')
      if (request!==revision) return
      list = current
      offline = false
      for (const id of Object.keys(invitations)) {
        if (!current.sessions.some(s=>s.id===id && s.pending)) delete invitations[id]
      }
    } catch {
      if (request===revision) offline = true
    }
  }
  onMount(()=>{
    void refresh()
    const poll = setInterval(()=>{if (!busy && ui.online) void refresh()},2500)
    const clock = setInterval(()=>now=Math.floor(Date.now()/1000),1000)
    return ()=>{clearInterval(poll);clearInterval(clock)}
  })

  async function invite() {
    if (!valid || disabled) return
    busy=true
    error=''
    revision++
    try {
      const item:Invite = await api('sessions',{name:guest.trim(),role,bus:role==='monitor'?bus:undefined})
      invitations[item.id]=item
      selected=item.id
      guest=''
      await refresh()
    } catch (e) { error=(e as Error).message }
    finally { busy=false }
  }
  async function revoke(entry:Entry) {
    const action = entry.pending?'Cancel the invitation for':'Revoke access for'
    if (disabled || !confirm(action+' “'+entry.name+'”?')) return
    busy=true
    error=''
    revision++
    try {
      await api('sessions/'+encodeURIComponent(entry.id),undefined,'DELETE')
      delete invitations[entry.id]
      await refresh()
    } catch (e) { error=(e as Error).message }
    finally { busy=false }
  }
  async function copy(value:string) {
    try { await navigator.clipboard.writeText(value); notify('Copied to clipboard') }
    catch { notify('Select the text to copy it manually.',true) }
  }
</script>

<section class="card sessions" aria-label="Sessions">
  <div class="row">
    <div class="line"><Users size={18}/><h2>Sessions</h2></div>
    {#if list}<code>{list.url}</code>{/if}
  </div>
  {#if list}
    {#if list.lan}
      <p>Share one invitation per browser on your private network. Trust the host’s public XR Mix certificate on each device first.</p>
    {:else}
      <p><strong>This computer only.</strong> Try an invitation in a private window. {mixer.demo?'Demo stays on this computer.':'For a phone, start XR Mix with HTTPS on your private network.'}</p>
    {/if}
    <form onsubmit={event=>{event.preventDefault();void invite()}}>
      <label>Session name
        <input bind:value={guest} maxlength="32" placeholder="e.g. Maya’s phone" required disabled={disabled}/>
      </label>
      <label>Role
        <select bind:value={role} disabled={disabled}>
          <option value="viewer">Viewer</option>
          <option value="monitor">Monitor</option>
          <option value="operator">Operator</option>
        </select>
      </label>
      {#if role==='monitor'}
        <label>Monitor bus
          <select bind:value={bus} disabled={disabled || !choices.length} aria-describedby="monitor-help">
            <option value={0}>{choices.length?'Choose bus':'Unavailable'}</option>
            {#each choices as n}<option value={n}>{n} · {name('/bus/'+n)}</option>{/each}
          </select>
        </label>
      {/if}
      <button class="primary" disabled={disabled || !valid}><UserPlus size={15}/>Create invitation</button>
    </form>
    <small id="monitor-help" role="status">
      {#if role==='viewer'}View the console and meters without making changes.
      {:else if role==='operator'}Control the mix, routing, scenes and USB recorder. Only admins manage sessions and agents.
      {:else if !connected}Waiting for the mixer connection to check bus links.
      {:else if allLinked}<strong>All six buses are stereo-linked.</strong> Monitor access requires one unlinked bus.
      {:else if !choices.length}Monitor access requires one unlinked bus. Waiting for the mixer to report the remaining links.
      {:else}Adjust input sends to one unlinked bus. Main LR, bus masters and returns stay off limits.{/if}
    </small>
    {#if role==='monitor' && connected && unavailable.length}
      <div class="pairs" role="group" aria-label="Unavailable monitor buses">
        {#each unavailable as first}
          <div>
            <span>Buses {first}–{first+1}</span>
            <b>{name('/bus/'+first)} / {name('/bus/'+(first+1))}</b>
            <small>{busLink(first)===1?'Stereo linked':'Link status unknown'}</small>
          </div>
        {/each}
      </div>
    {/if}
    {#if error}<p role="alert">{error}</p>{/if}
    {#if active && remaining && !ui.locked}
      <div class="invite">
        <svg viewBox={'0 0 '+active.qr.size+' '+active.qr.size} role="img" aria-label="Invitation QR code" shape-rendering="crispEdges">
          <rect width="100%" height="100%" fill="white"/>
          <path d={active.qr.path} fill="black"/>
        </svg>
        <div class="details">
          <strong>Invitation for {list.sessions.find(s=>s.id===selected)?.name}</strong>
          <small>Single use · expires in {Math.floor(remaining/60)}:{pad(remaining%60)}</small>
          <div class="line">
            <code class="digits">{active.code.slice(0,4)} {active.code.slice(4)}</code>
            <button aria-label="Copy code" onclick={()=>copy(active.code)} class="icon"><Copy size={15}/></button>
          </div>
          <code class="url">{active.url}</code>
          <button onclick={()=>copy(active.url)}><Copy size={14}/>Copy link</button>
        </div>
        <button class="icon hide" aria-label="Hide invitation" onclick={()=>selected=''}><X size={15}/></button>
      </div>
    {/if}
    <ul>
      {#each list.sessions as entry (entry.id)}
        <li class="row">
          <div class="entry">
            <div class="line">
              <strong>{entry.name}</strong>
              <code title="Session ID">#{entry.id.slice(-6)}</code>
              <small class={{online:entry.online}}>{entry.id===mixer.session.id?'This browser':entry.pending?'Invited':entry.online?'Online':'Offline'}</small>
            </div>
            <small>{roleNames[entry.role]}{entry.bus?' · Bus '+entry.bus:''} · Expires {new Date(entry.expires*1000).toLocaleString()}</small>
          </div>
          {#if entry.id!==mixer.session.id}
            <div class="line">
              {#if entry.pending && invitations[entry.id] && entry.expires>now && selected!==entry.id}
                <button disabled={disabled} aria-label={'Show invitation for '+entry.name} onclick={()=>selected=entry.id}><QrCode size={16}/>Show</button>
              {/if}
              <button disabled={disabled} aria-label={(entry.pending?'Cancel invitation for ':'Revoke access for ')+entry.name}
                onclick={()=>revoke(entry)}>{entry.pending?'Cancel':'Revoke'}</button>
            </div>
          {/if}
        </li>
      {:else}
        <li><small>No other browsers or pending invitations.</small></li>
      {/each}
    </ul>
  {/if}
  {#if offline}<p role="alert">Couldn’t refresh sessions. Retrying…</p>
  {:else if !list}<p>Loading sessions…</p>{/if}
</section>

<style>
  .sessions{container-type:inline-size}
  strong{font-size:13px;overflow-wrap:anywhere}
  form{display:flex;flex-wrap:wrap;align-items:end;gap:10px}
  label{display:grid;min-width:0;gap:6px;flex:1 1 124px;color:var(--subtle);font-size:12px}
  label:first-child{flex-basis:190px}
  input,select{width:100%;color:#e4e9ef}
  button.primary{min-height:36px}
  form+small{margin-top:-6px;line-height:1.55}
  .pairs{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(100%,210px),1fr));gap:8px}
  .pairs>div{display:grid;gap:4px;padding:10px 12px;border-radius:5px;background:#12161a;font-size:12px}
  .pairs span{color:var(--subtle)}
  .pairs b{font-weight:600;overflow-wrap:anywhere}
  .online,.line strong{color:var(--cyan)}
  .invite{display:flex;align-items:center;gap:18px;position:relative;background:#10181a;border-radius:8px;padding:14px;border:1px solid #315956}
  svg[role=img]{width:168px;max-width:100%;height:auto;border-radius:4px}
  .details,.entry{min-width:0;display:grid;gap:6px}
  .details{justify-items:start;padding-right:32px}
  .digits,.url{user-select:all;cursor:text}
  .digits{font-size:24px;color:var(--cyan);letter-spacing:.08em}
  .hide{position:absolute;top:10px;right:10px}
  ul{list-style:none;padding:0;margin:0}
  li{padding-block:12px;border-top:1px solid var(--line)}
  li:last-child{padding-bottom:0}
  [role=alert]{color:#ffac9c}
  @container(max-width:500px){
    .invite{flex-direction:column}
    .details{padding-right:0;justify-items:center;text-align:center}
    label:first-child,button.primary{flex-basis:100%}
    button,input,select{min-height:40px}
  }
  @container(max-width:274px){
    .invite{padding-top:56px}
  }
</style>
