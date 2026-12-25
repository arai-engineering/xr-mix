<script lang="ts">
  import type { Snippet } from 'svelte'
  import { ChevronLeft, ChevronRight } from '@lucide/svelte'

  let {indices,field}:{indices:number[],field:Snippet<[index:number]>} = $props()
  const bands = $derived(indices.slice(0,-1))
  let strip:HTMLDivElement
  let width = $state(0)
  let left = $state(0)
  // Fit whole faders between the scale and the fixed master. Page buttons
  // let touch users move across bands without having to drag over a fader.
  const count = $derived(Math.min(bands.length,Math.max(1,Math.floor(width/48))))
  const start = $derived(width?Math.round(left*count/width):0)
  function page(direction:number) {
    strip.scrollLeft = (start+direction*count)*width/count
  }
</script>

<div class="legend">
  {#if count<bands.length}
    <button aria-label="Previous bands" aria-disabled={start===0} onclick={()=>page(-1)}><ChevronLeft size={18}/></button>
  {/if}
  <span>Frequency · Hz</span><span>Gain · dB</span>
  {#if count<bands.length}
    <button aria-label="Next bands" aria-disabled={start+count>=bands.length} onclick={()=>page(1)}><ChevronRight size={18}/></button>
  {/if}
</div>
<div class="equalizer">
  <div class="scale" aria-hidden="true"><span>+15</span><span>0</span><span>−15</span></div>
  <div class="bands" role="group" aria-label="Frequency bands in Hz" style:--count={count}
    bind:this={strip} bind:clientWidth={width} onscroll={()=>left=strip.scrollLeft}>
    {#each bands as index}
      {@render field(index)}
    {/each}
  </div>
  <div class="master">{@render field(indices[indices.length-1])}</div>
</div>

<style>
  .legend,.equalizer{display:flex;align-items:center}
  .legend{justify-content:space-between;font-size:12px;font-weight:580;gap:4px;margin-bottom:6px}
  button{height:44px;width:44px;background:#0f151c80;border-color:#fff3;color:var(--light)}
  button[aria-disabled=true]{opacity:.5;cursor:default}
  .equalizer{background:#0c101436;border-radius:5px;box-shadow:inset 0 1px 3px #0007}
  .bands{
    display:grid;grid-auto-flow:column;grid-auto-columns:calc(100% / var(--count));scroll-snap-type:x proximity;
    overflow-x:auto;min-width:0;flex:1;padding-block:8px;scrollbar-color:#879299 transparent
  }
  .scale{display:flex;flex-direction:column;justify-content:space-between;text-align:right;font:500 12px var(--mono);
    padding-inline:5px;height:176px;margin-bottom:16px}
  .master{flex:none;padding:8px;box-shadow:-1px 0 #ffffff36;background:#11141842}
  @container(max-width:720px){.scale{margin-bottom:30px}}
</style>
