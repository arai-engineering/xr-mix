<script lang="ts">
  import { clamp, db, defined, number, position, set, signed, ui, writable } from './mixer.svelte'
  import FxDial from './FxDial.svelte'

  let { path, label, kind = 'knob', caption = '', format = (n: number) => Math.round(n*100)+'%',
    neutral, warning, tint = 'var(--cyan)', unavailable = false, onedit, write, steps, fxOrigin } : {
    path:string, label:string, kind?:'knob'|'fader'|'pan'|'band', caption?:string, format?:(n:number)=>string,
    neutral?:number, warning?:string, tint?:string, unavailable?:boolean, steps?:number, fxOrigin?:number,
    onedit?:()=>void, write?:(v:number)=>Promise<unknown>|undefined
  } = $props()
  let editor = $state<HTMLDialogElement>()
  let target = $state<number | undefined>()
  let editPath = $state('')
  function edit() {
    editPath = path
    target = value===0 ? -90 : Math.round(db(value)*10)/10
    editor?.showModal()
  }
  function commitLevel() {
    if(target==null || !Number.isFinite(target) || target < -90 || target > 10 || disabled || editPath!==path) return
    set(path,position(target), warning)
    editor?.close()
  }
  let track: HTMLDivElement
  let preview = $state<number>()
  let active: { path:string, y:number, start:number, pointer:number } | undefined
  let last = 0
  let pending: Promise<unknown> | undefined
  const quantize = (v:number) => steps ? Math.round(v*(steps-1))/(steps-1) : v
  const send = (v:number) => write ? write(quantize(v)) : set(path,v,warning)
  let disabled = $derived(unavailable || !writable(path) || !defined(path))
  $effect(() => {
    if (disabled || (active && path !== active.path)) cancel()
  })
  let value = $derived(preview ?? number(path,neutral ?? 0))
  let readout = $derived(unavailable || !defined(path) ? '—' : kind === 'fader' ? signed(db(value)) : format(value))

  // A relative drag keeps an accidental track tap from jumping to full level.
  function start(e: PointerEvent) {
    if (active || disabled || e.button !== 0) return
    const input = e.currentTarget as HTMLInputElement
    e.preventDefault()
    input.focus({preventScroll:true})
    input.setPointerCapture(e.pointerId)
    active = {path, pointer:e.pointerId, y:e.clientY, start:value}
  }
  function drag(e:PointerEvent) {
    if (!active || active.pointer !== e.pointerId || active.path !== path || disabled) return
    const travel = kind === 'fader' || kind === 'band' ? track.clientHeight : 145
    const delta = (active.y - e.clientY) / travel / (e.shiftKey || ui.fine ? 5 : 1)
    preview = quantize(clamp(active.start + delta))
    if (!warning && !pending && performance.now() - last >= 42) {
      last = performance.now()
      pending = send(preview)?.finally(() => pending = undefined)
    }
  }
  async function end(e:PointerEvent) {
    if (active?.pointer !== e.pointerId) return
    const original = active.path
    const target = preview
    active = undefined
    if (target === undefined || original !== path || disabled) {preview=undefined; return}
    if (pending) await pending
    if (original === path && !disabled) await send(target)
    if (!active) preview = undefined
  }
  function cancel() {active = undefined; preview = undefined}
  function keyboard(e:Event) {
    if (!active && !disabled) send((e.currentTarget as HTMLInputElement).valueAsNumber)
  }
  const ticks = [10,5,0,-5,-10,-15,-20,-25,-30,-40,-50,-60,-90]
</script>

