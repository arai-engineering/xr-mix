<script lang="ts">
  import { Download, Upload } from '@lucide/svelte'
  import { command, mixer, notify, writable, type Values } from './mixer.svelte'

  let { load }:{load:(name:string)=>Promise<void>}=$props()
  let input=$state<HTMLInputElement>()
  let title=$state('')
  let busy=$state(false)
  let preview=$state<{backup:unknown,values:Values,excluded:string[],file:string}>()
  const changed=$derived(preview ? Object.entries(preview.values).filter(([path,v])=>{
    const current=mixer.values[path]
    return typeof v==='number' && typeof current==='number'?Math.fround(current)!==Math.fround(v):current!==v
  }) : [])

  async function download() {
    const data=await command({action:'backup'})
    if(!data) return
    const a=document.createElement('a')
    a.href=URL.createObjectURL(new Blob([JSON.stringify(data,null,2)],{type:'application/json'}))
    a.download='xr-mix-backup-'+(data.demo?'demo-':'')+new Date().toISOString().replace(/[:.]/g,'-')+'.json'
    a.click()
    setTimeout(()=>URL.revokeObjectURL(a.href),1000)
  }

  async function inspect() {
    preview=undefined
    const file=input?.files?.[0]
    if(!file) return
    busy=true
    try {
      if(file.size>1024*1024) throw new Error()
      // Only send settings, even if a CLI backup also includes host metadata.
      const {model,demo,values}=JSON.parse(await file.text())
      const backup={model,demo,values}
      const review=await command({action:'review_backup',backup})
      if(review){
        preview={backup,values:review.values,excluded:review.excluded,file:file.name}
        title=''
      }
    } catch { notify('Choose an XR Mix backup JSON file up to 1 MB.',true) }
    finally { if(input) input.value=''; busy=false }
  }

  async function recover() {
    if(!preview || busy) return
    busy=true
    try {
      const name=title.trim()
      if(await command({action:'recover',name,backup:preview.backup},'Scene saved. Review before recall.')){
        preview=undefined
        await load(name)
      }
    } finally { busy=false }
  }
</script>

<details class="card">
  <summary>Backup and recovery</summary>
  <p>Keep this file private. It includes known mixer settings and slot names. It cannot restore hardware slot contents.</p>
  <div class="line">
    <button disabled={!writable()} onclick={download}><Download size={15}/>Download backup</button>
    <input hidden type="file" aria-label="Backup JSON" accept=".json" bind:this={input} onchange={inspect}/>
    <button disabled={!writable() || busy} onclick={()=>input?.click()}><Upload size={15}/>Review backup</button>
  </div>
  {#if preview}
    <p>{preview.file} · {Object.keys(preview.values).length} compatible settings · {changed.length} differences</p>
    <p>Save a new scene, then select changes to recall. Headamps, phantom power, routing, links, FX slots and recorder controls stay unchanged.</p>
    <details>
      <summary>Excluded settings ({preview.excluded.length})</summary>
      <div class="list">{#each preview.excluded as path}<div><code>{path}</code></div>{/each}</div>
    </details>
    <form class="line" onsubmit={e=>{e.preventDefault();void recover()}}>
      <input placeholder="New scene name" aria-label="Recovery scene name" maxlength={80} bind:value={title}/>
      <button disabled={!writable() || busy || !title.trim() || mixer.scenes.includes(title.trim())}>Create recovery scene</button>
      <button type="button" disabled={busy} onclick={()=>preview=undefined}>Cancel</button>
    </form>
  {/if}
</details>
