<script lang="ts">
  import { Download, FolderOpen, ArrowRight, Activity } from '@lucide/svelte'
  import { api, buses, channels, effects, hz, mixer, name, pad, signed, sources, ui } from './mixer.svelte'
  import HistoryPlot from './HistoryPlot.svelte'

  type Reading=number|null
  type Bank={
    status:'ready'|'collecting'|'missing'|'stale'|'unknown'
    coverage_pct:number,frames:number,age_ms:Reading
  }
  type Report={
    connected:boolean,demo:boolean,model:string,epoch:number,generation:number,seconds:number
    banks:Record<'levels'|'dynamics'|'spectrum'|'detail',Bank>
    inputs:{
      channel:number,name:string,input_source:Reading,peak_dbfs:Reading,previous_peak_dbfs:Reading,typical_dbfs:Reading,
      series_dbfs:Reading[],reduction_db:Reading,gate_pct:Reading
    }[]
    detail:{channel:Reading,meters_db:number[]|null}
    spectrum:{
      source:Reading,post_eq:boolean|null,detector:'Peak'|'RMS'|null,bins_db:Reading[],
      peaks:{bin:number,hz:number,persistence_pct:number,prominence_db:number}[]
    }
    findings:{code:string,channel:Reading,severity:'warning'|'info',confidence:'measured'|'inferred',
      evidence:string,advice:string,limitation:string}[]
    review_options?:{channel:number,evidence:string,suggestion:string,limitation:string}[]
    limitations:string[]
  }
  const bankNames={levels:'Levels',dynamics:'Dynamics',spectrum:'Spectrum',detail:'Channel detail'}
  const bankKeys=Object.keys(bankNames) as (keyof typeof bankNames)[]
  const sourceIds=[...sources,...buses,...effects,'/lr']
  const dB=(v:Reading)=>v==null?'—':signed(v)
  const amount=(v:Reading,unit:string)=>v==null?'—':v.toFixed(1)+unit
  function sourceName(n:Reading){
    if(n===32) return 'Monitor'
    return n!=null && sourceIds[n]?name(sourceIds[n]):'Unknown source'
  }

  let seconds=$state(15)
  let selected=$state(Math.max(1,channels.indexOf(ui.selected)+1))
  let picker=$state<HTMLSelectElement>()
  let snapshot=$state.raw<Report>()
  let received=$state('')
  let failed=$state(false)
  let focused=$state(false)
  const active=$derived(ui.online && mixer.connected)
  // Edits and meter resets can invalidate evidence before the next poll.
  // Check the websocket generation here so fader drags don't trigger extra requests.
  const report=$derived(snapshot?.generation===mixer.generation?snapshot:undefined)
  const current=$derived(report?.inputs.find(c=>c.channel===selected))
  const spectrum=$derived(report?.spectrum)
  const findings=$derived(report?.findings.filter(f=>!focused || f.channel===selected || f.channel===null)??[])
  const options=$derived(report?.review_options?.filter(o=>!focused || o.channel===selected)??[])

  // Keep only the measurements used for comparison. File content must never
  // supply findings, advice, commands or fields in a subsequent export.
  type Sample=Pick<Report['inputs'][number],'channel'|'name'|'input_source'|'peak_dbfs'|'typical_dbfs'|'reduction_db'>
  type Baseline={received:string,inputs:Sample[]}
  let baseline=$state.raw<Baseline>()
  let file=$state<HTMLInputElement>()
  let issue=$state('')
  let readId=0
  const saved=$derived(baseline?.inputs[selected-1])
  const meter=(v:Reading):v is number=>typeof v==='number' && v>=-128 && v<128
  const reduction=(v:Reading):v is number=>typeof v==='number' && v>=0 && v<=128
  const patch=(v:Reading):v is number=>v!==null && Number.isInteger(v) && v>=0 && v<16
  const validLevels=(s:Sample)=>meter(s.peak_dbfs) && meter(s.typical_dbfs) && s.typical_dbfs<=s.peak_dbfs
  const ready=(bank:Bank,duration:number)=>bank?.status==='ready' &&
    typeof bank.coverage_pct==='number' && bank.coverage_pct>=90 && bank.coverage_pct<=100 &&
    Number.isSafeInteger(bank.frames) && bank.frames>=duration*9 &&
    bank.age_ms!==null && Number.isInteger(bank.age_ms) && bank.age_ms>=0 && bank.age_ms<1000
  const delta=(live:Reading,prior:Reading)=>live===null || prior===null?'—':signed(live-prior)+' dB'

  function clearBaseline(){
    readId++
    baseline=undefined
    issue=''
  }
  async function compare(){
    const doc=file?.files?.[0]
    if(!doc || !file || !report) return
    file.value=''
    clearBaseline()
    const request=readId
    if(doc.size>1_000_000){
      issue='Choose an Insights JSON file up to 1 MB.'
      return
    }
    try {
      const text=await doc.text()
      if(request!==readId || !report) return
      const data:Report & {received_at:string}=JSON.parse(text)
      if(typeof data.received_at!=='string' || new Date(data.received_at).toISOString()!==data.received_at ||
        typeof data.model!=='string' || !data.model.trim() || typeof data.demo!=='boolean' ||
        data.connected!==true || ![15,30,60].includes(data.seconds) ||
        !Array.isArray(data.inputs) || data.inputs.length!==channels.length) throw Error()
      if(data.model!==report.model || data.demo!==report.demo || data.seconds!==report.seconds){
        issue='Choose a report from the same model, demo or live mode and time window.'
        return
      }
      if(!ready(data.banks.levels,data.seconds)){
        issue='The saved report needs a ready level bank with sufficient readings.'
        return
      }
      const dynamics=ready(data.banks.dynamics,data.seconds)
      const inputs=data.inputs.map((s,i)=>{
        if(s.channel!==i+1 || typeof s.name!=='string' || !s.name.trim() ||
          (s.input_source!==null && !patch(s.input_source)) || !validLevels(s) ||
          (s.reduction_db!==null && (!dynamics || !reduction(s.reduction_db)))) throw Error()
        const {channel,name,input_source,peak_dbfs,typical_dbfs,reduction_db}=s
        return {channel,name,input_source,peak_dbfs,typical_dbfs,reduction_db}
      })
      baseline={received:new Date(data.received_at).toLocaleString(),inputs}
    } catch {
      if(request===readId) issue='Invalid report. Choose an exported Insights JSON file with valid meter readings.'
    }
  }

  // Discard requests from earlier windows, connections and sessions.
  $effect(()=>{
    const duration=seconds,epoch=mixer.epoch
    mixer.session.id
    mixer.model
    mixer.demo
    clearBaseline()
    snapshot=undefined
    failed=false
    if(!active) return
    let stopped=false
    let timer:number
    let controller:AbortController
    function clear(){
      snapshot=undefined
      failed=true
    }
    async function refresh(){
      const started=performance.now()
      controller=new AbortController()
      const deadline=window.setTimeout(()=>controller.abort(),2000)
      try {
        const response:Report=await api('analysis?seconds='+duration,undefined,'GET',controller.signal)
        if(stopped) return
        if(!response.connected || response.epoch!==epoch || response.demo!==mixer.demo ||
            response.seconds!==duration || performance.now()-started>2000){
          clear()
        } else {
          snapshot=response
          received=new Date().toISOString()
          failed=false
        }
      } catch {
        if(!stopped) clear()
      } finally {
        clearTimeout(deadline)
      }
      if(!stopped) timer=window.setTimeout(refresh,1000)
    }
    void refresh()
    return ()=>{stopped=true;clearTimeout(timer);controller.abort()}
  })

  function download(){
    if(!report || !active) return
    const a=document.createElement('a')
    const body=JSON.stringify({...report,received_at:received},null,2)
    a.href=URL.createObjectURL(new Blob([body],{type:'application/json'}))
    a.download='xr-mix-'+(report.demo?'demo-':'')+received.replace(/[:.]/g,'-')+'.json'
    a.click()
    setTimeout(()=>URL.revokeObjectURL(a.href),1000)
  }
