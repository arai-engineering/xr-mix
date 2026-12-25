<script lang="ts">
  import {Play, Square, Circle, Pause, Usb, FastForward, Rewind, ChevronDown} from '@lucide/svelte'
  import { ui, mixer, name, number, defined, select, seq, pad, writable, set, signed, db, clamp, levels } from './mixer.svelte'
  import Param from './Param.svelte'
  import Control from './Control.svelte'
  import FxPanel from './FxPanel.svelte'
  import { effects } from './effects'
  import { finishes } from './fxDisplay'

  // Menu order is visual. Keep the original /fx/N/type value on every option.
  const categories = Object.entries(finishes).map(([family,{label}])=>({
    label,
    algorithms:effects.flatMap((fx,id)=>fx.family===family?[{id,name:fx.name}]:[])
  }))

  let slot = $state(1)
  const algorithm = (n:number) => number('/fx/'+n+'/type',-1)
  const type = $derived(algorithm(slot))
  const inserted = (n:number) => number('/fx/'+n+'/insert')===1
  const meters = $derived(levels('/rtn/'+slot))
  function choose(n:number, select:HTMLSelectElement) {
    const next = Number(select.value)
    select.value = String(algorithm(n))
    slot = n
    if (next!==algorithm(n)) set('/fx/'+n+'/type',next,'Replace FX '+n+' with '+effects[next].name+'? This resets the effect.')
  }
  const tape='/-stat/tape/'
  const tapeState=tape+'state'
  const modes=['Stopped','Playback paused','Playing','Record paused','Recording','Fast forward','Rewind']
  const actions=[
    {label:'Rewind',icon:Rewind,n:6},{label:'Stop',icon:Square,n:0},
    {label:'Play',icon:Play,n:2},{label:'Pause',icon:Pause,n:1},
    {label:'Fast forward',icon:FastForward,n:5},{label:'Record',icon:Circle,n:4}
  ]
  const mounted=$derived(Boolean(number('/-stat/usbmounted')))
  const current=$derived(number(tapeState,-1))
  const time=(seconds:number)=>[Math.floor(seconds/3600),Math.floor(seconds/60)%60,seconds%60].map(pad).join(':')
</script>