<div class={['control', { fader: kind === 'fader', pan: kind === 'pan', band: kind === 'band', unavailable: unavailable || !defined(path) }]} style:--tint={tint}>
  {#if caption}<span class="caption">{caption}</span>{/if}
  <div class="surface" bind:this={track}>
    <input type="range" min="0" max="1" step={steps ? 1/(steps-1) : ui.fine ? 0.001 : 0.005}
      aria-label={label} aria-valuetext={readout} value={value} {disabled}
      title={label + ' · ' + readout + (neutral !== undefined ? ' · Double-click to reset' : '')}
      onpointerdown={start} onpointermove={drag} onpointerup={end} onpointercancel={cancel}
      oninput={keyboard} ondblclick={() => neutral !== undefined && set(path, neutral, warning)}/>
    {#if kind === 'fader'}
      <div class="ticks" aria-hidden="true">
        {#each ticks as tick}
          <span class={[{ unity: tick===0 }]} style:bottom={position(tick)*100+'%'}>{tick === -90 ? '−∞' : tick > 0 ? '+'+tick : tick}</span>
        {/each}
      </div>
      <div class="slot"><div class="trail" style:height={value*100+'%'}></div></div>
      <div class="cap" style:bottom={value*100+'%'}><i></i></div>
    {:else if kind === 'band'}
      <div class="band-track"><i style:bottom={value*100+'%'}></i></div>
    {:else if fxOrigin!==undefined}
      <FxDial {value} {steps} origin={fxOrigin} {unavailable}/>
    {:else}
      <svg viewBox="0 0 64 64" aria-hidden="true">
        <path d="M12 52 A28.28 28.28 0 1 1 52 52" pathLength="100" stroke="#101214" stroke-width="5"/>
        <path d="M12 52 A28.28 28.28 0 1 1 52 52" pathLength="100" stroke="#4e565e" stroke-width="2.5"/>
        <path d="M12 52 A28.28 28.28 0 1 1 52 52" pathLength="100" stroke="var(--tint)" stroke-width="3.7"
          stroke-dasharray={(Math.abs(value-(neutral??0))*100+0.6)+' 110'}
          stroke-dashoffset={-100*Math.min(value,neutral??0)}/>
      </svg>
      <div class="dial"><i style:transform={'rotate('+(value*270-135)+'deg)'}></i></div>
    {/if}
  </div>
  {#if kind==='fader'}
    <button class="reading" aria-label={'Set '+label+' in dB'} {disabled} onclick={edit}>{readout}<small>dB</small></button>
    <dialog bind:this={editor}>
      <form class="stack" onsubmit={e=>{e.preventDefault();commitLevel()}}>
        <h2>{label}</h2>
        <label class="line">Level in dB <input type="number" step="0.1" min="-90" max="10" required bind:value={target}/></label>
        <div class="line">
          {#each [-90,-24,-12,-6,0] as v}
            <button type="button" onclick={()=>target=v}>{v===-90?'−∞':v}</button>
          {/each}
        </div>
        <div class="row"><button type="button" onclick={()=>editor?.close()}>Cancel</button>
          <button type="submit" class="primary" disabled={disabled || editPath!==path}>Apply level</button></div>
      </form>
    </dialog>
  {:else if onedit}
    <button class="reading exact" aria-label={'Set '+label} {disabled} onclick={onedit}>{kind==='band'?readout.replace(/ dB$/,''):readout}</button>
  {:else}
    <span class="reading">{readout}</span>
  {/if}
</div>

<style>
  .control {display:flex;flex-direction:column;align-items:center;gap:3px;min-width:0;user-select:none;--knob-size:54px}
  .surface{width:var(--knob-size);height:var(--knob-size);position:relative;flex:none}
  .surface:has(:focus-visible){outline:2px solid var(--cyan);outline-offset:3px;border-radius:4px}
  .surface input{position:absolute;inset:0;z-index:2;opacity:0;width:100%;height:100%;margin:0;cursor:ns-resize;touch-action:none;writing-mode:vertical-lr;direction:rtl}
  input:disabled{cursor:default}
  .unavailable{opacity:.55}
  svg{width:100%;height:100%;fill:none;stroke-linecap:round}
  .dial{position:absolute;inset:13%;border-radius:50%;background:conic-gradient(#4a5056,#22262b,#0d0e10,#2b3036,#53595f,#4a5056);box-shadow:0 1px 0 #737982 inset,0 -1px 0 #000 inset,0 3px 4px #000b,0 0 0 1px #111315}
  .dial i{display:block;position:absolute;inset:9%;border-radius:50%;background:radial-gradient(circle,#343940,#24282e 70%);box-shadow:0 0 0 1px #0f11148c}
  .dial i:after{content:'';position:absolute;inset:-5% 46% 65%;background:#e8f4fd;border-radius:3px;box-shadow:0 1px 1px black}
  .caption{font-size:11px;color:#b1bac6;font-weight:600}
  .reading{font:500 12px var(--mono);letter-spacing:-.3px;white-space:nowrap;color:#e8edf5}
  .exact{min-height:26px;padding:2px 6px;border-radius:4px;background:#0d10149e;border-color:#ffffff12;color:var(--tint)}
  .exact:hover:not(:disabled){border-color:var(--tint);background:#12161a}
  .band .surface{width:100%;height:160px;margin-block:12px;background:linear-gradient(transparent 49%,var(--tint) 49% 51%,transparent 51%),repeating-linear-gradient(#ffffff30 0 1px,transparent 1px 10%)}
  .band-track{position:absolute;inset:0 calc(50% - 3px);background:#090b0f;border-radius:2px}
  .band-track i{position:absolute;left:50%;transform:translate(-50%,50%);width:22px;height:24px;border-radius:4px;box-shadow:0 3px 4px #000b;border:1px solid #111;background:linear-gradient(#686e73,#292d33 43%,var(--tint) 44% 56%,#1d2126 57%,#51565a)}
  .band .reading{font-size:10px;padding:2px}
  .band .caption{font-size:10px}
  .pan{--knob-size:clamp(34px,5.6dvh,53px);gap:0}
  .pan .reading{font-size:10px;color:#afbac4;line-height:10px;margin-top:-3px}
  .fader{height:100%;width:100%;min-height:0;gap:0;--half:clamp(17px,3.05dvh,32px)}
  .fader .surface{flex:1;margin:var(--half) 0 calc(var(--half) + 10px);width:100%}
  .fader input{top:calc(-1 * var(--half));height:calc(100% + var(--half)*2);width:110%;left:-5%}
  .ticks{position:absolute;inset:0 0 0 52%;font:500 clamp(8px,1.15dvh,11px) var(--mono);color:#909ba8}
  .ticks span{position:absolute;display:flex;align-items:center;transform:translateY(50%);width:100%;gap:3px;justify-content:flex-end;line-height:1}
  .ticks span:before{content:'';display:block;flex:1;height:1px;background:#59616b}
  .ticks .unity{color:#f3f5f7}
  .ticks .unity:before{height:2px;background:#d7e0e5}
  .slot{position:absolute;top:-2%;bottom:-2%;left:34%;width:7px;transform:translateX(-50%);border-radius:4px;background:#090a0d;box-shadow:0 1px #5a606840,0 0 0 1px #141619,inset 0 0 2px black;display:flex;flex-direction:column;justify-content:flex-end;padding:2px}
  .trail{background:var(--tint);opacity:.62;border-radius:3px}
  .cap{position:absolute;left:34%;width:clamp(25px,43%,41px);height:calc(2 * var(--half));border-radius:4px;transform:translate(-50%,50%);
    background:linear-gradient(to bottom,#eef1f3 0%,#969fa7 4%,#626972 9%,#b1b8c0 26%,#edeff1 44%,#b1b8c0 48%,#80868e 54%,#b4bcc4 75%,#9ba3ae 89%,#e0e4ea 94%,#464d53 98%);
    border:1px solid #9299a2;box-shadow:inset 2px 0 1px #fff5,inset -2px 0 1px #0004,0 0 0 1px black,0 4px 4px #0009,0 8px 11px #0006}
  .cap:before,.cap:after{content:'';position:absolute;inset:14% 12% 63%;background:repeating-linear-gradient(#181c234d 0 1px,#fff5 1px 2px,transparent 2px 3px)}
  .cap:after{inset:63% 12% 14%}
  .cap i{position:absolute;inset:calc(50% - 1.5px) 0 auto;height:3px;background:#121518;box-shadow:0 1px #fff9}
  .fader button.reading{background:none;border:0;min-height:0;padding:0 6px;gap:0;font-size:clamp(11px,1.5dvh,14px);line-height:1.6}
  .fader button.reading:hover{background:#ffffff12}
  dialog{color:#eef2f4}
  dialog input{max-width:120px}
  small{color:#8f9aa7;margin-left:4px;font-size:10px}
  @media(max-height:700px){.ticks span:nth-child(even){visibility:hidden}}
  @media(max-height:560px){.ticks span:not(.unity):not(:first-child):not(:last-child){visibility:hidden}}
</style>
