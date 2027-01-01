<script lang="ts">
  import {ChevronLeft, ChevronRight, ArrowLeft} from '@lucide/svelte'
  import { name,ui,strips,mixer,label,number,defined,set,seq,channels,buses,dcas,effects,
    sources,returns,pad,palette,writable,signed,db,hz,freq,q,panText,mixPath,soloPath,
    levels,clamp,edits } from './mixer.svelte'
  import Processing from './Processing.svelte'
  import Param from './Param.svelte'
  import Control from './Control.svelte'
  import EqGraph from './EqGraph.svelte'
  let id=$derived(ui.selected)
  let mode=$derived(ui.detail)
  let source=$derived(sources.includes(id))
  let channel=$derived(channels.includes(id))
  let output=$derived(buses.includes(id) || id==='/lr')
  let input=$derived(number(id+'/config/insrc',-1)+1)
  let lineInput=$derived(input>8)
  // XR16 line inputs 9–16 use digital trims 17–24, even after repatching.
  let head=$derived('/headamp/'+pad(lineInput?input+8:input))
  // The same input can also feed a linked pair elsewhere on the console.
  let linkedTrim=$derived(lineInput && number('/config/linkcfg/preamp')===1 && channels.some((strip,i)=>{
    const first=i-i%2+1
    return number(strip+'/config/insrc',-1)===input-1 && number('/config/chlink/'+first+'-'+(first+1))===1
  }))
  const linkNotice='Preamp linking may also change the trim on the paired input.'
  let band=$state(1)
  let activeBand=$derived(Math.min(output?6:4,band))
  let bandPath=$derived(id+'/eq/'+activeBand+'/')
  let index=$derived(strips.indexOf(id))
  let eqMode=$derived(number(id+'/eq/mode'))
  let options=$derived(['Config',...(channel?['Gate']:[]),...(source||output?['EQ']:[]),
    ...(channel||output?['Comp']:[]),...(source?['Sends']:[])])
  let gate=$derived(mode==='Gate')
  let proc=$derived(id+(gate?'/gate/':'/dyn/'))
  let threshold=$derived((number(proc+'thr')-1)*(gate?80:60))
  const ratios=[1.1,1.3,1.5,2,2.5,3,4,5,7,10,20,100]
  let ratio=$derived(ratios[number(proc+'ratio')])
  let type=$derived(number(proc+'mode'))
  let reduction=$derived(mixer.meters['6']?.[gate?channels.indexOf(id):[...channels,...buses,'/lr'].indexOf(id)+16])
  const geq='20 25 31.5 40 50 63 80 100 125 160 200 250 315 400 500 630 800 1k 1k25 1k6 2k 2k5 3k15 4k 5k 6k3 8k 10k 12k5 16k 20k'.split(' ')
  const taps=['Input','Pre EQ','Post EQ','Pre fader','Post fader','Subgroup']
  const warning='This changes live signal routing. Continue?'
  const gain=(n:number)=>signed(n*30-15)+' dB'
  const level=(n:number)=>signed(db(n))+' dB'
  const timing=(n:number)=>Math.round(n*100)/100+' ms'
  function move(next:string) {
    ui.selected=next
    if(!options.includes(mode)) ui.detail='Config'
    band=1
  }
  function navigateTabs(event:KeyboardEvent, current:number) {
    const last=options.length-1
    const next={
      Home:0, End:last,
      ArrowLeft:current===0?last:current-1,
      ArrowRight:current===last?0:current+1
    }[event.key]
    if(next===undefined) return
    event.preventDefault()
    ui.detail=options[next]
    document.getElementById('channel-tab-'+ui.detail)?.focus()
  }
  function curve(input:number) {
    const range=3+number(proc+'range')*57
    if (gate) {
      if (type===4) return input-(input>threshold?range:0)
      return input+Math.max(-range,Math.min(0,(input-threshold)*(type||100)))
    }
    const gain=number(proc+'mgain')*24
    return input+gain+(type===0?Math.max(0,input-threshold)*(1/ratio-1):Math.min(0,input-threshold)*(ratio-1))
  }
