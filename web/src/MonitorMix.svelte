<script lang="ts">
  import { Headphones, LockKeyhole, LockKeyholeOpen, MousePointer2 } from '@lucide/svelte'
  import { mixer, ui, channels, name, color, mixPath, number, levels, pad, standaloneBus } from './mixer.svelte'
  import Identity from './Identity.svelte'
  import Control from './Control.svelte'
  import Meter from './Meter.svelte'

  const bus = $derived(mixer.session.bus??0)
  let first = $state(0)
  const ready = $derived(ui.online && mixer.connected && standaloneBus(bus))
</script>

<div class="console mix">
  <Identity/>
  <div class="row">
    <div class="line">
      <Headphones size={20}/>
      <h1>Bus {bus} · {name('/bus/'+bus)}</h1>
    </div>
    <div class="line">
      {#each [0,8] as start}
        <button class={{enabled:first===start}} aria-pressed={first===start} onclick={()=>first=start}>{start+1}–{start+8}</button>
      {/each}
      <button class={['icon',{enabled:ui.fine}]} aria-label="Fine adjustment" title="Fine adjustment" aria-pressed={ui.fine}
        onclick={()=>ui.fine=!ui.fine}><MousePointer2 size={16}/></button>
      <button class={['icon',{enabled:ui.locked}]} aria-label={ui.locked?'Unlock console':'Lock console'}
        onclick={()=>ui.locked=!ui.locked}>{#if ui.locked}<LockKeyhole size={16}/>{:else}<LockKeyholeOpen size={16}/>{/if}</button>
    </div>
  </div>
  <p role="status" class={{alert:!ready}}>
    {#if !ui.online || !mixer.connected}Waiting for the mixer…
    {:else if !ready}Bus link unavailable or active. Ask the host for an unlinked bus.
    {:else if ui.locked}Controls locked on this device.
    {:else}{mixer.demo?'Demo · ':''}Adjust input sends for this monitor mix. Linked channels move together.{/if}
  </p>
  {#key first}
    <section class="strips" aria-label="Monitor sends">
      {#each channels.slice(first,first+8) as id,i}
        {const path=$derived(mixPath(id,bus,'fader'))}
        <article class="strip" style:--tint={color(id)}>
          <small>CH {pad(first+i+1)}</small>
          <strong>{name(id)}</strong>
          {#if number(path.replace(/level$/,'tap'))===5}
            <p>Subgroup</p>
          {:else}
            <div class="controls-row">
              <Control label={name(id)+' send '+bus+' level'} {path} kind="fader" tint={color(id)}/>
              <div class="meter" role="img" aria-label={name(id)+' input meter'}><Meter level={levels(id)[0]}/></div>
            </div>
          {/if}
        </article>
      {/each}
    </section>
  {/key}
</div>

<style>
  .mix{padding:var(--pad);gap:12px;overflow:auto}
  h1{font-size:20px;overflow-wrap:anywhere}
  .strips{min-height:240px}
  .strip{min-height:0;flex:1;display:flex;flex-direction:column;gap:6px;padding:12px;background:linear-gradient(#2c3138,#191d22);border-radius:7px;border-top:4px solid var(--tint)}
  .strip strong{white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
  .strip small{font:500 11px var(--mono);color:var(--tint)}
  .controls-row{flex:1;min-height:0;display:flex;gap:8px;align-items:stretch}
  .meter{display:flex;width:14px;flex:none;margin:8px 0 29px;padding:4px 3px;background:#0d1013;border-radius:4px}
  @media(max-width:780px){.mix{gap:9px}.strip{padding:9px 6px}.strips>.strip.strip{min-width:max(97px,calc((100% - 6px)/3))}}
</style>
