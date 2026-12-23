<script lang="ts">
  import { untrack } from 'svelte'
  import {clamp,ui} from './mixer.svelte'
  let { level }: {level?:number} = $props()
  let peak = $state(-90)
  let expiry = 0
  let clip = $state(false)
  const percent = (db:number) => clamp((db + 60) / 60) * 100
  $effect(() => {
    void ui.peakReset
    peak = -90
    clip = false
    expiry = 0
  })
  $effect(() => {
    const v = level ?? -90
    const now = performance.now()
    if (v >= ui.clipAt) clip = true
    if (v >= untrack(() => peak) || now > expiry) {
      peak = v
      expiry = now + ui.peakHold
    }
  })
</script>
<div class="rail" title={level == null ? 'No meter data' : level.toFixed(1)+' dBFS'}>
  <b class={[{ clip }]}></b>
  <div class="leds">
    <i style:clip-path={'inset('+(100-percent(level??-90))+'% 0 0)'}></i>
    {#if level != null && peak > -60}<em style:bottom={percent(peak)+'%'}></em>{/if}
  </div>
</div>
<style>
  .rail{width:100%;min-width:4px;max-width:12px;display:flex;flex-direction:column;gap:3px;position:relative}
  b{height:4px;border-radius:1px;background:#42292c;box-shadow:0 -1px 1px #0007}
  b.clip{background:#ff4d59;box-shadow:0 0 6px #ff57587a}
  .leds{flex:1;position:relative;background:#303d3b;mask:repeating-linear-gradient(to top,#000 0 4px,transparent 4px 5px)}
  i{position:absolute;inset:0;transition:clip-path 50ms linear;background:linear-gradient(to top,#31bc97,#57efab 69%,#a1ee75 75%,#ebdd57 78%,#ffc154 90%,#ff754b 93%,#ff4c54 100%)}
  em{position:absolute;height:4px;background:#e4ffb2;left:0;right:0;transform:translateY(100%)}
</style>
