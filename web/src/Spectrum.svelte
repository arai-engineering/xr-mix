<script lang="ts">
  import { clamp, mixer } from './mixer.svelte'
  let {waterfall = false, tiny = false, floor = -84, frozen = false}: {
    waterfall?:boolean, tiny?:boolean, floor?:number, frozen?:boolean
  } = $props()
  let canvas:HTMLCanvasElement
  let width = $state(0), height = $state(0)
  const peaks: number[] = []
  let previous = 0

  $effect(() => {
    const bins = mixer.meters['4']
    const ctx = canvas?.getContext('2d')
    const pixel = Math.min(2,window.devicePixelRatio || 1)
    const w = Math.round(width * pixel), h = Math.round(height * pixel)
    if (!ctx || !w || !h) return
    if (canvas.width !== w || canvas.height !== h) {
      canvas.width = w
      canvas.height = h
    }
    if (!bins || !bins.length) {ctx.clearRect(0,0,w,h); return}
    if (frozen) return
    const now = performance.now()
    const decay = Math.min(1, (now - previous) / 3000)
    previous = now
    const step = w / bins.length
    const row = Math.ceil(1.5 * pixel)
    if (waterfall) {
      ctx.drawImage(canvas,0,row)
      ctx.fillStyle = '#0a1018'
      ctx.fillRect(0,0,w,row)
    } else {
      ctx.clearRect(0,0,w,h)
    }
    const ramp = ctx.createLinearGradient(0,h,0,0)
    ramp.addColorStop(0,'#1d6b98')
    ramp.addColorStop(.52,'#25ccb4')
    ramp.addColorStop(.8,'#c7f489')
    ramp.addColorStop(1,'#ff815e')
    bins.forEach((v,i) => {
      const t = clamp(1 - v / floor)
      const x = step*i
      if (waterfall) {
        ctx.fillStyle = 'hsl('+(231-223*t)+' 84% '+(5+64*t)+'%)'
        ctx.fillRect(x,0,Math.ceil(step),row)
      } else {
        const y = h*(1-t)
        ctx.fillStyle = ramp
        ctx.fillRect(x,y,Math.max(1,step-pixel*.9),h-y)
        peaks[i] = Math.max(t,(peaks[i]??0)-decay)
        if (!tiny) {
          ctx.fillStyle = '#b7fff1'
          ctx.fillRect(x,h*(1-peaks[i]),step-pixel,1.3*pixel)
        }
      }
    })
  })
</script>
<canvas bind:this={canvas} bind:clientWidth={width} bind:clientHeight={height}
  aria-label={waterfall?'Spectrum history':'Real-time spectrum'}></canvas>
<style>canvas{position:absolute;inset:0;display:block;width:100%;height:100%}</style>
