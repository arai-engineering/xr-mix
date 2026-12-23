<script lang="ts">
  import { defined,number,set,toggle,writable } from './mixer.svelte'
  let {path,label,options,warning,disabled=false}: {
    path:string, label:string, options?:string[], warning?:string, disabled?:boolean
  } = $props()
</script>
{#if options}
  <label>
    {label}
    <select aria-label={label} disabled={disabled || !writable() || !defined(path)} value={number(path,-1)}
      onchange={e=>{
        const next=Number(e.currentTarget.value)
        e.currentTarget.value=String(number(path))
        set(path,next,warning)
      }}>
      {#if !defined(path)}<option value="-1">—</option>{/if}
      {#each options as option,i}
        <option value={i}>{option}</option>
      {/each}
    </select>
  </label>
{:else}
  <button class={[{ enabled: Boolean(number(path)) }]} disabled={disabled || !writable() || !defined(path)}
    aria-pressed={Boolean(number(path))} onclick={()=>toggle(path,warning)}>{label}</button>
{/if}
<style>
  label{display:flex;flex-direction:column;gap:6px;font-size:11px;font-weight:550;color:#aab4bf;min-width:0}
  select{max-width:100%;color:#e0e8ee}
</style>
