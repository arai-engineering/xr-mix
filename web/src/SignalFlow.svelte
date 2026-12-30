<script lang="ts">
  import { ArrowRight } from '@lucide/svelte'
  import { buses, channels, db, effects, label, mixer, name, number, pad, returns, seq, signed, sources, ui } from './mixer.svelte'

  let {taps}:{taps:string[]}=$props()
  let selected=$state(sources.includes(ui.selected)?ui.selected:channels[0])
  const sendTaps=['Input','Pre EQ','Post EQ','Pre fader','Post fader','Subgroup']
  const patched=$derived(number(selected+'/config/insrc',-1))
  const alternate=$derived(number(selected+'/preamp/rtnsw',-1))
  const sockets=$derived(['aux','usb','main'].flatMap(group=>
    seq(group==='aux'?4:2).map(i=>{
      const path='/routing/'+group+'/'+pad(i)
      const src=number(path+'/src',-1)
      return {
        label:(group==='aux'?'AUX':group==='usb'?'USB':'Main')+' '+i,
        source:group==='main' && src>=0 ? 36+src:src,
        tap:group==='main'?null:taps[number(path+'/pos',-1)]??'Tap unknown'
      }
    })
  ))
  const unresolved=$derived(sockets.filter(s=>s.source<0).map(s=>s.label))
  const direct=$derived(channels.includes(selected)?[channels.indexOf(selected)]:
    [16+2*returns.indexOf(selected),17+2*returns.indexOf(selected)])

  function status(path:string,yes:string,no:string) {
    return [no,yes][number(path,-1)]??'Unknown'
  }
  function groups(kind:'mute'|'dca'){
    const mask=number(selected+'/grp/'+kind,-1)
    if(mask<0) return 'Unknown'
    return seq(4).filter(i=>mask&(1<<(i-1))).map(i=>kind==='dca'?
      name('/dca/'+i)+' ('+status('/dca/'+i+'/on','on','off')+')':
      i+' ('+status('/config/mute/'+i,'muted','open')+')').join(', ') || 'None'
  }
  const routes=$derived([...buses,...effects].map((id,i)=>{
    const prefix=selected+'/mix/'+pad(i+1)
    const tap=number(prefix+'/tap',-1)
    const level=number(prefix+'/level',-1)
    // An unreported tap might be a subgroup. A stored send level cannot establish assignment.
    const assignment=tap<0?'Unknown':tap===5?status(prefix+'/grpon','Assigned','Off'):
      level<0?'Unknown':level===0?'Off':signed(db(level))+' dB'
    return {id,tap:sendTaps[tap]??'Tap unknown',assignment,index:26+i}
  }))
</script>

<section class="card" aria-label="Signal flow">
  <div class="row">
    <h2>Signal flow</h2>
    <select aria-label="Trace source" bind:value={selected}>
      {#each sources as id}<option value={id}>{label(id)} · {name(id)}</option>{/each}
    </select>
  </div>
  {#if !mixer.connected || !ui.online}
    <p role="status">Waiting for the current routing to synchronize.</p>
  {:else}
    <div class="source">
      {#if channels.includes(selected)}
        <div><h3>Input patch</h3>{patched<0?'Unknown':'Input '+pad(patched+1)}
          <small>Return switch · {['Off','On'][alternate]??'Unknown'}</small>
        </div>
        <ArrowRight size={16}/>
      {/if}
      <div><h3>{label(selected)}</h3>{name(selected)} <small>Switch · {status(selected+'/mix/on','On','Muted')}</small></div>
      <div><h3>DCA</h3>{groups('dca')}</div>
      <div><h3>Mute groups</h3>{groups('mute')}</div>
    </div>
    <p>These are configured paths. Switches, master levels and groups can change what you hear. A cable or live signal cannot be confirmed here.</p>
    {#if unresolved.length}<p class="unknown">Unknown output sources · {unresolved.join(', ')}</p>{/if}
    <div class="branches">
      {#if sockets.some(s=>direct.includes(s.source))}
        <div class="route">
          <div><strong>Direct patch</strong><small>By source</small></div>
          <ArrowRight size={15}/>
          <div>{name(selected)}<small>{label(selected)}</small></div>
          <ArrowRight size={15}/>
          <div class="ends">{@render outputs(direct)}</div>
        </div>
      {/if}
      {const main=$derived(status(selected+'/mix/lr','Assigned','Off'))}
      <div class={['route',{active:main==='Assigned'}]}>
        <div><strong>Main send</strong><small class={{unknown:main==='Unknown'}}>{main}</small></div>
        <ArrowRight size={15}/>
        <div>{name('/lr')}<small>Main LR · {status('/lr/mix/on','On','Muted')}</small></div>
        <ArrowRight size={15}/>
        <div class="ends">{@render outputs([36,37])}</div>
      </div>
      {#each routes as route (route.id)}
        <div class={['route',{active:!['Off','Unknown'].includes(route.assignment)}]}>
          <div><strong>{route.tap}</strong><small class={{unknown:route.assignment==='Unknown'}}>{route.assignment}</small></div>
          <ArrowRight size={15}/>
          <div>{name(route.id)}<small>{label(route.id)} · {status(route.id+'/mix/on','On','Muted')}</small></div>
          <ArrowRight size={15}/>
          <div class="ends">
            {@render outputs([route.index])}
            {#if buses.includes(route.id)}
              <small>Main LR · {status(route.id+'/mix/lr','Assigned','Off')}</small>
            {:else}
              <small>FX {route.index-31} · Insert {status('/fx/'+(route.index-31)+'/insert','on','off')}</small>
            {/if}
          </div>
        </div>
      {/each}
    </div>
    <small>Each row shows a tap, its destination and the output patch. Patches are visible even when the send is off. Select a return to trace its own sends.</small>
  {/if}
</section>

{#snippet outputs(indices:number[])}
  {#each sockets.filter(o=>indices.includes(o.source)) as socket}
    <span>{socket.label}{socket.source>=36?(socket.source===36?' · L':' · R'):''}
      {#if socket.tap}<small class={{unknown:socket.tap==='Tap unknown'}}>{socket.tap}</small>{/if}
    </span>
  {:else}<small>{unresolved.length?'Patch incomplete':'No direct output'}</small>{/each}
{/snippet}

<style>
  .source,.route {display:flex;align-items:center;gap:14px;font-size:13px;overflow-wrap:anywhere}
  .source {flex-wrap:wrap;background:#12161a;border-radius:6px;padding:12px 16px}
  .source>div {flex:1 1 112px}
  .source :global(svg),.active :global(svg) {color:var(--cyan)}
  h3 {margin-bottom:6px}
  .branches {display:grid;grid-template-columns:repeat(auto-fit,minmax(min(465px,100%),1fr));gap:7px}
  .route {display:grid;grid-template-columns:1fr 15px 1.15fr 15px 1.3fr;gap:8px;
    padding:11px 12px;border-left:3px solid #59616b;border-radius:4px;background:#15191e}
  .active {border-left-color:var(--cyan)}
  .route :global(svg) {width:15px}
  .route:not(.active) :global(svg) {color:var(--subtle)}
  strong {font-weight:550}
  .source small,.route small {display:block;margin-top:3px;font-size:11px}
  .ends {display:flex;flex-wrap:wrap;gap:4px 12px;align-items:center}
  .unknown {color:#ffd080}
  @media(max-width:600px){
    .route {font-size:12px;gap:4px;padding:10px 7px}
    .source {gap:10px;padding:10px}
  }
</style>
