<script lang="ts">
  import {History,Undo2,Redo2,X} from '@lucide/svelte'
  import {edits, clearEdits, replayEdit, name, mixer, writable} from './mixer.svelte'
  import {equal} from './processing'
  import EditDiff from './EditDiff.svelte'

  let dialog:HTMLDialogElement
  const actions=['undo','redo'] as const
</script>

<button class="icon" aria-label="Mix history" title="Mix history" onclick={()=>dialog.showModal()}><History size={17}/></button>
<dialog bind:this={dialog} aria-label="Mix history">
  <div class="row">
    <h2>Mix history</h2>
    <button class="icon" aria-label="Close mix history" onclick={()=>dialog.close()}><X size={16}/></button>
  </div>
  <p>This tab tracks the last 50 input fader, mute, pan, EQ, gate and compressor edits. Sidechain sources and routing are excluded. Undo and redo change the live mix.</p>
  {#each actions as direction}
    {const edit=$derived(edits[direction].at(-1))}
    {#if edit}
      {const undo=$derived(direction==='undo')}
      {const before=$derived(undo?edit.after:edit.before)}
      {const after=$derived(undo?edit.before:edit.after)}
      {const changed=$derived(!equal(before,mixer.values))}
      <section>
        <div class="row">
          <h3>{undo?'Previous':'Next'} · {name(edit.paths[0].slice(0,6))}</h3>
          <button disabled={!writable() || changed || !!edits.pending} onclick={async()=>{
            if(await replayEdit(direction)===false) dialog.close()
          }}>
            {#if undo}<Undo2 size={15}/>Undo{:else}<Redo2 size={15}/>Redo{/if}
          </button>
        </div>
        <EditDiff {before} {after}/>
        {#if changed && !edits.pending}<small>Waiting for matching values. Check the mix and links before continuing.</small>{/if}
      </section>
    {/if}
  {/each}
  {#if !edits.undo.length && !edits.redo.length}
    <small>No input edits in this tab since connecting or recalling a scene.</small>
  {:else}
    <button disabled={!!edits.pending} onclick={()=>{if(confirm('Forget this tab’s edit history? The mix will stay unchanged.'))clearEdits()}}>Clear history</button>
  {/if}
</dialog>

<style>
  dialog{width:600px}
  section{display:grid;gap:8px}
  section small{color:#ffd28c}
  h3{overflow-wrap:anywhere}
</style>
