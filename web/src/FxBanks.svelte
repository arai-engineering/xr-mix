<script lang="ts">
  import type { Snippet } from 'svelte'
  import FxEqualizer from './FxEqualizer.svelte'
  import type { PanelDesign } from './fxDesign'

  let {design,field}:{design:PanelDesign,field:Snippet<[index:number]>} = $props()
  const graphic = $derived(design.archetype==='eq-graphic')
  const multiband = $derived(design.archetype==='dynamics-multiband')
  const size = $derived(design.banks[0].sections.flatMap(s=>s.indices).length)
  const paired = $derived(design.mode==='dual' && size<=5)
  let width = $state(0)
  const tabbed = $derived(design.mode==='dual' && size>=8 && width<(multiband?1000:700))
  let selected = $state(0)
  function changeBank(e:KeyboardEvent) {
    if (!['ArrowLeft','ArrowRight','Home','End'].includes(e.key)) return
    e.preventDefault()
    selected = e.key==='Home'?0:e.key==='End'?1:1-selected
    const tab = e.currentTarget as HTMLButtonElement
    tab.parentElement?.querySelectorAll('button')[selected].focus()
  }
</script>

<div class={['banks',{paired,ms:design.mode==='mid-side'}]} bind:clientWidth={width}>
  {#if tabbed}
    <div role="tablist" aria-label="FX channel">
      {#each design.banks as bank,i}
        <button role="tab" aria-selected={selected===i} aria-controls={'fx-bank-'+i}
          tabindex={selected===i?0:-1} onclick={()=>selected=i} onkeydown={changeBank}>{bank.title}</button>
      {/each}
    </div>
  {/if}
  {#each design.banks as bank,i}
    <div class={['bank',{shared:bank.title==='Shared'}]} role={tabbed?'tabpanel':'group'}
      aria-label={bank.title} id={'fx-bank-'+i} hidden={tabbed && i!==selected}>
      {#if bank.title && !tabbed}<h3>{bank.title}</h3>{/if}
      {#if graphic}
        <FxEqualizer {field} indices={bank.sections[0].indices}/>
      {:else}
        <div class={['sections',{multiband}]}>
          {#each bank.sections as section}
            <div class={['section',section.kind]}
              role="group" aria-label={section.title} style:--count={section.indices.length}>
              <h4>{section.title}</h4>
              <div class="parameters">
                {#each section.indices as index}
                  {@render field(index)}
                {/each}
              </div>
            </div>
          {/each}
        </div>
      {/if}
    </div>
  {/each}
</div>

<style>
  .banks{display:grid;grid-template-columns:minmax(0,1fr);gap:14px}
  .bank{min-width:0}
  h3,h4{display:flex;align-items:center;margin:0;gap:10px;font-size:12px;line-height:1.35;letter-spacing:1.25px;text-transform:uppercase}
  h3{margin:0 0 7px;color:var(--light);font-weight:720}
  h3:after{content:'';flex:1;height:1px;background:currentColor;opacity:.38}
  h4{color:var(--ink);font-weight:650;justify-content:center;text-align:center;margin:0 0 9px}
  h4:before,h4:after{content:'';height:1px;flex:1;background:currentColor;opacity:.32}
  .sections{display:flex;flex-wrap:wrap;gap:10px}
  .section{
    min-width:0;flex:var(--count) 1 calc(var(--count) * 86px + 22px);
    padding:9px 10px 10px;border-radius:5px;
    background:linear-gradient(180deg,#07090c24,#1012140d);
    box-shadow:inset 0 1px 2px #0005,0 1px 0 #ffffff20
  }
  .parameters{display:flex;justify-content:space-evenly;flex-wrap:wrap;align-items:center;gap:12px 4px}
  .sections:has(.tap){display:grid;grid-template-columns:repeat(12,minmax(0,1fr))}
  .sections:has(.tap) .section{grid-column:span 6}
  .sections:has(.tap) .tap{grid-column:span 4}
  .sections:has(.tap:nth-child(4)) .tap{grid-column:span 3}
  /* Four equal groups stay balanced across two rows on the studio reverbs. */
  :global([data-archetype=reverb-studio]) .sections:has(:nth-child(4)) .section{flex-basis:44%}
  :global([data-archetype=delay-twin]) .sections{display:grid;grid-template-columns:repeat(2,minmax(0,1fr))}
  :global([data-archetype=delay-twin]) .section:is(:first-child,:last-child){grid-column:1/-1}
  @container(min-width:820px){
    :global([data-archetype=delay-twin]) .sections{grid-template-columns:2.1fr 1fr 1fr}
    :global([data-archetype=delay-twin]) .section:first-child{grid-column:auto}
  }
  @container(min-width:1250px){
    :global([data-archetype=delay-twin]) .sections{grid-template-columns:2.1fr 1fr 1fr 2fr}
    :global([data-archetype=delay-twin]) .section:last-child{grid-column:auto}
  }
  .strip{flex:1 1 17%;background:#0002}
  .strip .parameters{gap:6px}
  .multiband .section:not(.strip){flex-basis:100%}
  @container(min-width:700px) and (max-width:999px){
    .multiband .section:not(.strip):nth-child(-n+2){flex-basis:42%}
    .section{flex-basis:calc(var(--count) * 78px + 22px)}
    .section:has(:global(.selector)){flex-basis:calc(var(--count) * 88px + 22px)}
  }
  @container(min-width:1000px){
    .multiband .section:not(.strip){flex-basis:27%}
    .paired{grid-template-columns:repeat(2,minmax(0,1fr))}
  }
  @container(min-width:840px){
    .ms{grid-template-columns:120px minmax(0,1fr)}
    .ms .shared{grid-row:span 2}
    .banks:not(.ms):has(.shared){grid-template-columns:minmax(0,1fr) 160px}
  }
  @container(max-width:620px){
    .section,.strip,:global([data-archetype=reverb-studio]) .sections:has(:nth-child(4)) .section{flex-basis:100%}
    .strip .parameters{display:grid;grid-template-columns:repeat(3,minmax(0,1fr))}
    .section{padding-inline:7px}
    .sections:has(.tap) .tap,.sections:has(.tap) .section{grid-column:span 12}
    .sections:has(.tap:nth-child(4)) .tap{grid-column:span 6}
    .sections:has(.tap:nth-child(4)) .tap .parameters{display:grid;grid-auto-rows:1fr}
    .banks{gap:12px}
  }
  [role=tablist]{display:flex;gap:4px;padding:4px;background:#0e121680;border-radius:7px}
  [role=tab]{flex:1;min-height:44px;background:transparent;border-color:transparent}
  [aria-selected=true]{color:var(--cyan);border-color:#5be2ce80;background:#153b39}
</style>