{#if ui.page==='USB'}
  <h1>USB recorder</h1>
  <section class="card">
    <div class="row"><div class="line"><Usb size={18}/>{mounted?'Drive mounted':'No USB drive'}</div><code>Stereo WAV</code></div>
    <div class="display">
      <h3>{modes[current]??'Unavailable'}</h3>
      <strong class={[{ red: current===4 }]}>{defined(tape+'etime')?time(number(tape+'etime')):'–:–:–'}</strong>
      <p>{mixer.values[tape+'file']||'No file selected'}</p>
      {#if defined(tape+'rtime')}
        {const remaining = $derived(number(tape+'rtime'))}
        <small>{remaining<0?'Dropouts '+(-remaining-1):time(remaining)+' remaining'}</small>
      {/if}
    </div>
    <div class="transport line">
      {#each actions as action}
        {const n = $derived(action.n===1 && current===4?3:action.n)}
        <button class={[{ danger: n===4, enabled: current===n && n!==4 }]}
          disabled={!writable() || !defined(tapeState) || (!mounted && n!==0)}
          onclick={()=>set(tapeState,n,action.label+' on the mixer USB drive?')}>
          <action.icon size={16}/>{action.label}
        </button>
      {/each}
    </div>
    <div class="grid">
      {#each ['Record L','Record R','Play L','Play R'] as title,i}
        {const v = $derived(mixer.meters['9']?.[i])}
        <div class="line">{title}<div class="gauge"><i style:width={clamp(1+(v??-90)/60)*100+'%'}></i></div><code>{v==null?'—':signed(v)} dB</code></div>
      {/each}
    </div>
    <p>Audio is recorded on the mixer’s flash drive. The network carries control and meter data.</p>
  </section>
{:else}
  <div class="row"><h1>Effects rack</h1><small>4 slots · {effects.length} algorithms</small></div>
  <div class="slots">
    {#each seq(4) as n}
      {const fx = $derived(effects[algorithm(n)])}
      <div class={['slot',{selected:n===slot}]} style:--accent={fx?finishes[fx.family].color:'#a1acb9'}>
        <button aria-pressed={n===slot} aria-label={'Edit FX '+n+' '+(fx?.name??'')} onclick={()=>slot=n}>
          <span><i></i>FX {pad(n)} · {inserted(n)?'Insert':'Send'}</span>
          <b>{fx?.name??'Waiting for mixer'}</b>
        </button>
        <div class="pick">
          <ChevronDown size={16}/>
          <select aria-label="Algorithm" title={'Change FX '+n+' algorithm'} value={algorithm(n)}
            disabled={!fx || !writable()} onchange={e=>choose(n,e.currentTarget)}>
            {#each categories as category}
              <optgroup label={category.label}>
                {#each category.algorithms as item}<option value={item.id}>{item.name}</option>{/each}
              </optgroup>
            {/each}
          </select>
        </div>
      </div>
    {/each}
  </div>
  {#if effects[type]}
    {#key slot+'-'+type}
      <FxPanel {slot} {type}/>
    {/key}
  {:else}
    <p>Waiting for the mixer to report its algorithm.</p>
  {/if}
  <section class="card route" aria-label="Effect routing">
    <div class="line"><h3>FX {pad(slot)}</h3>
      <Param label="Insert" path={'/fx/'+slot+'/insert'} warning="Change this effect’s routing mode?"/>
    </div>
    {#each ['/fxsend/'+slot,'/rtn/'+slot] as id,i}
      <div class="line">
        <Control label={name(id)+(i?' return':' send')+' level'} caption={i?'Return':'Send'} path={id+'/mix/fader'} format={v=>signed(db(v))+' dB'}/>
        <Param label={i?'Return on':'Send on'} path={id+'/mix/on'}/>
      </div>
    {/each}
    <div class="return">
      <small>Return · dBFS</small>
      {#each ['L','R'] as side,i}
        <div><code>{side}</code><div class="gauge"><i style:width={clamp(1+(meters[i]??-90)/60)*100+'%'}></i></div><code>{meters[i]==null?'—':signed(meters[i])}</code></div>
      {/each}
    </div>
    <button onclick={()=>select('/rtn/'+slot)}>Return EQ</button>
  </section>
{/if}
<style>
  .slots{display:grid;grid-template-columns:repeat(4,minmax(0,1fr));gap:8px}
  .slot{display:flex;align-items:stretch;border-radius:7px;background:#1a1e23;border:1px solid #34393e}
  .selected{background:color-mix(in srgb,var(--accent) 10%,#171a1f);border-color:color-mix(in srgb,var(--accent) 72%,#15191c)}
  .slot button{display:grid;grid-template-columns:1fr;justify-items:start;text-align:left;background:none;border:0;gap:6px;flex:1;padding:12px}
  .slot button:hover,.pick:hover{background:#ffffff08}
  .slot span{font:500 11px var(--mono);letter-spacing:.7px;text-transform:uppercase;display:flex;align-items:center;gap:7px;color:var(--accent)}
  .slot i{width:7px;height:7px;border-radius:50%;border:1px solid currentColor}
  .selected i{background:currentColor;box-shadow:0 0 7px currentColor}
  .slot b{font-size:14px;letter-spacing:-.25px;font-weight:600;white-space:normal;overflow-wrap:anywhere}
  .pick{display:grid;place-items:center;position:relative;overflow:hidden;width:44px;flex:none;border-left:1px solid #ffffff12;color:#b8c2c9}
  .pick:focus-within{outline:2px solid var(--cyan)}
  .pick select{position:absolute;inset:0;opacity:0;width:100%;height:100%;cursor:pointer;padding:0}
  .pick:has(:disabled){opacity:.42}
  .route{flex-direction:row;align-items:center;flex-wrap:wrap;justify-content:space-around;gap:12px 18px;padding:12px}
  .route .line{justify-content:center}
  .return{min-width:132px;display:grid;gap:4px}
  .return>div{display:flex;gap:6px;align-items:center}
  .return code:last-child{min-width:38px;font-size:10px;text-align:right}
  @media(max-width:940px){.slots{grid-template-columns:repeat(2,minmax(0,1fr))}}
  @media(max-width:580px){
    .slot button{padding:9px 7px}.slot b{font-size:12px}.slot span{font-size:10px;gap:4px}
    .route{gap:12px;justify-content:space-between}.route .line{gap:5px}.route .line:first-child{width:100%;justify-content:space-between}
  }
  .display{background:#0d1416;border:1px solid #3c464b;display:grid;place-items:center;gap:14px;padding:32px 10px;border-radius:6px;overflow-wrap:anywhere}
  strong{font:500 clamp(30px,6vw,80px) var(--mono);color:var(--cyan);text-shadow:0 0 15px #41eac73d}
  .red{color:#ff776c}
  .transport{justify-content:center;margin-block:8px}
  .transport button{min-height:44px}
  .gauge{background:#101415;height:10px;flex:1;mask:repeating-linear-gradient(90deg,black 0 4px,transparent 4px 5px)}
  .gauge i{display:block;background:var(--cyan);height:100%}
</style>
