<script lang="ts">
  import { clamp, seq, number, defined, q, freq, hz, signed, change, writable, ui } from './mixer.svelte'
  import Spectrum from './Spectrum.svelte'
  let {id,mini=false,band=$bindable(1),spectrum=false,tint='var(--cyan)'}:{
    id:string,mini?:boolean,band?:number,spectrum?:boolean,tint?:string
  } = $props()
  let graph:HTMLDivElement
  let drag = $state<{i:number,f:number,g:number}>()
  let active = $derived(Boolean(number(id+'/eq/on')))
  let bands = $derived(seq(id === '/lr' || id.startsWith('/bus/') ? 6 : 4).map(i => {
    const path = id+'/eq/'+i+'/'
    return {i, f:drag?.i===i ? drag.f : number(path+'f',(i-.5)/5),
      g:drag?.i===i ? drag.g : number(path+'g',.5),
      q:q(number(path+'q',.55)),type:number(path+'type',2),valid:defined(path+'f') && defined(path+'g')}
  }).filter(b => b.valid))
  const grid = [20,50,100,200,500,1000,2000,5000,10000,20000]
  const x = (n:number) => Math.log10(n/20)/3*100
  // Approximate response from the mixer's normalized settings, separate from measured RTA data.
  function response(point:number) {
    let dB = 0
    for (const b of bands) {
      const delta = 1000 ** (point-b.f)
      const gain = (b.g-.5)*30
      if (b.type===0) dB -= 10*Math.log10(1+delta**-4)
      else if (b.type===5) dB -= 10*Math.log10(1+delta**4)
      else if (b.type===1) dB += gain/(1+delta**4)
      else if (b.type===4) dB += gain/(1+delta**-4)
      else {
        const a = 10 ** (gain/40)
        const term = ((delta-1/delta)*b.q)**2
        dB += 10*Math.log10((term+a*a)/(term+1/(a*a)))
      }
    }
    return clamp(50 - dB/30*100,-50,150)
  }
  let curve = $derived(Array.from({length:mini?65:321},(_,i) => {
    const n = i / (mini?64:320)
    return (n*100).toFixed(2)+','+response(n).toFixed(2)
  }).join(' '))
  function move(e:PointerEvent,i:number) {
    if (!drag || drag.i!==i) return
    const rect = graph.getBoundingClientRect()
    drag.f = clamp((e.clientX-rect.x)/rect.width)
    drag.g = clamp(1-(e.clientY-rect.y)/rect.height)
  }
  function finish() {
    if (!drag) return
    const b = drag
    drag=undefined
    change([{path:id+'/eq/'+b.i+'/f',value:b.f},{path:id+'/eq/'+b.i+'/g',value:b.g}])
  }
</script>

<div class={['graph', { mini }]} bind:this={graph} style:--tint={active?tint:'#7a8896'}>
  {#if !mini && spectrum}<div class="spectrum"><Spectrum/></div>{/if}
  {#each grid as f}
    <span class="vertical" style:left={x(f)+'%'}>
      {#if !mini}<em>{f>=1000?f/1000+'k':f}</em>{/if}
    </span>
  {/each}
  {#each (mini?[0]:[-10,-5,0,5,10]) as db}
    <span class={['horizontal', { center: db===0 }]} style:bottom={50+db/30*100+'%'}>
      {#if !mini}<em>{db>0?'+'+db:db}</em>{/if}
    </span>
  {/each}
  <svg viewBox="0 0 100 100" preserveAspectRatio="none" aria-hidden="true">
    <polygon points={'0,50 '+curve+' 100,50'} fill="var(--tint)" opacity="0.22"/>
    <polyline points={curve} stroke="var(--tint)" vector-effect="non-scaling-stroke" fill="none" stroke-width={mini?1.5:2}/>
  </svg>
  {#if !mini}
    {#each bands as b}
      <button class={['point', { focus: band===b.i }]} style:left={b.f*100+'%'} style:bottom={b.g*100+'%'}
        aria-label={'EQ band '+b.i} title={hz(freq(b.f))+' · '+signed((b.g-.5)*30)+' dB'}
        onclick={() => band=b.i}
        onpointerdown={e => {
          band=b.i
          if (!writable()) return
          e.currentTarget.setPointerCapture(e.pointerId)
          drag={i:b.i,f:b.f,g:b.g}
        }}
        onpointermove={e => move(e,b.i)} onpointerup={finish} onpointercancel={() => drag=undefined}>
        {b.i}
      </button>
    {/each}
  {/if}
</div>
<style>
  .graph {position:relative;width:100%;height:100%;background:#0b0f13;box-shadow:0 0 0 1px #30353b;border-radius:4px;isolation:isolate}
  .mini{overflow:hidden;box-shadow:none;background:transparent}
  span,svg,.spectrum{position:absolute;inset:0;pointer-events:none}
  .spectrum{opacity:.42}
  svg{width:100%;height:100%}
  .vertical{border-left:1px solid #879eb628}
  .horizontal{border-bottom:1px solid #879eb628}
  .center{border-color:#879eb663}
  em{position:absolute;font:500 10px var(--mono);color:#909ead}
  .vertical em{bottom:-18px;transform:translateX(-50%)}
  .horizontal em{bottom:-6px;left:-26px}
  .point{position:absolute;min-height:0;width:24px;height:24px;transform:translate(-50%,50%);border-radius:50%;border:1.5px solid var(--tint);background:#131c20;color:var(--tint);padding:0;cursor:grab;touch-action:none;font-size:11px;z-index:1}
  .point.focus{background:var(--tint);color:#081415;box-shadow:0 0 0 5px #5fe9d028,0 0 10px #50d7bb5c;z-index:2}
  @media(max-width:650px){.vertical:nth-of-type(even) em{display:none}}
</style>