</script>

<div class="row heading">
  <div class="line"><h1>Insights</h1><small>{mixer.demo?'Simulated meters':'Mixer telemetry'} · Read only</small></div>
  <div class="line">
    <div class="windows" role="group" aria-label="Rolling window">
      {#each [15,30,60] as duration}
        <button class={{enabled:seconds===duration}} aria-pressed={seconds===duration} onclick={()=>seconds=duration}>{duration} s</button>
      {/each}
    </div>
    <input type="file" hidden accept=".json,application/json" aria-label="Baseline file" bind:this={file} onchange={compare}/>
    <button disabled={!active || !report} title="Compare an Insights JSON file locally · up to 1 MB"
      onclick={()=>file?.click()}><FolderOpen size={15}/>Compare report</button>
    <button disabled={!active || !report} onclick={download}><Download size={15}/>Export report</button>
  </div>
</div>

{#if !active || !report}
  <section class="card" role="status">
    {#if !active}Waiting for the mixer to reconnect. Previous readings cleared.
    {:else if failed}Telemetry unavailable. Retrying…
    {:else if snapshot}Synchronizing readings with the mixer…
    {:else}Reading the last {seconds} s…{/if}
  </section>
{:else}
  <div class="summary">
    <section class="card" aria-label="Input history">
      <div class="row">
        <h2>Input history</h2>
        <select aria-label="Inspect input" bind:this={picker} bind:value={selected}>
          {#each report.inputs as item}<option value={item.channel}>{pad(item.channel)} · {item.name}</option>{/each}
        </select>
      </div>
      {#if current}
        <div class="figures">
          <div><small>Peak · dBFS</small><b class={{warning:current.peak_dbfs!=null && current.peak_dbfs>=-3}}>{dB(current.peak_dbfs)}</b></div>
          <div><small>Previous · dBFS</small><b>{dB(current.previous_peak_dbfs)}</b></div>
          <div><small>Median · dBFS</small><b>{dB(current.typical_dbfs)}</b></div>
          <div><small>Reduction · dB</small><b>{amount(current.reduction_db,'')}</b></div>
          <div><small>Gate active</small><b>{amount(current.gate_pct,'%')}</b></div>
        </div>
        <HistoryPlot values={current.series_dbfs} baseline={current.previous_peak_dbfs} {seconds}/>
        <small>Peak per second · dBFS. Stripes indicate missing data. A dashed line marks the preceding {seconds} s peak when available.</small>
      {/if}
    </section>
    <section class="card" aria-label="Meter coverage">
      <div class="row"><h2>Meter coverage</h2><Activity size={17} color="var(--cyan)"/></div>
      {#each bankKeys as key}
        {const bank=$derived(report.banks[key])}
        <div class="quality">
          <div class="row"><strong>{bankNames[key]}</strong><code class={{incomplete:bank.status!=='ready'}}>{bank.status}</code></div>
          <div class="rail"><i style:width={bank.coverage_pct+'%'}></i></div>
          <small>{Math.round(bank.coverage_pct)}% · {bank.frames} frames · {bank.age_ms==null?'No reading':'Last '+bank.age_ms+' ms ago'}</small>
        </div>
      {/each}
    </section>
  </div>

  {#if issue}
    <p role="alert" class="incomplete">{issue}</p>
  {:else if baseline && saved && current}
    <section class="card" aria-label="Saved report comparison">
      <div class="row">
        <h2>Saved report · CH {pad(selected)} · {current.name}</h2>
        <button onclick={clearBaseline}>Clear comparison</button>
      </div>
      {#if !patch(current.input_source) || current.input_source!==saved.input_source || current.name!==saved.name}
        <p class="incomplete">Cannot compare this channel. Both reports need the same input name and a known matching patch.</p>
      {:else if !ready(report.banks.levels,seconds) || !validLevels(current)}
        <p>Waiting for a complete live level window.</p>
      {:else}
        <small>Input {pad(current.input_source+1)} · Current minus saved · {seconds} s · Browser received the saved readings on {baseline.received}</small>
        <div class="figures">
          <div><small>Peak change</small><b>{delta(current.peak_dbfs,saved.peak_dbfs)}</b></div>
          <div><small>Median change</small><b>{delta(current.typical_dbfs,saved.typical_dbfs)}</b></div>
          <div><small>Reduction change · 95th percentile</small>
            <b>{ready(report.banks.dynamics,seconds) && reduction(current.reduction_db)?delta(current.reduction_db,saved.reduction_db):'—'}</b>
          </div>
        </div>
        <small>Matching names and patches cannot verify the same mixer, source, settings or timing. Compare similar passages. This file stays in this tab and has no effect on findings or exports.</small>
      {/if}
    </section>
  {/if}

  <section class="card" aria-label="Findings">
    <div class="row">
      <h2>Findings · {findings.length}</h2>
      <button class={{enabled:focused}} aria-pressed={focused} onclick={()=>focused=!focused}>CH {pad(selected)} + mix only</button>
    </div>
    <div class="findings">
      {#each findings as f}
        <div class={['finding',{caution:f.severity==='warning'}]}>
          <div class="row">
            <h3>{f.channel===null?'Mix':'CH '+pad(f.channel)} · {f.code.replaceAll('_',' ')}</h3>
            <small class={{incomplete:f.confidence!=='measured'}}>{f.confidence==='measured'?'Measured':'Inferred'}</small>
          </div>
          <strong>{f.evidence}</strong>
          <p>{f.advice}</p>
          <small>{f.limitation}</small>
        </div>
      {:else}
        <p>No findings from the available readings. Incomplete measurements cannot rule out problems.</p>
      {/each}
    </div>
    {#if options.length}
      <h2>Listening checks</h2>
      <div class="findings">
        {#each options as option}
          <div class="finding">
            <h3>CH {pad(option.channel)} · {name(channels[option.channel-1])}</h3>
            <strong>{option.evidence}</strong>
            <p>{option.suggestion}</p>
            <small>{option.limitation}</small>
          </div>
        {/each}
      </div>
    {/if}
    <details>
      <summary>How to read this report</summary>
      <p>Measured findings use reported meter values or settings. Inferred findings rely on indirect evidence such as the shared analyzer selection. Neither determines what will sound best.</p>
      <p>The host refreshes a rolling window of meter readings. A dash means insufficient evidence. The median includes quiet periods. Reduction is the 95th percentile of dynamics gain reduction. Gate activity counts intervals with at least 1 dB of gate reduction.</p>
      {#each report.limitations as limitation}<p>{limitation}</p>{/each}
      <p>Export saves this window, its comparison and the findings as JSON, including channel names.</p>
    </details>
  </section>

  <div class="summary">
    <section class="card" aria-label="Spectrum history">
      <div class="row">
        <h2>Spectrum history</h2>
        <button onclick={()=>ui.page='Analyzer'}>Open analyzer <ArrowRight size={14}/></button>
      </div>
      {#if spectrum}
        <div class="line">
          <strong>{sourceName(spectrum.source)}</strong>
          <small>{spectrum.post_eq===null?'Tap unknown':spectrum.post_eq?'Post EQ':'Pre EQ'} · {spectrum.detector??'Detector unknown'} · Shared RTA · Source inferred</small>
        </div>
        {#if spectrum.bins_db.some(v=>v!=null)}
          <HistoryPlot values={spectrum.bins_db} peaks={spectrum.peaks.map(p=>p.bin)}/>
          <small>Median dBFS by band · approximate frequencies. A persistent peak can be an intentional note.</small>
          {#each spectrum.peaks as peak}
            <div class="row"><code>Band {peak.bin+1} · ≈ {hz(peak.hz)}</code>
              <small>{peak.persistence_pct.toFixed(0)}% persistence · {peak.prominence_db.toFixed(1)} dB prominence</small>
            </div>
          {/each}
        {:else}
          <p>Waiting for a stable spectrum. Changing the shared analyzer source, tap or detector starts a new measurement.</p>
        {/if}
      {/if}
    </section>
    <section class="card" aria-label="Channel detail">
      <h2>Channel detail</h2>
      {#if report.detail.channel!==null}
        <strong>Requested CH {pad(report.detail.channel)} · {name(channels[report.detail.channel-1])}</strong>
        <small>These readings follow the shared analyzer. Replies lack channel IDs, so the requested source cannot be verified.</small>
        {#if report.detail.meters_db}
          <div class="meters">
            {#each ['Pre L','Pre R','Gate GR','Comp GR','Post L','Post R','Gate key','Comp key'] as text,i}
              <div><small>{text}</small><code>{dB(report.detail.meters_db[i])}</code></div>
            {/each}
          </div>
          <small>Latest levels in dBFS · gain reduction (GR) in dB</small>
        {:else}<p>Waiting for the detail meters.</p>{/if}
      {:else}
        <p>Channel detail follows the input selected in Analyzer. Inspecting an input here leaves the shared selection unchanged.</p>
      {/if}
    </section>
  </div>

  <section class="card comparison" aria-label="Input comparison">
    <div class="row"><h2>Input comparison</h2><small>Current and preceding {seconds} s windows</small></div>
    <div class="stripes">
      <div class="stripe"><small>Input</small><small>Peak</small><small>Prev.</small><small>Change</small><small>GR</small><small>Gate</small></div>
      {#each report.inputs as item (item.channel)}
        <button class={['stripe',{enabled:item.channel===selected}]}
          aria-label={'Inspect '+pad(item.channel)+' '+item.name}
          aria-pressed={item.channel===selected}
          onclick={()=>{
            selected=item.channel
            picker?.focus({preventScroll:true})
            picker?.scrollIntoView({block:'center'})
          }}>
          <span>{pad(item.channel)} · {item.name}</span>
          <span>{dB(item.peak_dbfs)}</span><span>{dB(item.previous_peak_dbfs)}</span>
          <span>{item.previous_peak_dbfs==null||item.peak_dbfs==null?'—':signed(item.peak_dbfs-item.previous_peak_dbfs)}</span>
          <span>{amount(item.reduction_db,'')}</span><span>{amount(item.gate_pct,'%')}</span>
        </button>
      {/each}
    </div>
    <small>Peaks in dBFS · change and dynamics reduction (GR) in dB · gate activity as a percentage</small>
  </section>
{/if}

<style>
  .summary{display:grid;grid-template-columns:minmax(0,1.9fr) minmax(295px,1fr);gap:14px}
  .windows{display:flex;gap:3px}
  .windows button{padding-inline:10px}
  .heading .line{flex-wrap:wrap}
  .figures,.meters{display:grid;grid-template-columns:repeat(auto-fit,minmax(93px,1fr));gap:10px}
  .figures div,.meters div{display:grid;gap:5px}
  .figures b{font:500 20px var(--mono);letter-spacing:-.4px;color:#dcf7f3}
  .quality{display:grid;gap:5px}
  .rail{height:4px;background:#0f1419}
  .rail i{display:block;height:100%;background:#59cabc}
  .incomplete{color:#f5c27b}
  strong{font-size:13px;font-weight:600;overflow-wrap:anywhere}
  small{line-height:1.45}
  .figures .warning,.caution h3{color:#ffb071}
  .findings{display:grid;gap:8px;grid-template-columns:repeat(auto-fit,minmax(min(345px,100%),1fr))}
  .finding{display:grid;align-content:start;gap:6px;border-left:3px solid #469a99;
    padding:12px 14px;background:#161c22;border-radius:4px;line-height:1.4}
  .caution{border-color:#ffb071}
  .finding p{color:#e4e9ef}
  details{font-size:13px}
  summary{cursor:pointer;color:var(--cyan)}
  details p{margin-top:8px}
  .stripes{display:grid;gap:3px}
  .stripe{display:grid;gap:6px;padding:6px 10px;text-align:right;font:500 12px var(--mono);
    grid-template-columns:minmax(95px,2fr) repeat(5,minmax(0,1fr))}
  .stripe>:first-child{text-align:left;font-family:'Inter Variable',sans-serif;overflow:hidden;text-overflow:ellipsis}
  @media(max-width:1090px){.summary{grid-template-columns:minmax(0,1fr)}}
  @media(max-width:560px){
    .stripe{grid-template-columns:minmax(72px,1fr) repeat(2,42px) 48px;gap:5px;padding:6px;font-size:11px}
    .stripe>:nth-child(n+5){display:none}
    button{min-height:40px}
    .windows button{padding-inline:8px}
  }
</style>
