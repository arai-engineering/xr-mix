<script lang="ts">
  let {value, steps, origin, unavailable}:{
    value:number, steps?:number, origin:number, unavailable:boolean
  } = $props()
  // Keep the index marks on the actual detents for short scales such as Fair Time.
  const detents = $derived(steps && steps<=13 ? steps-1 : 0)
  const divisions = $derived(detents || 24)
  const position = $derived(steps ? Math.round(value*(steps-1))/(steps-1) : value)
  const arc = 'M20.3 79.7 A42 42 0 1 1 79.7 79.7'
</script>

<svg viewBox="0 0 100 100" aria-hidden="true">
  {#each Array(divisions+1) as _,i}
    {const major = $derived(detents || i%4===0)}
    <path d={major?'M50 1V9':'M50 2V6'} transform={'rotate('+(i/divisions*270-135)+' 50 50)'}
      stroke="currentColor" opacity={major?1:.64} stroke-width={major?2.3:1.4}/>
  {/each}
  {#if origin>0 && origin<1}
    <path d="M47 0H53L50 10Z" fill="var(--tint)" transform={'rotate('+(origin*270-135)+' 50 50)'}/>
  {/if}
  <path d={arc} stroke="#080b0ec9" stroke-width="4"/>
  {#if !unavailable}
    <path d={arc} pathLength="100" stroke="var(--tint)" stroke-width="3.3"
      stroke-dasharray={Math.abs(position-origin)*100+' 110'} stroke-dashoffset={-100*Math.min(position,origin)}/>
  {/if}
</svg>
<div class="cap" aria-hidden="true">
  {#if !unavailable}
    <i style:transform={'rotate('+(position*270-135)+'deg)'}></i>
  {/if}
</div>

<style>
  svg{display:block;width:100%;height:100%;fill:none}
  .cap{
    position:absolute;inset:14%;border-radius:50%;
    background:linear-gradient(150deg,#ffffff33,transparent 52%,#0007),
      repeating-conic-gradient(#101115 0 2deg,#414245 3deg 5deg,#1d1e20 6deg);
    box-shadow:inset 0 1px 1px #fff5,inset 0 -2px 3px #000b,0 0 0 1px #090b0e,0 3px 4px #000c,0 6px 9px #0006
  }
  .cap:before{
    content:'';position:absolute;inset:9%;border-radius:inherit;
    background:var(--cap-face,linear-gradient(150deg,#555a60,#313439 50%,#202125));
    box-shadow:inset 0 1px 1px #fffa,inset 0 -1px 2px #0009,0 0 0 1px #0009,0 2px 3px #0009
  }
  i{position:absolute;inset:0;border-radius:inherit}
  i:before{
    content:'';position:absolute;inset:3% 46% 58%;border-radius:1px;
    background:var(--pointer,#faf6e9);box-shadow:0 0 0 1px #0003,0 1px 1px #0005
  }
</style>
