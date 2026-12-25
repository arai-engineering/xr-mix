<script lang="ts">
  import { tick } from 'svelte'
  import { Timer } from '@lucide/svelte'
  import { mixer, ui, command, number, pad, writable } from './mixer.svelte'
  import { effects, type FxParam } from './effects'
  import { display, finishes, normalized, physical } from './fxDisplay'
  import { designs } from './fxDesign'
  import FxBanks from './FxBanks.svelte'
  import Control from './Control.svelte'

  let {slot,type}:{slot:number,type:number} = $props()
  const effect = $derived(effects[type])
  const finish = $derived(finishes[effect.family])
  const design = $derived(designs[type])
  const graphic = $derived(design.archetype==='eq-graphic')
  const mode = {single:'Single bank', stereo:'Stereo', dual:'Dual mono', 'mid-side':'Mid / Side'}
  const status = $derived(!ui.online || !(mixer.demo || mixer.connected) ? 'Offline'
    : ui.locked ? 'Locked' : !writable() ? 'Read only' : mixer.demo ? 'Demo' : 'Connected')
  const controls = $derived(effect.params.map((p,index)=>({
    ...p, path:'/fx/'+slot+'/par/'+pad(index+1)
  })))
  type Field = FxParam & {path:string}
  const phase = $derived(design.archetype==='modulation-phase-pan' && controls.find(p=>p.label==='Phase'))
  const ints = $derived(mixer.fxIntegers && new Set(mixer.fxIntegers))
  // Older FX tables disagree on the control layout of these two processors.
  const layoutMismatch = $derived((type===42 || type===48) && Array.from(
    {length:64-controls.length},(_,i)=>'/fx/'+slot+'/par/'+pad(controls.length+i+1)
  ).some(path=>mixer.values[path]!=null))
  function available(p:Field) {
    if (layoutMismatch) return false
    const n = number(p.path,NaN)
    return ints!=null && (p.options
      ? ints.has(p.path) && Number.isInteger(n) && n>=0 && n<p.options.length
      : !ints.has(p.path) && n>=0 && n<=1)
  }
  const missing = $derived(controls.filter(p=>!available(p)).length)
  const label = (p:Field) => 'FX '+slot+' '+p.label
  function format(p:Field,value:number) {
    const signed = design.archetype==='pitch-harmonizer' && (p.min??0)<0 && !p.unit
    return (signed && physical(p,value)>0?'+':'')+display(p,value)
  }
  const read = (p:Field) => available(p)?format(p,number(p.path)):'—'
  const onOff = (p:Field) => p.options?.length===2 && p.options[0]==='Off' && p.options[1]==='On'

  function write(p:Field,value:number) {
    if (!writable() || !available(p) || number('/fx/'+slot+'/type')!==type) return
    return command({action:'set',fxType:type,changes:[{path:p.path,value}]})
  }

  let previousTap = $state(0)
  function tap() {
    const now = performance.now()
    const ms = Math.round(now-previousTap)
    const time = controls[1]
    if (previousTap && ms>=100 && ms<=3000) write(time,normalized(time,ms))
    previousTap = now
  }

  let editor: HTMLDialogElement
  let field = $state<Field>()
  let target = $state<number>()
  let original = $state(0)
  const valid = $derived(field && available(field) && number(field.path)===original && writable()
    && target!=null && Number.isFinite(target) && target>=(field.min??0) && target<=(field.max??100))
  async function edit(p:Field) {
    field=p
    original=number(p.path)
    target=Number(physical(p,original).toFixed(5))
    await tick()
    editor.showModal()
    editor.querySelector('input')?.select()
  }
  function apply() {
    if (!valid || !field || target==null) return
    write(field,normalized(field,target))
    editor.close()
  }
</script>