</script>

<div class="row channel-header">
  <div class="strip-picker">
    <button class="icon" aria-label="Back to mixer" onclick={()=>ui.page='Mixer'}><ArrowLeft size={17}/></button>
    <select aria-label="Selected strip" value={id} onchange={e=>move(e.currentTarget.value)}>
      {#each strips as strip}<option value={strip}>{label(strip)} · {name(strip)}</option>{/each}
    </select>
    <button class="icon" aria-label="Previous strip" onclick={()=>move(strips[(index+strips.length-1)%strips.length])}><ChevronLeft size={18}/></button>
    <button class="icon" aria-label="Next strip" onclick={()=>move(strips[(index+1)%strips.length])}><ChevronRight size={18}/></button>
  </div>
  {#if channel && ['operator','admin'].includes(mixer.session.role)}
    {#key id+'-'+edits.revision}<Processing {id}/>{/key}
  {/if}
  <div class="line mini-strip">
    <small>{label(id)}</small><h2>{name(id)}</h2>
    <div class="led"><i style:width={clamp(1+(levels(id)[0]??-90)/60)*100+'%'}></i></div>
    <code>{signed(db(number(mixPath(id,0,'fader'))))} dB</code>
    <div class="line actions">
      {#if !dcas.includes(id)}<Param path={soloPath(id)} label="Solo"/>{/if}
      <Param path={mixPath(id,0,'on')} label="Channel on"/>
    </div>
  </div>
</div>

<div role="tablist" aria-label="Channel sections">
  {#each options as tab,i}
    <button role="tab" id={'channel-tab-'+tab} aria-controls={'channel-panel-'+tab}
      aria-selected={mode===tab} tabindex={mode===tab?0:-1}
      onclick={()=>ui.detail=tab} onkeydown={e=>navigateTabs(e,i)}>{tab}</button>
  {/each}
</div>

{#key id}
  {#each options as tab}
    <div role="tabpanel" id={'channel-panel-'+tab} aria-labelledby={'channel-tab-'+tab} hidden={mode!==tab}>
      {#if mode===tab}{@render detail()}{/if}
    </div>
  {/each}
{/key}

{#snippet detail()}
  {#if mode==='Config'}
    {const ch = $derived(Number(id.split('/').pop()))}
    {const one = $derived(ch%2?ch:ch-1)}
    <div class="grid">
      <section class="card">
        <h2>Strip</h2>
        <input aria-label="Strip name" maxlength={12} value={mixer.values[id+'/config/name']??''}
          disabled={!writable()||!defined(id+'/config/name')}
          onchange={e=>set(id+'/config/name',e.currentTarget.value)}
          onkeydown={e=>{if(e.key==='Enter') e.currentTarget.blur()}}/>
        <div class="line">
          {#each palette as color,i}
            <button class={['swatch', { chosen: number(id+'/config/color')%8===i }]} style:background={color}
              aria-label={'Color '+i} disabled={!writable()||!defined(id+'/config/color')} onclick={()=>set(id+'/config/color',i)}></button>
          {/each}
        </div>
        <div class="line">
          {#if defined(id+'/mix/lr')}<Param path={id+'/mix/lr'} label="Main LR" {warning}/>{/if}
          {#if channel || buses.includes(id)}
            <Param path={'/config/'+(channel?'ch':'bus')+'link/'+one+'-'+(one+1)}
              label={'Link '+one+' + '+(one+1)} warning="Change stereo link? This can overwrite settings on both strips."
              disabled={Boolean(mixer.profile?.loops?.length)}/>
          {/if}
          {#if channel}<Param path={id+'/preamp/invert'} label="Invert polarity"/>{/if}
        </div>
        {#if channel}
          <div class="line">
            <Param path={id+'/automix/group'} label="Automix" options={['Off','X','Y']} {warning}/>
            <Control path={id+'/automix/weight'} label="Weight" caption="Weight"/>
          </div>
        {/if}
      </section>
      {#if channel}
        <section class="card">
          <h2>Input {input || '—'}</h2>
          <div class="line">
            {#if input>=1 && input<=16}
              {#key head}
                {#if lineInput}
                  <Control path={head+'/gain'} label="Line trim" caption="Line trim" steps={65}
                    format={n=>signed(n*32-12)+' dB'}
                    warning={'Change line trim on input '+input+'? This affects every channel using this input.'+(linkedTrim?' '+linkNotice:'')}/>
                {:else}
                  <Control path={head+'/gain'} label="Gain" caption="Gain"
                    warning="Change hardware input gain? This affects every channel using this preamp."/>
                  {#if defined(head+'/phantom')}
                    <Param path={head+'/phantom'} label="+48 V"
                      warning="Change phantom power on this physical input? Check connected equipment and mute outputs first."/>
                  {/if}
                {/if}
              {/key}
            {/if}
            <Control path={id+'/preamp/hpf'} label="Low cut frequency" caption="Frequency" format={n=>hz(20*10**n)}/>
            <Param path={id+'/preamp/hpon'} label="Low cut"/>
          </div>
          {#if lineInput}
            <p>Digital trim adjusts the line input from −12 to +20 dB in 0.5 dB steps.</p>
            {#if linkedTrim}<p><strong>{linkNotice}</strong></p>{/if}
          {:else if input}
            <p>Gain is the normalized hardware control. Phantom power requires muted main, aux and monitor outputs.</p>
          {/if}
        </section>
      {/if}
      {#if defined(id+'/grp/dca')}
        <section class="card">
          <h2>Groups</h2>
          {#each ['dca','mute'] as group}
            {const path = $derived(id+'/grp/'+group)}
            <div class="line">
              <h3>{group}</h3>
              {#each seq(4) as n}
                {const mask = $derived(1<<(n-1))}
                <button disabled={!defined(path)||!writable()} aria-label={group+' '+n} class={[{ enabled: number(path)&mask }]} onclick={()=>set(path,number(path)^mask)}>{n}</button>
              {/each}
            </div>
          {/each}
        </section>
      {/if}
      {#if defined(id+'/insert/sel')}
        <section class="card">
          <h2>Insert</h2>
          <div class="line">
            <Param path={id+'/insert/sel'} label="Processor" options={id==='/lr'?['Off','FX 1','FX 2','FX 3','FX 4']:['Off','FX 1 A','FX 1 B','FX 2 A','FX 2 B','FX 3 A','FX 3 B','FX 4 A','FX 4 B']} {warning}/>
            <Param path={id+'/insert/on'} label="Insert" {warning}/>
          </div>
        </section>
      {/if}
      {#if dcas.includes(id)}
        <section class="card"><h2>Members</h2><div class="line">
          {#each [...sources,...buses,...effects] as member}
            {const mask = $derived(1<<(ch-1))}
            {const path = $derived(member+'/grp/dca')}
            <button class={[{ enabled: number(path)&mask }]} disabled={!defined(path)||!writable()} onclick={()=>set(path,number(path)^mask)}>{name(member)}</button>
          {/each}
        </div></section>
      {/if}
    </div>
  {:else if mode==='EQ'}
    {const rta = $derived([...sources,...buses,...effects,'/lr'].indexOf(id))}
    {const matched = $derived(number('/-stat/rta/source',-1)===rta)}
    <section class="card">
      <div class="row">
        <div class="line"><h2>Equalizer</h2><Param path={id+'/eq/on'} label="EQ"/></div>
        {#if output}<Param path={id+'/eq/mode'} label="Mode" options={['Parametric','Graphic','True EQ']}/>{/if}
        <button class={[{ enabled: matched }]} disabled={!writable() || !defined('/-stat/rta/source')} onclick={()=>set('/-stat/rta/source',rta)}>
          {matched?'RTA linked':'Use as RTA source'}
        </button>
      </div>
      {#if !eqMode}
        <div class="graph"><EqGraph {id} bind:band spectrum={matched}/></div>
        <div class="row">
          <div class="line">
            <h3>Band</h3>
            {#each seq(output?6:4) as n}<button class={[{ enabled: n===activeBand }]} onclick={()=>band=n}>{n}</button>{/each}
          </div>
          <Param label="Filter" path={bandPath+'type'} options={['Low cut','Low shelf','PEQ','VEQ','High shelf','High cut']}/>
          <div class="line">
            <Control path={bandPath+'f'} label="Frequency" caption="Frequency" format={n=>hz(freq(n))}/>
            <Control path={bandPath+'g'} label="EQ gain" caption="Gain" format={gain} neutral={.5}/>
            <Control path={bandPath+'q'} label="Q" caption="Q" format={n=>q(n).toFixed(2)}/>
          </div>
        </div>
        <small>Estimated EQ curve · Drag nodes to adjust frequency and gain. The analyzer source is shared across devices.</small>
      {:else}
        <div class="geq">
          {#each geq as f}
            {const path = $derived(id+'/geq/'+f)}
            <label>
              <small>{f}</small>
              <input aria-label={f+' Hz'} type="range" min={0} max={1} step={1/120} value={number(path,.5)}
                disabled={!defined(path)||!writable()} onchange={e=>set(path,e.currentTarget.valueAsNumber)}/>
              <small>{signed(number(path)*30-15)}</small>
            </label>
          {/each}
        </div>
      {/if}
    </section>
  {:else if mode==='Comp' || gate}
    <section class="card">
      <div class="row">
        <div class="line"><h2>{gate?'Gate':'Dynamics'}</h2><Param label="Enabled" path={proc+'on'}/></div>
        <div class="line">
          <Param label="Mode" path={proc+'mode'} options={gate?['Gate','Expander 2:1','Expander 3:1','Expander 4:1','Duck']:['Compressor','Expander']}/>
          {#if !gate}
            <Param label="Ratio" path={proc+'ratio'} options={ratios.map(n=>n+':1')}/>
            <Param label="Detector" path={proc+'det'} options={['Peak','RMS']}/>
            <Param label="Envelope" path={proc+'env'} options={['Linear','Logarithmic']}/>
            <Param label="Auto" path={proc+'auto'}/>
          {/if}
        </div>
      </div>
      <div class="transfer">
        <svg viewBox="0 0 100 100" preserveAspectRatio="none" aria-label="Estimated transfer curve">
          <path d="M0 100L100 0" stroke="#616c78" stroke-dasharray="4 4" vector-effect="non-scaling-stroke"/>
          <polyline fill="none" stroke="#59e5ca" stroke-width="2.5" vector-effect="non-scaling-stroke"
            points={Array.from({length:101},(_,i)=>i+','+(-curve((i-100)*.8)/.8)).join(' ')}/>
          <line x1={100+threshold/.8} x2={100+threshold/.8} y1="0" y2="100" stroke="#ffd28c" vector-effect="non-scaling-stroke"/>
        </svg>
        <small>Gain reduction · {reduction==null?'—':signed(reduction)+' dB'}</small>
      </div>
      <div class="controls">
        <Control label="Threshold" caption="Threshold" path={proc+'thr'} format={n=>signed((n-1)*(gate?80:60))+' dB'}/>
        <Control label="Attack" caption="Attack" path={proc+'attack'} format={n=>timing(n*120)}/>
        <Control label="Hold" caption="Hold" path={proc+'hold'} format={n=>timing(.02*100000**n)}/>
        <Control label="Release" caption="Release" path={proc+'release'} format={n=>timing(5*800**n)}/>
        {#if gate}
          <Control label="Range" caption="Range" path={proc+'range'} format={n=>signed(3+n*57)+' dB'}/>
        {:else}
          <Control label="Knee" caption="Knee" path={proc+'knee'} format={n=>(n*5).toFixed(1)}/>
          <Control label="Makeup" caption="Makeup" path={proc+'mgain'} format={n=>signed(n*24)+' dB'}/>
          <Control label="Mix" caption="Mix" path={proc+'mix'}/>
        {/if}
      </div>
      <div class="line">
        <Param label="Sidechain" path={proc+'keysrc'} options={['Self',...[...channels,...buses].map(name)]}/>
        <Param label="Filter" path={proc+'filter/on'}/>
        <Param label="Type" path={proc+'filter/type'} options={['LC6','LC12','HC6','HC12','1.0','2.0','3.0','5.0','10.0']}/>
        <Control label="Key frequency" caption="Frequency" path={proc+'filter/f'} format={n=>hz(freq(n))}/>
      </div>
    </section>
  {:else}
    <div class="grid">
      {#each [...buses,...effects] as dest,i}
        {const path = $derived(id+'/mix/'+pad(i+1)+'/')}
        <section class="card">
          <h2>{name(dest)}</h2>
          <div class="line">
            {#if number(path+'tap')===5}
              <Param path={path+'grpon'} label="Group" {warning}/>
            {:else}
              <Control path={path+'level'} label={name(dest)+' level'} caption="Level" format={level}/>
            {/if}
            {#if defined(path+'pan')}<Control path={path+'pan'} label={name(dest)+' pan'} caption="Pan" neutral={.5} format={panText}/>{/if}
            <Param path={path+'tap'} label="Tap" options={i<6?taps:taps.slice(0,5)} {warning}/>
          </div>
        </section>
      {/each}
    </div>
  {/if}
{/snippet}

<style>
  .channel-header{flex:none}
  .strip-picker{display:flex;align-items:center;gap:8px;flex:0 1 320px;min-width:0}
  .strip-picker select{flex:1}
  .mini-strip{flex:1 1 470px;border-radius:8px;padding:8px 13px;background:#1e242b}
  .mini-strip code{flex:0 0 9ch;white-space:nowrap;text-align:right}
  .actions{margin-left:auto}
  [role=tablist]{display:flex;flex:none;border-bottom:1px solid var(--line)}
  [role=tab]{min-height:44px;background:transparent;border:none;border-radius:0;color:#b8c2ce;padding:0 22px;font-size:13px}
  [role=tab][aria-selected=true]{color:var(--cyan);box-shadow:inset 0 -3px var(--cyan);background:linear-gradient(transparent,#50d9c411)}
  [role=tab]:focus-visible{outline-offset:-3px}
  @media(max-width:600px){
    .strip-picker{flex-grow:1}
    [role=tab]{flex:1;padding:0 3px}
  }
  .led{flex:1;background:#0c1012;height:6px;min-width:35px;mask:repeating-linear-gradient(90deg,black 0 4px,transparent 4px 5px)}
  .led i{display:block;height:100%;background:#56e7ae}
  .swatch{min-height:26px;width:26px;border-radius:6px}
  .swatch.chosen{box-shadow:0 0 0 2px #121519,0 0 0 4px #eff4f7}
  .graph{height:clamp(190px,33dvh,460px);margin:10px 18px 22px 28px}
  .geq{display:flex;gap:5px;overflow-x:auto}
  .geq label{display:flex;flex-direction:column;align-items:center;gap:6px;width:33px;flex-shrink:0}
  .geq input{height:235px;writing-mode:vertical-lr;direction:rtl;accent-color:var(--cyan)}
  .geq small{font-size:10px}
  .transfer{position:relative;background:linear-gradient(to right,#313942 1px,transparent 1px),linear-gradient(to bottom,#313942 1px,transparent 1px),#101419;background-size:10% 12.5%;height:clamp(160px,24dvh,320px)}
  .transfer svg{width:100%;height:100%}
  .transfer small{position:absolute;top:10px;left:12px;color:#a8e9df;font:500 12px var(--mono)}
</style>
