<script lang="ts">
  import { onMount } from 'svelte'
  import {
    AudioLines, Activity, SlidersVertical, ChartNoAxesColumn, Route, PanelsTopLeft, Save,
    LockKeyhole, LockKeyholeOpen, Bot, Settings2, Usb, Layers,
    MousePointer2, Headphones, Plus, X, Radio, ArrowRight, Terminal
  } from '@lucide/svelte'
  import { mixer,ui,connect,pair,leave,roleNames,name,channels,returns,buses,dcas,effects,destinations,
    change,number,defined,seq,toggle,writable,sources,notify,pad,strips } from './mixer.svelte'
  import Strip from './Strip.svelte'
  import Spectrum from './Spectrum.svelte'
  import Channel from './Channel.svelte'
  import Insights from './Insights.svelte'
  import MixHistory from './MixHistory.svelte'
  import Analyzer from './Analyzer.svelte'
  import Routing from './Routing.svelte'
  import Library from './Library.svelte'
  import Rack from './Rack.svelte'
  import MonitorMix from './MonitorMix.svelte'

  const pages = [
    {title:'Mixer',icon:SlidersVertical}, {title:'Channel',icon:AudioLines},
    {title:'Analyzer',icon:ChartNoAxesColumn},{title:'Routing',icon:Route},
    {title:'Effects',icon:PanelsTopLeft},{title:'Scenes',icon:Save},
    {title:'USB',icon:Usb},{title:'Agents',icon:Bot},{title:'Settings',icon:Settings2},
    {title:'Insights',icon:Activity}
  ]
  const tabs = $derived(pages.filter(tab=>tab.title!=='Agents' || mixer.session.role==='admin'))
  const base: Record<string,string[]> = {
    '1–8':channels.slice(0,8), '9–16':channels.slice(8), 'All':channels,
    'Returns':returns, 'Buses':buses, 'FX sends':effects, 'DCAs':dcas
  }
  let banks:Record<string,string[]> = $derived({...base,...mixer.profile?.layers,...ui.layers})
  let rows = $derived((banks[ui.bank]??base['1–8']).filter(id=>strips.includes(id)))
  let sendable = $derived(rows.some(id=>sources.includes(id)))
  let destination = $derived(ui.page==='Mixer' && sendable ? ui.send : 0)
  let code = $state('')
  let pairError = $state('')
  let connecting = $state(false)
  let paired = $derived(Boolean(mixer.session.id))
  const local = ['127.0.0.1','localhost','[::1]'].includes(location.hostname)
  function invitation() {
    if (!location.hash.startsWith('#join=')) return
    const digits = location.hash.slice(6)
    history.replaceState(history.state,'',location.pathname+location.search)
    code = /^\d{8}$/.test(digits) ? digits.slice(0,4)+' '+digits.slice(4) : ''
    pairError = code?'':'Invalid invitation. Enter the eight-digit code from the host.'
    ui.joining = true
  }
  invitation()
  let status = $derived(!ui.online?'Reconnecting':mixer.demo?'Demo':mixer.connected?'Live':'Syncing')
  let solos = $derived(seq(32).map(n=>'/-stat/solosw/'+pad(n)).filter(path=>number(path)))
  let layerDialog=$state<HTMLDialogElement>()
  let masterDialog=$state<HTMLDialogElement>()
  let layerName = $state('')
  let layer = $state<string[]>([])

  onMount(() => {
    window.addEventListener('hashchange',invitation)
    try {ui.layers=JSON.parse(localStorage.getItem('xr.layers')??'{}')} catch {ui.layers={}}
    void connect()
    function shortcuts(event:KeyboardEvent) {
      if(ui.pairing || ui.joining || mixer.session.role==='monitor' || event.repeat || event.ctrlKey || event.altKey || event.metaKey ||
        document.querySelector('dialog[open]') ||
        (event.target instanceof HTMLElement && event.target.matches('input,textarea,select,[contenteditable]'))) return
      const key=event.key.toLowerCase()
      if(key==='l') ui.locked=!ui.locked
      if(key==='r') ui.peakReset++
      if(/^[0-9]$/.test(key) && tabs[(Number(key)||10)-1]) browse(tabs[(Number(key)||10)-1].title)
      if(ui.page==='Mixer' && (key==='[' || key===']')) {
        const labels=Object.keys(banks)
        ui.bank=labels[(labels.indexOf(ui.bank)+labels.length+(key==='['?-1:1))%labels.length]
        ui.send=0
      }
    }
    window.addEventListener('keydown',shortcuts)
    return ()=>{
      window.removeEventListener('keydown',shortcuts)
      window.removeEventListener('hashchange',invitation)
    }
  })
  function persist() {
    try {localStorage.setItem('xr.layers',JSON.stringify(ui.layers))} catch {notify('Layout storage unavailable',true)}
  }
  function save() {
    const key=layerName.trim()
    if (!key || !layer.length || key in base || Object.hasOwn(mixer.profile?.layers??{},key)) {
      notify('Choose strips and a unique layer name',true)
      return
    }
    ui.layers[key]=layer
    ui.bank=key
    persist()
    layerDialog?.close()
  }
  function browse(page: string) {
    ui.page = page
    if (page==='Channel' && ui.detail==='Sends' && !sources.includes(ui.selected)) ui.detail='Config'
  }
  async function submitPair(event: SubmitEvent) {
    event.preventDefault()
    if (connecting || (!paired && !ui.pairing)) return
    connecting = true
    pairError = ''
    try {
      await pair(code.replace(/\s/g, ''))
      ui.joining = false
      code = ''
    } catch (error) {
      pairError = error instanceof TypeError ? 'Cannot reach XR Mix. Check that the server is running.' : (error as Error).message
    } finally {
      connecting = false
    }
  }
