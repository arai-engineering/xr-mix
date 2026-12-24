<script lang="ts">
  import { tick } from 'svelte'
  import { Timer } from '@lucide/svelte'
  import { mixer, command, number, pad, writable } from './mixer.svelte'
  import { effects, type FxParam } from './effects'
  import { display, finishes, normalized, physical } from './fxDisplay'
  import Control from './Control.svelte'

  let {slot,type}:{slot:number,type:number} = $props()
  const effect = $derived(effects[type])
  const finish = $derived(finishes[effect.family])
  const graphic = $derived(type>=27 && type<=30)
  const sliders = $derived(graphic || type===38 || type<=5)
  const controls = $derived(effect.params.map((p,index)=>({
    ...p, index, path:'/fx/'+slot+'/par/'+pad(index+1)
  })))
  type Field = FxParam & {index:number,path:string}
  const groups = $derived([...new Set(controls.map(p=>p.group))])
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
  const read = (p:Field) => available(p)?display(p,number(p.path)):'—'
  const highlights = $derived(type===43 ? [controls[1],controls[8]] : controls.filter(p=>!p.options).slice(0,2))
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

<section class={['panel',effect.family,{graphic,limiter:type===38}]} style:--accent={finish.color} aria-label={effect.name+' controls'}>
  <div class="face">
    <div class="legend">
      <small>FX {pad(slot)} <span> / </span> {finish.label}</small>
      <h2>{effect.name}</h2>
    </div>
    {#if type===10}
      <button class="tap" disabled={!writable() || !available(controls[1])} onclick={tap}
        title="Tap twice at the desired delay interval"><Timer size={15}/> Tap tempo</button>
    {/if}
    {#if !graphic && highlights.length}
      <div class="readouts" aria-hidden="true">
        {#each highlights as p}
          <div><small>{p.label}</small><strong>{read(p)}</strong></div>
        {/each}
      </div>
    {/if}
  </div>
  <div class="banks">
    {#each groups as group}
      {const fields = $derived(controls.filter(p=>p.group===group))}
      <div class="bank" style:--count={fields.length}>
        <h3>{group}</h3>
        <div class="parameters">
          {#each fields as p (p.index)}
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
              </label>
            {:else}
              <Control label={label(p)} caption={p.label} path={p.path} tint={finish.color}
                kind={sliders?'band':'knob'} steps={p.steps} unavailable={!available(p)}
                format={v=>display(p,v)} write={v=>write(p,v)} onedit={()=>edit(p)}/>
            {/if}
          {/each}
        </div>
      </div>
    {/each}
  </div>
  <div class="notes">
    <span>Drag vertically or use arrow keys. Select a value for precise entry.</span>
    {#if layoutMismatch}<span class="warning">Unrecognized parameter layout. Editing disabled.</span>
    {:else if missing}<span class="warning">{missing} unavailable · waiting for compatible mixer values</span>{/if}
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
      {:else if valid && target!=null}<code>Set to {display(field,normalized(field,target))}</code>{/if}
      <div class="row"><button type="button" onclick={()=>editor.close()}>Cancel</button>
        <button class="primary" type="submit" disabled={!valid}>Apply</button></div>
    </form>
  {/if}
</dialog>

<style>
  .panel{
    --metal:#353d44;--ink:#d7e0e5;
    flex:none;container-type:inline-size;
    background:repeating-linear-gradient(0deg,#00000008 0 1px,#ffffff03 1px 2px),
      linear-gradient(115deg,var(--metal),color-mix(in srgb,var(--metal) 45%,#111519) 70%,var(--metal));
    color:var(--ink);border:1px solid #060809;border-radius:8px;
    box-shadow:inset 0 1px 0 #ffffff35,inset 0 -2px 0 #0009,0 4px 10px #0005;
    padding:clamp(14px,2.1vw,30px);position:relative
  }
  .panel:before,.panel:after{content:'';position:absolute;top:12px;bottom:12px;width:10px;
    background:radial-gradient(circle,#080a0b 0 16%,#303336 20% 39%,#15181a 46% 55%,#767a7c 60%,transparent 72%) top/10px 10px no-repeat,radial-gradient(circle,#080a0b 0 16%,#303336 20% 39%,#15181a 46% 55%,#767a7c 60%,transparent 72%) bottom/10px 10px no-repeat}
  .panel:before{left:8px}.panel:after{right:8px}
  .reverb{--metal:#414752}
  .delay{--metal:#343238}
  .modulation,.pitch{--metal:#3a3547}
  .dynamics,.eq{--metal:#31475a}
  .utility{--metal:#39403c}
  .amp{--metal:#462c21}
  .vintage{--metal:#302e29;--ink:#f7e7c4}
  .face,.notes,.readouts{display:flex;align-items:center;gap:14px;flex-wrap:wrap}
  .face{margin:0 6px 22px}
  .legend{margin-right:auto;min-width:0}
  .legend small,.readouts small{font:500 11px var(--mono);letter-spacing:1.6px;color:var(--accent);text-transform:uppercase}
  .legend span{opacity:.55;margin-inline:4px}
  h2{font-size:clamp(22px,3cqw,35px);letter-spacing:-.7px;margin-top:3px}
  .vintage h2,.amp h2{font:italic 600 clamp(26px,3.8cqw,40px) Georgia,serif;letter-spacing:0}
  .readouts{gap:0;background:#0b1417;color:var(--accent);border:1px solid #070808;box-shadow:0 1px #ffffff28,inset 0 1px 6px black;padding:9px 0;border-radius:5px}
  .readouts div{display:grid;min-width:115px;padding:0 20px;gap:3px}
  .readouts div+div{border-left:1px solid #ffffff26}
  .readouts small{font-size:10px;opacity:.8}
  .readouts strong{font:500 22px var(--mono);text-shadow:0 0 12px color-mix(in srgb,var(--accent) 45%,transparent)}
  .vintage .readouts,.amp .readouts{background:linear-gradient(#ba914f,#fee2a4 28%,#dfb976);color:#322211;box-shadow:0 0 0 3px #151310,0 1px 0 4px #ffffff24,inset 0 1px 6px #0009}
  .vintage .readouts small,.amp .readouts small{color:#322211;font-weight:600}
  .vintage .readouts div+div,.amp .readouts div+div{border-color:#22110055}
  .tap{color:var(--accent);border-color:#99673b;background:#291c16;min-height:44px}
  .banks{display:flex;gap:14px 10px;flex-wrap:wrap;align-items:stretch}
  .bank{flex:1 1 270px;min-width:0;max-width:100%}
  h3{display:flex;align-items:center;gap:10px;color:var(--ink);font:500 11px var(--mono);letter-spacing:1.3px}
  h3:before,h3:after{content:'';height:1px;flex:1;background:currentColor;opacity:.35}
  .parameters{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(88px,100%),1fr));align-items:center;gap:16px 6px;margin-top:14px}
  .panel :global(.control){--knob-size:64px}
  .vintage .bank,.amp .bank{flex-basis:100%}
  .vintage :global(.control),.amp :global(.control){--knob-size:72px}
  .vintage :global(.surface),.amp :global(.surface){margin:6px 0}
  .vintage :global(.control):nth-child(2) :global(.surface),
  .vintage :global(.control):nth-child(3) :global(.surface){--knob-size:84px;margin:0}
  .switch{display:flex;flex-direction:column;justify-self:center;gap:9px;white-space:normal;
    border:0;background:transparent;padding:4px 2px;color:var(--ink);font-size:11px}
  .switch b{font:500 11px var(--mono);text-transform:uppercase;letter-spacing:1.2px}
  .switch i{width:44px;height:29px;padding:4px 5px;background:#141517;border:1px solid #08090a;box-shadow:0 1px #ffffff38,inset 0 2px 6px #000b;border-radius:4px}
  .switch i:before{content:'';display:block;width:14px;height:19px;border-radius:2px;box-shadow:0 1px 3px #000;
    background:linear-gradient(90deg,#4a4b4c,#d5d4ce 20%,#fdfbf4 38%,#807e7b 74%,#484747)}
  .switch[aria-pressed=true] i:before{transform:translateX(18px)}
  .switch[aria-pressed=true] b{color:var(--accent);text-shadow:0 0 8px var(--accent)}
  .switch[aria-pressed=true] i{background:color-mix(in srgb,var(--accent) 45%,#161a1c)}
  .switch:hover:not(:disabled){background:#ffffff09}
  .panel :global(.caption),.choice span{color:var(--ink);font-size:11px;text-align:center;line-height:1.3}
  .panel:not(.graphic) :global(.band .surface){height:100px;max-width:44px}
  .panel:not(.graphic) :global(.band .reading){font-size:12px;padding:2px 6px}
  .panel:not(.graphic) :global(.band-track i){width:33px;height:21px}
  .reverb :global(.band-track i){background:linear-gradient(#f5ebda,#b6aea2 41%,#302c2a 43% 55%,#e0dbd5 58%,#a7a5a2)}
  .vintage :global(.dial),.amp :global(.dial){background:repeating-conic-gradient(#10100d 0 3deg,#403c37 4deg 6deg);box-shadow:0 0 0 1px #000,0 4px 5px #000d}
  .vintage :global(.dial i),.amp :global(.dial i){background:radial-gradient(#28251f,#151311);inset:13%}
  .vintage :global(.dial i:after),.amp :global(.dial i:after){background:#f8eaca;inset:-16% 46% 63%}
  .parameters:has(.choice){display:flex;flex-wrap:wrap}
  .parameters:has(.choice)>:global(*){flex:1 1 88px}
  .parameters:has(.choice)>.choice{flex-basis:max-content}
  .choice{display:grid;justify-items:center;gap:9px;min-width:0}
  .choice select{max-width:100%;font:500 12px var(--mono);color:var(--accent);padding-block:7px}
  .graphic .bank{flex-basis:100%}
  .graphic .parameters{display:flex;flex-wrap:nowrap;overflow-x:auto;padding:3px 3px 8px;gap:3px}
  .graphic :global(.control){min-width:54px;flex:1}
  .notes{font-size:11px;margin:20px 6px 0;color:var(--ink);opacity:.83;justify-content:space-between}
  .warning{color:#ffcb84}
  @container(min-width:1100px){
    .reverb .bank,.limiter .bank{flex:var(--count) 1 0}
    .reverb .parameters{grid-template-columns:repeat(var(--count),minmax(0,1fr));gap:4px}
    .panel:not(.graphic) :global(.band .surface){height:158px}
    .panel.reverb :global(.band .exact){font-size:11px;padding-inline:3px}
  }
  @container(max-width:1099px){
    .bank{flex-basis:100%}
    .parameters{grid-template-columns:repeat(auto-fit,minmax(min(88px,100%),1fr))}
  }
  @container(max-width:600px){
    .face{gap:12px;margin-bottom:16px}.readouts{flex:1 1 100%;flex-wrap:nowrap}.readouts div{min-width:0;flex:1;padding:0 12px}
    .readouts strong{font-size:17px}.readouts small{font-size:9px}.notes{line-height:1.5}
    .parameters{grid-template-columns:repeat(auto-fit,minmax(min(90px,100%),1fr))}
    .vintage :global(.control){--knob-size:59px}
    .vintage :global(.control):nth-child(2) :global(.surface),.vintage :global(.control):nth-child(3) :global(.surface){--knob-size:69px}
    .bank{flex-basis:100%}.panel :global(.exact){min-height:34px}
  }
</style>
