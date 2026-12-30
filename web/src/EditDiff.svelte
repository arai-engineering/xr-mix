<script lang="ts">
  import {db, signed, hz, freq, q, panText, type Value, type Values} from './mixer.svelte'

  let {before,after}:{before:Values,after:Values}=$props()
  const changed=$derived(Object.keys(after).filter(path=>before[path]!==after[path]))
  function text(path:string,value:Value) {
    if(typeof value!=='number') return value
    const key=path.split('/').pop()
    switch(key){
      case 'fader':return signed(db(value))+' dB'
      case 'pan':return panText(value)
      case 'on':case 'auto':return value?'On':'Off'
      case 'g':return signed(30*value-15)+' dB'
      case 'f':return hz(freq(value))
      case 'q':return 'Q '+q(value).toFixed(2)
      case 'thr':return signed((value-1)*(path.includes('/gate/')?80:60))+' dB'
      case 'mgain':return signed(value*24)+' dB'
      case 'range':return signed(value*57+3)+' dB'
      case 'mix':return Math.round(value*100)+'%'
      case 'ratio':return [1.1,1.3,1.5,2,2.5,3,4,5,7,10,20,100][value]+':1'
      case 'attack':return +(value*120).toFixed(2)+' ms'
      case 'hold':return +(.02*100000**value).toFixed(2)+' ms'
      case 'release':return +(5*800**value).toFixed(2)+' ms'
      case 'knee':return (5*value).toFixed(1)
      default:return String(value)
    }
  }
</script>

<div class="diff">
  {#each changed as path}
    <div class="row"><code>{path}</code><code>{text(path,before[path])} → {text(path,after[path])}</code></div>
  {:else}
    <p>These settings already match.</p>
  {/each}
</div>

<style>
  .diff{max-height:34dvh;overflow:auto;background:#11161a;border-radius:6px;padding:4px 12px}
  .row,.diff p{padding:9px 0}
  .row+.row{border-top:1px solid var(--line)}
  code:first-child{color:#c3ccd6}
</style>
