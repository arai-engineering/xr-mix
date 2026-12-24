<script lang="ts">
  import { LogOut, UserRound } from '@lucide/svelte'
  import { leave, mixer, roleNames, ui } from './mixer.svelte'

  function signOut() {
    if (confirm('Leave this session in all tabs for this address? You’ll need a new code to reconnect.')) void leave()
  }
</script>

<div class="row identity">
  <div class="line">
    <UserRound size={16}/>
    <strong>{mixer.session.name}</strong>
    {#if mixer.session.role!=='admin'}<span>{roleNames[mixer.session.role]}</span>{/if}
  </div>
  <div class="line">
    <button disabled={ui.locked} onclick={()=>ui.joining=true}>Enter a code</button>
    {#if mixer.session.id!=='demo'}
      <button disabled={ui.locked} onclick={signOut}><LogOut size={14}/>Leave session</button>
    {/if}
  </div>
</div>

<style>
  .identity{min-width:0}
  .line{min-width:0}
  strong{overflow-wrap:anywhere;font-size:13px}
  span{font-size:12px;color:var(--cyan)}
</style>
