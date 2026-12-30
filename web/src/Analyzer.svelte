<script lang="ts">
  import { ChartSpline, Maximize, Pause, Play } from '@lucide/svelte'
  import Control from './Control.svelte'
  import Param from './Param.svelte'
  import Spectrum from './Spectrum.svelte'
  import { mixer, sources,buses,effects,name,number,ui,channels } from './mixer.svelte'
  let container:HTMLElement
  let frozen=$state(false)
  let floor=$state(-84)
  let full=$state(false)
  const grid=[20,50,100,200,500,1000,2000,5000,10000,20000]
  const ids=[...sources,...buses,...effects,'/lr']
  let source=$derived(number('/-stat/rta/source',-1))
  const context=$derived([source,number('/-stat/rta/pos',-1),number('/-prefs/rta/det',-1),
    number('/-prefs/rta/decay',-1),floor,mixer.epoch,!!mixer.meters['4']?.length].join('/'))
  // A frozen trace must never appear under another source, detector or scale.
  $effect(()=>{ context; frozen=false })
  function history() {
    if (channels.includes(ids[source])) ui.selected=ids[source]
    ui.page='Insights'
  }
</script>
<section class={['card', { full }]} bind:this={container}>
  <div class="row">
    <div class="line"><h1>Analyzer</h1><button onclick={history}><ChartSpline size={15}/>View history</button></div>
    <div class="line">
      <Param path="/-stat/rta/source" label="RTA source" options={[...ids.map(name),'Monitor']}/>
      <Param path="/-stat/rta/pos" label="EQ tap" options={['Pre','Post']}/>
      <Param path="/-prefs/rta/det" label="Detector" options={['Peak','RMS']}/>
      <Control path="/-prefs/rta/decay" label="RTA decay" caption="Decay"/>
      <select aria-label="Noise floor" bind:value={floor}>
        {#each [-48,-60,-84,-96] as v}<option value={v}>{v} dB</option>{/each}
      </select>
      <button onclick={()=>frozen=!frozen}>{#if frozen}<Play size={14}/>Resume{:else}<Pause size={14}/>Freeze{/if}</button>
      <button class="icon" aria-label="Expand analyzer" onclick={()=>full=!full}><Maximize size={16}/></button>
    </div>
  </div>
  {#key context}
    <div class="plot">
      <Spectrum {floor} {frozen}/>
      {#each grid as f}
        <i style:left={Math.log10(f/20)/3*100+'%'}><span>{f>=1000?f/1000+'k':f}</span></i>
      {/each}
      {#each [0,.25,.5,.75,1] as ratio}
        <em style:top={ratio*100+'%'}><span>{Math.round(floor*ratio)}</span></em>
      {/each}
      {#if !mixer.meters['4']?.length}<strong>Waiting for spectrum data</strong>{/if}
    </div>
    <div class="plot waterfall"><Spectrum waterfall {floor} {frozen}/></div>
  {/key}
  <div class="row">
    <small>Shared analyzer · newest data at top · decay shown on the mixer’s normalized scale</small>
    <code>{mixer.meters['4']?.length??0} bands · dBFS</code>
  </div>
</section>
<style>
  section{flex:1}
  .full{position:fixed;inset:0;z-index:10;overflow:auto}
  .plot{position:relative;margin:0 12px 9px 28px;flex:1;min-height:180px;background:#0a1018}
  .plot.waterfall{margin-bottom:0;flex:.84}
  i,em{position:absolute;inset:0;border-left:1px solid #b3cde31e;pointer-events:none}
  em{border-top:1px solid #b3cde31e;border-left:0}
  span{position:absolute;font:500 10px var(--mono);color:#909ead;bottom:-18px;transform:translateX(-50%)}
  em span{bottom:auto;top:-6px;left:-25px;transform:none}
  strong{position:absolute;inset:0;display:grid;place-items:center}
  @media(max-width:650px){i:nth-of-type(even) span{display:none}}
</style>
