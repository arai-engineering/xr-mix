<script lang="ts">
  import { onMount, untrack } from 'svelte'
  import { Activity, RotateCcw } from '@lucide/svelte'
  import { channels, clamp, mixer, name, number, pad, select, signed, ui } from './mixer.svelte'

  const duration = 15
  const floor = -60
  const silence = -90
  const weak = -36
  const nearClip = -3
  const imbalance = 6
  const percent = (db:number) => clamp(1-db/floor)*100
  const linked = (first:number) => number('/config/chlink/'+first+'-'+(first+1))===1
  let mode = $state<'live'|'running'|'held'|'interrupted'>('live')
  let remaining = $state(duration)
  let peaks = $state(channels.map(()=>-Infinity))
  let clips = $state(channels.map(()=>0))
  let available = $state(false)
  let deadline = 0
  let lastFrame = 0
  const max = $derived(Math.max(...peaks))
  const missing = $derived(peaks.filter(p=>p<=silence).length)
  const quiet = $derived(peaks.filter(p=>p>silence && p<weak).length)
  const hot = $derived(peaks.filter(p=>p>=nearClip).length)
  const bank = $derived(ui.online && mixer.connected ? mixer.meters['1'] : undefined)
  const uneven = $derived.by(()=>{
    const warnings:string[] = []
    for (let i=0;i<channels.length;i+=2) {
      const left = peaks[i], right = peaks[i+1]
      if (!linked(i+1) || Math.max(left,right)<=silence) continue
      const gap = Math.abs(left-right)
      const side = left<right?'L':'R'
      const pair = pad(i+1)+'–'+pad(i+2)
      if (Math.min(left,right)<=silence) warnings.push(pair+' · '+side+' missing')
      else if (gap>=imbalance) warnings.push(pair+' · '+side+' lower by '+gap.toFixed(1)+' dB')
    }
    return warnings
  })

  function reset(timed:boolean) {
    peaks.fill(-Infinity)
    clips.fill(0)
    mode = timed ? 'running' : 'live'
    remaining = duration
    deadline = performance.now() + duration*1000
  }

  function interrupt() {
    available = false
    if (mode!=='live') mode = 'interrupted'
    peaks.fill(-Infinity)
    clips.fill(0)
  }

  function tick(now:number) {
    if (available && now-lastFrame>1200) interrupt()
    if (mode==='running') {
      remaining = Math.max(0,Math.ceil((deadline-now)/1000))
      if (!remaining) mode = 'held'
    }
  }

  // Count each incoming frame once. Never turn a lost meter bank into silence.
  $effect(()=>{
    const frame = bank
    untrack(()=>{
      if (!frame || frame.length<channels.length || !channels.every((_,i)=>Number.isFinite(frame[i]))) {
        interrupt()
        return
      }
      const now = performance.now()
      tick(now)
      lastFrame = now
      available = true
      if (mode!=='running' && mode!=='live') return
      for (let i=0;i<channels.length;i++) {
        if (frame[i]>peaks[i]) peaks[i]=frame[i]
        if (frame[i]>=-0.1) clips[i]++
      }
    })
  })

  onMount(()=>{
    const timer = setInterval(()=>tick(performance.now()),200)
    return ()=>clearInterval(timer)
  })
</script>

<section class="card" aria-label="Soundcheck">
  <div class="row">
    <div class="line"><Activity size={18}/><h2>Gain staging</h2></div>
    <div class="line">
      <button class="primary" disabled={!available || mode==='running'} onclick={()=>reset(true)}>
        {mode==='running'?remaining+' s left':'Start '+duration+' s soundcheck'}
      </button>
      <button onclick={()=>reset(false)}><RotateCcw size={14}/>Reset</button>
    </div>
  </div>
  <p>Play the loudest section and keep Studio open. This read-only check tracks input peaks. The shaded band marks −18 to −12 dBFS. Reset returns to live tracking.</p>
  {#if mode==='held'}
    <div class="line">
      <button onclick={()=>ui.page='Insights'}>Review telemetry</button>
      <small>Opens the latest rolling window and clears this hold. The server keeps measuring.</small>
    </div>
  {/if}
  <div class="row">
    <strong role="status" class={{hot:!available || mode==='interrupted'}}>
      {#if mode==='interrupted'}Soundcheck interrupted. Restart with live meters.
      {:else if !available}Waiting for input meters
      {:else if mode==='held'}{duration} s complete · peaks held
      {:else if mode==='running'}Measuring input peaks
      {:else}Live peaks{/if}
    </strong>
    {#if Number.isFinite(max)}
      <small>{missing} with no signal · {quiet} weak · {hot} near clip</small>
      <code>Peak {signed(max)} dBFS</code>
    {/if}
  </div>
  {#if uneven.length}
    <div class="line hot">
      <strong>Check stereo peaks</strong>
      {#each uneven as warning}<code class="hot">{warning}</code>{/each}
    </div>
  {/if}
  <div class="levels">
    {#each channels as id,i}
      {const p = $derived(peaks[i])}
      {const first = i-i%2+1}
      <button class="channel" onclick={()=>select(id,'Config')}>
        <small>{pad(i+1)}{#if linked(first)}<span title={'Stereo pair '+first+'–'+(first+1)}>{i%2?'R':'L'}</span>{/if}</small>
        <b>{name(id)}</b>
        <span class="meter">
          <i style:width={available?percent(bank?.[i]??floor)+'%':'0%'}></i>
          {#if p>=floor}<em style:left={percent(p)+'%'}></em>{/if}
        </span>
        <code class={{hot:p>=nearClip, low:p<weak}} title={clips[i]+' meter frames at or above −0.1 dBFS'}>
          {#if !Number.isFinite(p)}—
          {:else if p<=silence}No signal
          {:else}{clips[i]?'CLIP ':p>=nearClip?'Hot ':p<weak?'Weak ':''}{signed(p)}{/if}
        </code>
      </button>
    {/each}
  </div>
  <small>Peak guide in dBFS · No signal ≤ −90 · Weak &lt; −36 · Near clip ≥ −3 · CLIP ≥ −0.1. Check linked pairs with a peak difference of {imbalance} dB or more.</small>
</section>

<style>
  strong{font-size:13px}
  .levels{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(410px,100%),1fr));gap:4px}
  .channel{display:grid;gap:7px;grid-template-columns:29px minmax(0,26%) 1fr 74px;background:#191e23;border-color:#31373c;text-align:left}
  .channel small{font:500 11px var(--mono)}
  .channel small span{color:var(--cyan);margin-left:3px}
  .channel b{overflow:hidden;text-overflow:ellipsis}
  .meter{height:9px;position:relative;background:linear-gradient(to right,#0e1216 70%,#254543 70% 80%,#0e1216 80%)}
  .meter i{height:100%;display:block;background:var(--cyan)}
  .meter em{position:absolute;background:white;width:2px;inset-block:0;transform:translateX(-1px)}
  code{text-align:right;font-size:11px}
  .hot{color:#ff8868}
  .low{color:#f8bf79}
  @media(max-width:780px){button{min-height:42px}.channel{padding-inline:7px}}
</style>
