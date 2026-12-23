<script lang="ts">
  import {Play, Square, Circle, Pause, Usb, FastForward, Rewind} from '@lucide/svelte'
  import { ui, mixer, name, number, defined, select, seq, pad, writable, set, signed, db, clamp } from './mixer.svelte'
  import Param from './Param.svelte'
  import Control from './Control.svelte'

  const fx = [
    'Hall','Ambience','Rich Plate','Room','Chamber','Plate','Vintage Reverb','Vintage Room',
    'Gated Reverb','Reverse Reverb','Stereo Delay','3-Tap Delay','4-Tap Delay','Chorus','Flanger','Phaser',
    'Dimensional Chorus','Mood Filter','Rotary','Panner','Sub Octaver','Delay + Reverb','Chorus + Reverb',
    'Flanger + Reverb','Delay + Chorus','Delay + Flanger','Modulation Delay','Dual GEQ','Stereo GEQ','Dual True EQ',
    'Stereo True EQ','Dual De-Esser','Stereo De-Esser','Stereo EQP','Dual EQP','Stereo PQ5','Dual PQ5','Wave Designer',
    'Precision Limiter','Stereo Combinator','Dual Combinator','Stereo Fair Compressor','Fair Compressor M/S',
    'Dual Fair Compressor','Stereo Leisure Compressor','Dual Leisure Compressor','Stereo Ultimo Compressor',
    'Dual Ultimo Compressor','Dual Enhancer','Stereo Enhancer','Dual Exciter','Stereo Exciter','Stereo Imager',
    'Edison','Sound Maxer','Dual Guitar Amp','Stereo Guitar Amp','Dual Tube Stage','Stereo Tube Stage',
    'Dual Pitch','Stereo Pitch'
  ]
  const params:Record<number,string[]>={
    2:['Pre-delay','Decay','Size','Damping','Diffusion','Level','Low cut','High cut','Bass mult.','Spread','Attack','Spin','Echo L','Echo R','Feedback L','Feedback R'],
    10:['Mix','Time','','','','Offset','Low cut','High cut','FB low cut','Feedback L','Feedback R','FB high cut'],
    38:['Input','Output','Squeeze','Knee','Attack','Release'],
    43:['','Input A','Threshold A','Time A','Bias A','Gain A','Balance A','','Input B','Threshold B','Time B','Bias B','Gain B','Balance B']
  }
  const tape='/-stat/tape/'
  const state=tape+'state'
  const modes=['Stopped','Playback paused','Playing','Record paused','Recording','Fast forward','Rewind']
  const actions=[
    {label:'Rewind',icon:Rewind,n:6},{label:'Stop',icon:Square,n:0},
    {label:'Play',icon:Play,n:2},{label:'Pause',icon:Pause,n:1},
    {label:'Fast forward',icon:FastForward,n:5},{label:'Record',icon:Circle,n:4}
  ]
  const mounted=$derived(Boolean(number('/-stat/usbmounted')))
  const current=$derived(number(state,-1))
  const time=(seconds:number)=>[Math.floor(seconds/3600),Math.floor(seconds/60)%60,seconds%60].map(pad).join(':')
</script>

{#if ui.page==='USB'}
  <h1>USB recorder</h1>
  <section class="card">
    <div class="row"><div class="line"><Usb size={18}/>{mounted?'Drive mounted':'No USB drive'}</div><code>Stereo WAV</code></div>
    <div class="display">
      <h3>{modes[current]??'Unavailable'}</h3>
      <strong class={[{ red: current===4 }]}>{defined(tape+'etime')?time(number(tape+'etime')):'–:–:–'}</strong>
      <p>{mixer.values[tape+'file']||'No file selected'}</p>
      {#if defined(tape+'rtime')}
        {const remaining = $derived(number(tape+'rtime'))}
        <small>{remaining<0?'Dropouts '+(-remaining-1):time(remaining)+' remaining'}</small>
      {/if}
    </div>
    <div class="transport line">
      {#each actions as action}
        {const n = $derived(action.n===1 && current===4?3:action.n)}
        <button class={[{ danger: n===4, enabled: current===n && n!==4 }]}
          disabled={!writable() || !defined(state) || (!mounted && n!==0)}
          onclick={()=>set(state,n,action.label+' on the mixer USB drive?')}>
          <action.icon size={16}/>{action.label}
        </button>
      {/each}
    </div>
    <div class="grid">
      {#each ['Record L','Record R','Play L','Play R'] as title,i}
        {const v = $derived(mixer.meters['9']?.[i])}
        <div class="line">{title}<div class="gauge"><i style:width={clamp(1+(v??-90)/60)*100+'%'}></i></div><code>{v==null?'—':signed(v)} dB</code></div>
      {/each}
    </div>
    <p>Audio is recorded on the mixer’s flash drive. The network carries control and meter data.</p>
  </section>
{:else}
  <div class="row"><h1>Effects rack</h1><small>4 stereo engines · normalized parameters</small></div>
  {#each seq(4) as n}
    {const prefix = $derived('/fx/'+n)}
    {const type = $derived(number(prefix+'/type',-1))}
    <section class="card unit">
      <div class="row">
        <div class="line">
          <h3>FX {n}</h3>
          <Param label="Algorithm" path={prefix+'/type'} options={fx} warning="Changing the algorithm resets this effect. Continue?"/>
          <Param label="Insert" path={prefix+'/insert'} warning="Change this effect’s routing mode?"/>
        </div>
        <div class="line">
          {#each ['/fxsend/'+n,'/rtn/'+n] as id,i}
            <Control label={name(id)+' level'} caption={i?'Return':'Send'} path={id+'/mix/fader'} format={v=>signed(db(v))+' dB'}/>
            <Param label={i?'Return on':'Send on'} path={id+'/mix/on'}/>
          {/each}
          <button onclick={()=>select('/rtn/'+n)}>Return EQ</button>
        </div>
      </div>
      {#if params[type]}
        <div class="controls">
          {#each params[type] as caption,i}
            {const path = $derived(prefix+'/par/'+pad(i+1))}
            {#if caption && defined(path)}
              <Control label={'FX '+n+' '+caption} {caption} {path} tint="#f8b969"/>
            {/if}
          {/each}
        </div>
      {:else}
        <small>Detailed controls are available for Rich Plate, Stereo Delay, Precision Limiter and Dual Fair Compressor.</small>
      {/if}
    </section>
  {/each}
{/if}
<style>
  .unit{box-shadow:inset 4px 0 #42474c,inset -4px 0 #42474c,0 3px 4px #0005;padding-inline:24px}
  .unit h3{font:500 15px var(--mono);color:#ffc775;letter-spacing:0}
  .controls{border-top:1px solid #3a4046;padding-top:15px}
  .display{background:#0d1416;border:1px solid #3c464b;display:grid;place-items:center;gap:14px;padding:32px 10px;border-radius:6px;overflow-wrap:anywhere}
  strong{font:500 clamp(30px,6vw,80px) var(--mono);color:var(--cyan);text-shadow:0 0 15px #41eac73d}
  .red{color:#ff776c}
  .transport{justify-content:center;margin-block:8px}
  .transport button{min-height:44px}
  .gauge{background:#101415;height:10px;flex:1;mask:repeating-linear-gradient(90deg,black 0 4px,transparent 4px 5px)}
  .gauge i{display:block;background:var(--cyan);height:100%}
</style>
