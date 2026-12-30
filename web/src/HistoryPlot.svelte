<script lang="ts">
  import { clamp,signed } from './mixer.svelte'

  let {values,seconds,baseline,peaks=[]}:{
    values:(number|null)[], seconds?:number, baseline?:number|null, peaks?:number[]
  }=$props()
  const floor=$derived(seconds?-60:-90)
  const height=(db:number)=>100*clamp(1-db/floor)
  const labels=$derived(seconds?['−'+seconds+' s','−'+seconds/2+' s','Now']:['1','25','50','75','100'])
</script>

<div class="plot" role="img" aria-label={seconds?'Input peaks by second in dBFS':'Median level per RTA band in dBFS'}>
  <div class="scale">{#each [0,floor/2,floor] as n}<span>{n}</span>{/each}</div>
  <div class={['values',{dense:!seconds}]}>
    {#each values as value,i}
      <div class={['slot',{missing:value===null}]}
        title={(seconds?'Second ':'Band ')+(i+1)+' · '+(value===null?'No data':signed(value)+' dBFS')}>
        {#if value!==null}
          <i class={{warn:seconds?value>=-3:peaks.includes(i)}} style:height={height(value)+'%'}></i>
        {/if}
      </div>
    {/each}
    {#if baseline!=null && baseline>=floor}
      <div class="prior" style:bottom={height(baseline)+'%'}></div>
    {/if}
  </div>
  <div class="axis">{#each labels as item}<span>{item}</span>{/each}</div>
</div>

<style>
  .plot {display:grid;grid-template-columns:24px minmax(0,1fr);gap:8px;
    font:500 11px var(--mono);color:var(--subtle);margin-block:4px 0}
  .scale,.axis {display:flex;justify-content:space-between}
  .scale {flex-direction:column;text-align:right;margin-block:-7px}
  .axis {grid-column:2}
  .values {position:relative;height:138px;display:flex;gap:clamp(1px,.27vw,5px);background:
    linear-gradient(#ffffff20 1px,transparent 1px) 0 0/100% 25%,#101419}
  .dense {gap:1px}
  .slot {flex:1;display:flex;align-items:end}
  i {width:100%;background:linear-gradient(#5be2ce,#267e87)}
  i.warn {background:linear-gradient(#ffd080,#ae6849)}
  .missing {background:repeating-linear-gradient(130deg,#393f45 0 1px,transparent 1px 5px)}
  .prior {position:absolute;inset-inline:0;border-bottom:1px dashed #e8ecf1;pointer-events:none}
  @media(max-width:500px){.values {height:112px}.dense {gap:0}}
</style>