<section class={['panel',design.material]} data-archetype={design.archetype} data-mode={design.mode}
  style:--accent={finish.color} aria-label={effect.name+' controls'}>
  <div class="face">
    <div class="legend">
      <div class="identity">
        <b>FX {pad(slot)}</b><span>{design.category}</span><span>{mode[design.mode]}</span><span>{status}</span>
      </div>
      <h2>{effect.name}</h2>
    </div>
    {#if type===10}
      <button class="tap" disabled={!writable() || !available(controls[1])} onclick={tap}
        title="Tap twice at the desired delay interval"><Timer size={17}/> Tap tempo</button>
    {/if}
    {#if design.readouts.length}
      <div class="readouts" aria-hidden="true">
        {#if phase && available(phase)}
          <div class="phase">
            <small>Phase diagram</small>
            <svg viewBox="0 0 64 30">
              <path d="M5 28A27 27 0 0 1 59 28" stroke-dasharray="2 3"/>
              <path d="M5 28H32" opacity=".6"/>
              <path d="M5 28H32" transform={'rotate('+physical(phase,number(phase.path))+' 32 28)'}/>
            </svg>
          </div>
        {/if}
        {#each design.readouts as index}
          {const p = $derived(controls[index])}
          <div><small>{p.label}</small><strong>{read(p)}</strong></div>
        {/each}
      </div>
    {/if}
  </div>
  {#if layoutMismatch}<p class="warning">Unrecognized parameter layout. Editing disabled.</p>
  {:else if missing}<p class="warning">{missing} unavailable · waiting for compatible mixer values</p>{/if}

  <FxBanks {design}>
    {#snippet field(index:number)}
      {const p = $derived(controls[index])}
      <div data-param={index} class={['field',{featured:design.featured.includes(index),selector:p.options && !onOff(p)}]}>
        {#if onOff(p)}
          <button class="switch" aria-label={label(p)} aria-pressed={available(p) && number(p.path)===1}
            disabled={!writable() || !available(p)} onclick={()=>write(p,number(p.path)?0:1)}>
            <span>{p.label}</span><i></i><b>{read(p)}</b>
          </button>
        {:else if p.options}
          <label class="choice">
            <span>{p.label}</span>
            <select aria-label={label(p)} disabled={!writable() || !available(p)}
              value={available(p)?number(p.path):-1}
              onchange={e=>{
                const next=Number(e.currentTarget.value)
                e.currentTarget.value=String(number(p.path))
                write(p,next)
              }}>
              {#if !available(p)}<option value="-1">—</option>{/if}
              {#each p.options as option,i}<option value={i}>{option}</option>{/each}
            </select>
            <span class="positions" aria-hidden="true">
              {#each p.options as _,i}
                <i class={{chosen:available(p) && number(p.path)===i}}></i>
              {/each}
            </span>
          </label>
        {:else}
          <Control label={label(p)} caption={graphic?p.label.replace(/ [AB]$/,''):p.label} path={p.path} tint="var(--light)"
            kind={graphic?'band':'knob'} steps={p.steps} unavailable={!available(p)}
            fxOrigin={(p.min??0)<0 && (p.max??0)>0?normalized(p,0):0}
            format={v=>format(p,v)} write={v=>write(p,v)} onedit={()=>edit(p)}/>
        {/if}
      </div>
    {/snippet}
  </FxBanks>
  <div class="notes">
    <span>Drag vertically or use arrow keys. Select a value for precise entry.</span>
  </div>
</section>
<dialog bind:this={editor}>
  {#if field}
    <form class="stack" onsubmit={e=>{e.preventDefault();apply()}}>
      <h3>FX {pad(slot)} · {effect.name}</h3>
      <h2>{field.label}</h2>
      <label class="line">Value {field.unit??'%'}
        <input type="number" step="any" min={field.min??0} max={field.max??100} required bind:value={target}/>
      </label>
      <p>{display(field,0)} to {display(field,1)}{field.steps?' · '+field.steps+' steps':''}</p>
      {#if number(field.path)!==original}<p>Value changed. Reopen this control to review it.</p>
      {:else if valid && target!=null}<code>Set to {format(field,normalized(field,target))}</code>{/if}
      <div class="row"><button type="button" onclick={()=>editor.close()}>Cancel</button>
        <button class="primary" type="submit" disabled={!valid}>Apply</button></div>
    </form>
  {/if}
</dialog>

<style>
  .panel{
    --metal:#353c43;--ink:#f2f3f5;--light:var(--accent);--size:84px;
    flex:none;container-type:inline-size;position:relative;
    color:var(--ink);border:1px solid #060809;border-radius:8px;
    padding:clamp(16px,1.5vw,25px) clamp(17px,2vw,34px) 15px;
    background:
      repeating-linear-gradient(#ffffff04 0 1px,#00000008 1px 2px,transparent 2px 4px),
      linear-gradient(116deg,#ffffff0a,transparent 37%,#0002 70%,#ffffff04),
      linear-gradient(var(--metal),color-mix(in srgb,var(--metal) 78%,#080b0f));
    box-shadow:inset 0 1px 0 #ffffff46,inset 0 -2px 0 #0009,0 4px 10px #0005
  }
  .slate{--metal:#384455}
  .plum{--metal:#433c4e}
  .olive{--metal:#3b4139;--light:#e2e8a9}
  .warm,.nickel,.enamel{--ink:#f7ecd9;--light:#ffd18a;--metal:#40372d}
  .nickel{--metal:#47453f}
  .enamel{--metal:#42322d;--light:#ffbd89}
  .blue{--metal:#30495f;--light:#adddfa}
  .black{--metal:#292d33}
  .panel:before,.panel:after{
    content:'';position:absolute;top:11px;bottom:11px;width:10px;pointer-events:none;
    background:radial-gradient(circle,#111319 20%,#54575b 25%,#252627 50%,#08090b 57%,transparent 69%) top/10px 10px no-repeat,
      radial-gradient(circle,#111319 20%,#54575b 25%,#252627 50%,#08090b 57%,transparent 69%) bottom/10px 10px no-repeat;
    filter:drop-shadow(0 1px 0 #fff4)
  }
  .panel:before{left:7px}.panel:after{right:7px}
  .face,.identity,.readouts{display:flex;align-items:center}
  .face{gap:18px;flex-wrap:wrap;margin:0 3px 17px}
  .legend{min-width:0;margin-right:auto}
  .identity{gap:6px 12px;flex-wrap:wrap;font:500 12px var(--mono);letter-spacing:.8px;text-transform:uppercase}
  .identity b{background:var(--light);color:#14181b;padding:2px 7px;border-radius:2px;font-weight:500;position:relative;margin-right:20px}
  .identity b:after{content:'';position:absolute;top:0;bottom:0;left:calc(100% + 6px);width:15px;transform:skewX(-20deg);
    background:repeating-linear-gradient(90deg,var(--light) 0 3px,transparent 3px 6px)}
  .identity span+span{border-left:1px solid #ffffff50;padding-left:12px}
  .legend h2{font-size:clamp(24px,3cqw,35px);font-weight:690;letter-spacing:-.035em;margin-top:5px;text-shadow:0 1px 1px #0008}
  .readouts{
    background:linear-gradient(170deg,#152225 8%,#10181b 51%,#0b1417 52%);color:var(--light);
    border:2px solid #101215;box-shadow:0 1px 1px #ffffff42,inset 0 2px 7px #000c;align-self:stretch;
    border-radius:6px;padding:8px 0
  }
  .warm .readouts,.enamel .readouts,.nickel .readouts{background:linear-gradient(170deg,#302619,#181410 58%)}
  .readouts div{display:grid;min-width:136px;padding:0 20px;gap:3px}
  .readouts div+div{border-left:1px solid #ffffff38}
  .readouts small{font-size:12px;letter-spacing:.65px;font-weight:560;text-transform:uppercase;color:var(--light)}
  .readouts strong{font:500 24px/1.2 var(--mono);text-shadow:0 0 12px color-mix(in srgb,var(--light) 38%,transparent)}
  .phase svg{width:64px;height:29px;fill:none;stroke:currentColor;stroke-width:2}
  .tap{color:var(--light);background:#241e19;border-color:#96704b;min-height:44px;box-shadow:0 2px 2px #0007}
  .warning{background:#211b16;color:#ffcb84;margin-bottom:12px;padding:8px 12px;border-radius:4px}
  .field{flex:1 1 80px;min-width:0;max-width:100%;text-align:center}
  .field.featured{
    flex-basis:88px;
    --cap-face:radial-gradient(ellipse at 38% 18%,#fffef3,#e5e2d6 45%,#adaea9 85%);
    --pointer:#222429
  }
  .warm .featured,.enamel .featured,.nickel .featured{
    --cap-face:radial-gradient(ellipse at 40% 24%,#fff7dd,#dfca9e 58%,#a69068 88%);--pointer:#30291c
  }
  .blue .featured,.plum .featured{
    --cap-face:conic-gradient(#a7adb7,#f3f7fc,#9ca0a6,#d5dee9,#a7adb7)
  }
  .panel :global(.control){--knob-size:66px;gap:5px}
  .featured :global(.control){--knob-size:var(--size)}
  .field:not(.featured) :global(.control:not(.band) .surface){margin-block:calc((var(--size) - 66px) / 2)}
  .field :global(.caption),.switch span,.choice span{font-size:12px;font-weight:580;line-height:1.3;color:var(--ink)}
  .field :global(.exact){
    min-width:64px;min-height:30px;font:500 13px var(--mono);color:var(--light);padding:3px 6px;
    background:#101416db;border:1px solid #121518;box-shadow:inset 0 2px 3px #0007,0 1px #ffffff30
  }
  .field :global(.exact:hover:not(:disabled)){color:var(--cyan);border-color:var(--cyan)}
  .field :global(.unavailable .band-track i){display:none}
  .field :global(.unavailable),.field :global(button:disabled),.choice select:disabled{opacity:.78}
  .selector{flex-basis:max-content;min-width:min(100%,94px)}
  .choice{display:grid;gap:10px;justify-items:center;width:fit-content;max-width:100%;margin:auto}
  .choice .positions{display:flex;gap:3px;width:90%}
  .positions i{flex:1;height:3px;background:#ffffff42;border-radius:1px}
  .positions i.chosen{background:var(--light)}
  .choice select{
    max-width:100%;min-width:min(100%,80px);min-height:44px;
    color:var(--light);font:500 13px var(--mono);border-color:#0b0c0d;
    box-shadow:inset 0 1px 4px #000b,0 1px #ffffff38
  }
  .switch{
    flex-direction:column;gap:11px;border:0;background:transparent;
    padding:6px 3px;white-space:normal;min-width:68px;max-width:100%;color:var(--ink)
  }
  .switch i{
    display:block;width:48px;height:30px;border-radius:4px;padding:4px;
    background:linear-gradient(#0d1012,#24272a);border:1px solid #080a0b;
    box-shadow:0 1px #ffffff3d,inset 0 2px 5px #000d
  }
  .switch i:before{
    content:'';display:block;width:18px;height:20px;border-radius:2px;
    background:linear-gradient(90deg,#686a6b,#e0ded1 17%,#fffef3 31%,#b1b2ac 40%,#626260 94%);
    box-shadow:0 1px 3px #000b
  }
  .switch b{font:500 13px var(--mono);letter-spacing:1px;text-transform:uppercase}
  .switch[aria-pressed=true] b{color:var(--cyan)}
  .switch[aria-pressed=true] i:before{transform:translateX(20px)}
  .switch[aria-pressed=true] i{background:#236c64}
  .switch:hover:not(:disabled){background:#ffffff0b}
  .notes{font-size:12px;margin:14px 3px 0;line-height:1.5}
  [data-archetype=eq-graphic] .field{scroll-snap-align:start}
  [data-archetype=eq-graphic] :global(.band .surface){width:calc(100% - 3px)}
  [data-archetype=eq-graphic] :global(.band){gap:4px}
  [data-archetype=eq-graphic] :global(.band-track i){width:33px;height:22px}
  [data-archetype=eq-graphic] :global(.band .exact){min-width:44px;padding-inline:1px;font-size:12px}
  [data-archetype=modulation-dimension] .switch i{display:none}
  [data-archetype=modulation-dimension] .switch{
    padding:14px 8px;min-width:76px;background:linear-gradient(#454e58,#252a32);box-shadow:0 3px 0 #0c0e11,0 0 0 1px #15181b,inset 0 1px #fff4
  }
  [data-archetype=modulation-dimension] .switch[aria-pressed=true]{background:#153633;box-shadow:inset 0 2px 4px #0009,0 0 0 1px var(--cyan)}
  [data-archetype=reverb-vintage] .switch i{height:48px;width:28px}
  [data-archetype=reverb-vintage] .switch i:before{height:19px;border-radius:5px}
  [data-archetype=reverb-vintage] .switch[aria-pressed=false] i:before{transform:translateY(19px)}
  [data-archetype=reverb-vintage] .switch[aria-pressed=true] i:before{transform:none}
  [data-archetype=modulation-rotary] .selector{
    padding:15px 3px;border-radius:5px;background:radial-gradient(#0009 1px,transparent 1.6px) 0 0/5px 5px
  }
  [data-archetype=modulation-rotary] select{color:var(--cyan);font-size:16px}
  [data-archetype=enhance-contour] .featured{
    --cap-face:radial-gradient(circle,#292c2c 46%,#776b57 48%,#232325 53%,#121212);
    --pointer:var(--light)
  }
  [data-archetype=dynamics-multiband] .field{flex-basis:100px}
  [data-archetype=dynamics-multiband] .selector{flex-basis:max-content}
  @container(max-width:860px){
    .field:not(.selector){flex-basis:74px}
    .field{--size:74px}
    .field :global(.exact){font-size:12px;padding-inline:4px}
  }
  @container(max-width:720px){
    .face{gap:12px}
    .readouts{flex:1 1 100%;flex-wrap:nowrap}
    .readouts div{min-width:0;flex:1;padding:0 12px}
    .readouts strong{font-size:21px}
    .identity{font-size:11px;gap:6px 8px;letter-spacing:.35px}
    .identity span+span{padding-left:8px}
    .field :global(.exact){min-height:44px}
    .field :global(.control){--knob-size:60px}
    .featured :global(.control){--knob-size:74px}
    .field:not(.featured) :global(.control:not(.band) .surface){margin-block:7px}
    .field :global(.band .surface){margin-block:12px}
  }
  @container(max-width:465px){
    .face{margin-top:5px;gap:8px}
    .face:has(.tap) .readouts{flex:1 1 176px}
    .tap{padding-inline:6px;min-height:54px}
    .readouts small{font-size:11px}
    .readouts strong{font-size:18px}
    .readouts div{padding:0 9px}
    .readouts:has(.phase) small{letter-spacing:0}
    .face{margin-inline:0}
    .legend{flex-basis:100%}
    .field:not(.selector){flex-basis:72px}
    .field.featured{flex-basis:74px}
    .tap+.readouts strong{font-size:16px}
  }
  @container(max-width:325px){
    .field:not(.selector):nth-last-child(4):first-child,.field:not(.selector):nth-child(2):nth-last-child(3){flex-basis:40%}
  }
  @media(pointer:coarse){.field :global(.exact){min-height:44px}}
  @media(prefers-reduced-motion:reduce){.panel :global(button){transition:none}}
</style>