</script>

{#snippet brand()}
  <div class="brand">
    <svg viewBox="0 0 36 32" width="32" height="32" fill="none" stroke="currentColor" stroke-width="4" stroke-linecap="round" aria-hidden="true">
      <path d="M3 13v6M10 6v20M17 3v26M24 9v14M31 13v6"/>
    </svg>
    <strong>XR<span> MIX</span></strong>
  </div>
{/snippet}

{#if ui.pairing || ui.joining}
  <section class="pairing">
    <form class="card" onsubmit={submitPair}>
      {@render brand()}
      <div>
        <h1>{paired?'Switch session?':'Pair this browser'}</h1>
        <p id="pair-instructions">
          {#if paired}
            You’re using <strong>{mixer.session.name}</strong> · {roleNames[mixer.session.role]}.
            Connecting replaces this session in all tabs for this address.
          {:else}
            Enter your eight-digit invitation code from the host.
          {/if}
        </p>
      </div>
      <input placeholder="0000 0000" aria-label="Pairing code" required inputmode="numeric" autocomplete="one-time-code"
        pattern={'\\s*[0-9]{4}\\s*[0-9]{4}\\s*'} title="Enter eight digits with an optional space in the middle."
        aria-describedby={pairError?'pair-error':'pair-instructions'} aria-invalid={Boolean(pairError)}
        readonly={connecting} bind:value={code} oninput={()=>pairError=''}/>
      {#if pairError}<p id="pair-error" role="alert">{pairError}</p>{/if}
      <button class="primary" disabled={connecting || (!paired && !ui.pairing)}>
        {connecting?'Connecting…':'Connect'}<ArrowRight size={17} aria-hidden="true"/>
      </button>
      {#if paired}
        <button type="button" disabled={connecting} onclick={()=>{ui.joining=false;code='';pairError=''}}>Keep current session</button>
      {:else if ui.pairing && local}
        <div class="pair-help">
          <Terminal size={17} aria-hidden="true"/>
          <p>For admin access on this computer, press <kbd>P</kbd> in the terminal dashboard or run <code>xr-mix pair</code> with the running server’s <code>--home</code>.</p>
        </div>
        <button type="button" disabled={connecting} onclick={leave}>Clear session and reload</button>
      {:else if ui.pairing}
        <p class="pair-help">Ask the host to open Settings → Sessions for a fresh invitation.</p>
      {:else}
        <small role="status">Checking this browser’s session…</small>
      {/if}
    </form>
  </section>
{:else if mixer.session.role==='monitor'}
  <MonitorMix/>
{:else}
  <div class="console">
    <header>
      {@render brand()}
      <nav aria-label="Workspace">
        {#each tabs as tab}
          <button class={[{ current: ui.page===tab.title }]} aria-label={tab.title} title={tab.title}
            aria-current={ui.page===tab.title?'page':undefined} onclick={() => browse(tab.title)}>
            <tab.icon size={17} strokeWidth={1.85}/>
            <span class={[{ compact: ['Settings','Agents'].includes(tab.title) }]}>{tab.title}</span>
            {#if tab.title==='Agents' && (mixer.armed || mixer.pending.length)}<b class="alert">{mixer.pending.length||'•'}</b>{/if}
          </button>
        {/each}
      </nav>
      <div class="tools">
        {#if ui.page!=='Mixer'}
          <button class="quick-master" aria-label="Master strip" onclick={()=>masterDialog?.showModal()}>LR</button>
        {/if}
        <button class="status" onclick={() => ui.page='Settings'} title="Connection diagnostics">
          <i class={[{ warn: !ui.online || !mixer.connected }]}></i>
          {#if paired && mixer.session.role!=='admin'}
            <b class="guest">{mixer.session.name} · {roleNames[mixer.session.role]}</b>
          {:else}<span>{mixer.model || 'XR'}</span>{/if}
          {status}
        </button>
        {#if mixer.session.role!=='viewer'}
        <MixHistory/>
        <button class={['icon', { enabled: ui.locked }]} aria-label={ui.locked?'Unlock console':'Lock console'}
          title={ui.locked?'Unlock console':'Lock console'} onclick={() => ui.locked=!ui.locked}>
          {#if ui.locked}<LockKeyhole size={17}/>{:else}<LockKeyholeOpen size={17}/>{/if}
        </button>
        {/if}
      </div>
    </header>

    {#if ui.page==='Mixer'}
      <section class="toolbar">
        <div class="layers">
          <Layers size={16}/>
          {#each Object.keys(banks) as bank}
            <button class={[{ chosen: ui.bank===bank }]} onclick={() => {ui.bank=bank;ui.send=0}}>{bank}</button>
          {/each}
          <button disabled={ui.locked} aria-label="Custom layer" title="Custom layer" onclick={()=>{
            layerName=Object.hasOwn(ui.layers,ui.bank)?ui.bank:''
            layer=layerName?[...rows]:[]
            layerDialog?.showModal()
          }}><Plus size={16}/></button>
        </div>
        <label class={['sends', { active: destination }]}>
          <span>Sends on faders</span>
          <select aria-label="Sends on faders" disabled={!sendable} value={destination}
            onchange={e=>ui.send=Number(e.currentTarget.value)}>
            {#each destinations as id,n}<option value={n}>{name(id)}</option>{/each}
          </select>
        </label>
      </section>
    {/if}

    <main>
      {#if ui.page==='Mixer'}
        {#key ui.bank}
          <section aria-label="Channel strips" class="strips">
            {#each rows.filter(id=>!destination || sources.includes(id)) as id}<Strip {id} send={destination}/>{/each}
          </section>
        {/key}
      {:else}
        {#key ui.page}
          <div class="workspace">
            {#if ui.page==='Channel'}<Channel/>
            {:else if ui.page==='Insights'}<Insights/>
            {:else if ui.page==='Analyzer'}<Analyzer/>
            {:else if ui.page==='Routing'}<Routing/>
            {:else if ui.page==='Effects' || ui.page==='USB'}<Rack/>
            {:else}<Library/>{/if}
          </div>
        {/key}
      {/if}
      <aside class="master"><Strip id={destinations[destination]} master/></aside>
    </main>

    <footer>
      <div class="groupbuttons">
        <span>Mute groups</span>
        {#each seq(4) as n}
          {const path = $derived('/config/mute/'+n)}
          <button class={[{ muted: number(path) }]} disabled={!writable() || !defined(path)} aria-label={'Mute group '+n}
            aria-pressed={Boolean(number(path))} title={mixer.profile?.groups?.[n-1]} onclick={()=>toggle(path)}>{n}
            {#if mixer.profile?.groups?.[n-1]}<span>{mixer.profile.groups[n-1]}</span>{/if}
          </button>
        {/each}
      </div>
      <button class={[{ enabled: solos.length }]} disabled={!writable() || !solos.length} aria-label="Clear solos"
        title="Clear solos" onclick={()=>change(solos.map(path=>({path,value:0})))}>
        <Headphones size={15}/><span>Clear solo</span>{#if solos.length}{solos.length}{/if}
      </button>
      <button class={[{ enabled: ui.fine }]} aria-label="Fine adjustment" title="Fine adjustment" aria-pressed={ui.fine} onclick={()=>ui.fine=!ui.fine}>
        <MousePointer2 size={14}/><span>Fine</span>
      </button>
      <button class="peaks" onclick={()=>ui.peakReset++}>Reset peaks</button>
      <button class="scope" onclick={()=>ui.page='Analyzer'} aria-label="Open real-time analyzer">
        <div><Spectrum tiny/></div> RTA
      </button>
    </footer>
  </div>
  <dialog class="master-popup" bind:this={masterDialog}>
    <button class="icon" aria-label="Close master strip" onclick={()=>masterDialog?.close()}><X size={15}/></button>
    <Strip id="/lr" master/>
  </dialog>
  <dialog bind:this={layerDialog}>
    <div class="row"><h2>Custom layer</h2><button class="icon" aria-label="Close" onclick={()=>layerDialog?.close()}><X size={17}/></button></div>
    <p>Choose strips in display order. Layers are saved on this browser.</p>
    <input placeholder="Layer name" maxlength="24" aria-label="Layer name" bind:value={layerName}/>
    <div class="choices">
      {#each strips.filter(id=>id!=='/lr') as id}
        <button class={[{ enabled: layer.includes(id) }]} onclick={()=>layer=layer.includes(id)?layer.filter(v=>v!==id):[...layer,id]}>
          {#if layer.includes(id)}{layer.indexOf(id)+1}. {/if}{name(id)}
        </button>
      {/each}
    </div>
    <div class="row">
      {#if Object.hasOwn(ui.layers,layerName)}
        <button onclick={()=>{delete ui.layers[layerName];ui.bank='1–8';persist();layerDialog?.close()}}>Delete layer</button>
      {/if}
      <button class="primary" onclick={save}>Save layer</button>
    </div>
  </dialog>
{/if}

{#if ui.message}
  <button class={['toast', { fault: ui.fault }]} onclick={()=>ui.message=''}><Radio size={16}/>{ui.message}</button>
{/if}

<style>
  .guest{max-width:clamp(92px,15vw,184px);overflow:hidden;text-overflow:ellipsis;color:var(--cyan)}
  #pair-instructions{overflow-wrap:anywhere}
</style>
