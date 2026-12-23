<script lang="ts">
  import {channels,color,defined,levels,mixPath,name,number,soloPath,toggle,ui,writable,select,label,dcas,effects,panText,buses,pad,seq} from './mixer.svelte'
  import Control from './Control.svelte'
  import Meter from './Meter.svelte'
  import EqGraph from './EqGraph.svelte'
  import { AudioLines, Link2 } from '@lucide/svelte'

  let {id,master=false,send=0}: {id:string,master?:boolean,send?:number} = $props()
  let tint = $derived(color(id))
  let sendPath = $derived(id+'/mix/'+pad(send))
  let subgroup = $derived(send && number(sendPath+'/tap')===5)
  let group = $derived(sendPath+'/grpon')
  let mutedBy = $derived(seq(4).filter(n=>(
    (number(id+'/grp/mute')&(1<<(n-1))) && number('/config/mute/'+n)) || (
    (number(id+'/grp/dca')&(1<<(n-1))) && !number('/dca/'+n+'/on',1))))
  let fader = $derived(mixPath(id,send,'fader'))
  let mute = $derived(mixPath(id,0,'on'))
  let solo = $derived(soloPath(id))
  let pan = $derived(mixPath(id,send,'pan'))
  let stereo = $derived(!send || (send%2 && number('/config/buslink/'+send+'-'+(send+1))))
  let title = $derived(name(id))
  let index = $derived(channels.indexOf(id)+1)
  let pair = $derived(index || buses.indexOf(id)+1)
  let linked = $derived(pair && number('/config/'+(index?'ch':'bus')+'link/'+(pair%2?pair:pair-1)+'-'+(pair%2?pair+1:pair)))
  let mixerOnly = $derived(dcas.includes(id) || effects.includes(id))
  let meters = $derived(levels(id))
  let status = $derived(defined(mute) && !number(mute))
  let target = $derived(send ? title+' send '+send : title)
</script>
<article class={['strip', { master, selected: ui.selected===id }]} aria-label={label(id)} style:--strip={tint}>
  <button class="scribble" title={'Edit '+title} onclick={() => select(id,mixerOnly?'Config':'EQ')}>
    <span>{index ? String(index).padStart(2,'0') : id==='/lr'?'MASTER':label(id)}{#if linked}<Link2 size={12}/>{/if}</span>
    <strong>{title}</strong>
  </button>
  <div class="process">
    {#if !mixerOnly}
      <button class="eq" aria-label={'EQ for '+title} onclick={() => select(id,'EQ')}>
        <EqGraph {id} mini {tint}/>
      </button>
    {:else}
      <button class="eq role" onclick={() => select(id,'Config')}><AudioLines size={17}/>{dcas.includes(id)?'DCA':'FX'}</button>
    {/if}
    <div class="proc">
      {#each [['Gate','gate'],['Comp','dyn']] as [caption,key]}
        {const path = $derived(id+'/'+key+'/on')}
        <button class={[{ running: number(path) }]} disabled={!defined(path)}
          aria-label={caption+' for '+title} onclick={() => select(id,caption)}>{caption}</button>
      {/each}
    </div>
  </div>
  <div class="balance">
    {#if stereo && defined(pan)}
      <span>L</span>
      <Control path={pan} label={target+' pan'} kind="pan" neutral={0.5} format={panText} {tint}/>
      <span>R</span>
    {:else}<span>{send?'SEND':label(id)}</span>{/if}
  </div>
  <div class="channel">
    <div class="pot">
      {#if subgroup}
        <div class="group">
          <small>Subgroup</small>
          <button class={{enabled:number(group)}} disabled={!writable() || !defined(group)}
            onclick={()=>toggle(group,'Change subgroup assignment?')}>{number(group)?'In':'Out'}</button>
        </div>
      {:else}
        <Control path={fader} label={target+' level'} kind="fader" neutral={0.75} {tint}/>
      {/if}
    </div>
    <div class={['meters', { stereo: meters.length>1 }]}>
      {#each (meters.length ? meters : [undefined]) as level}<Meter {level}/>{/each}
    </div>
  </div>
  <div class="switches">
    <button class={['solo', { on: number(solo) }]} disabled={!writable() || !defined(solo)}
      aria-label={'Solo '+title} aria-pressed={Boolean(number(solo))} onclick={() => toggle(solo)}>Solo</button>
    <button class={['mute', { on: status, inherited: !status && mutedBy.length }]} disabled={Boolean(send) || !writable() || !defined(mute)}
      aria-label={'Mute '+title} aria-pressed={status} title={send?'Channel mute is global. Return to Main LR to change it.':mutedBy.length?'Muted by a group or DCA':''} onclick={() => toggle(mute)}>Mute</button>
  </div>
</article>

<style>
  .strip{min-height:0;min-width:0;flex:1;display:flex;flex-direction:column;align-items:stretch;gap:clamp(7px,1.25dvh,15px);padding:0 clamp(6px,.78vw,16px) clamp(9px,1.4dvh,15px);background:linear-gradient(90deg,#ffffff06,#fff0 7%,#fff0 96%,#0001),linear-gradient(#2c3138 0%,#252a30 43%,#1d2126 100%);box-shadow:inset 1px 0 #ffffff0f,inset -1px 0 #0009;border-radius:6px;overflow:hidden;position:relative}
  .strip.master{background:linear-gradient(165deg,#343b44,#2a3038 50%,#252a31);flex-shrink:0}
  .selected{box-shadow:inset 0 0 0 1px color-mix(in srgb,var(--strip) 70%,transparent)}
  .scribble{display:flex;flex-direction:column;align-items:flex-start;justify-content:center;gap:3px;min-height:clamp(45px,7dvh,67px);overflow:hidden;border:0;border-top:4px solid var(--strip);border-radius:0;margin:0 calc(-1 * clamp(6px,.78vw,16px));background:linear-gradient(color-mix(in srgb,var(--strip) 17%,#242930),color-mix(in srgb,var(--strip) 7%,#20262c));box-shadow:0 1px #ffffff0c,0 2px 3px #0002;padding:0 clamp(9px,1vw,17px)}
  .scribble:hover{background:color-mix(in srgb,var(--strip) 18%,#252930)}
  .scribble span{font:500 11px var(--mono);text-transform:uppercase;display:flex;gap:7px;align-items:center;color:var(--strip);letter-spacing:1px;line-height:1}
  .scribble strong{font-size:clamp(13px,1.14vw,18px);font-weight:620;letter-spacing:-.4px;white-space:nowrap;overflow:hidden;text-overflow:ellipsis;max-width:100%;color:#f5f8fb;line-height:1.25}
  .process{display:flex;flex-direction:column;gap:6px}
  .eq{display:block;height:clamp(30px,5.3dvh,57px);padding:0;box-shadow:0 1px #ffffff17,inset 0 1px 4px #0006;background:#13171b;border:1px solid #111418;overflow:hidden;border-radius:3px}
  .eq:hover{border-color:var(--strip)}
  .eq.role{display:flex;color:var(--strip)}
  .proc{display:flex;gap:4px}
  .proc button{font-size:clamp(8px,.72vw,11px);font-weight:600;min-height:21px;padding:2px;flex:1;background:#202428;border:1px solid #171a1e;border-radius:3px;color:#99a3ae;gap:4px;text-transform:uppercase}
  .proc button:before{content:'';width:4px;height:4px;background:#515965;border-radius:50%}
  .proc button.running{color:#daf4e9}
  .proc button.running:before{background:#74edbd;box-shadow:0 0 5px #60e7b6aa}
  .balance{display:flex;align-items:center;justify-content:center;gap:7%;min-height:clamp(41px,5.6dvh + 7px,60px)}
  .balance span{color:#8f98a2;font:500 10px var(--mono)}
  .channel{flex:1;min-height:0;display:flex;gap:clamp(6px,1vw,17px);align-items:stretch;justify-content:center;padding:0 2px}
  .pot{flex:1;min-width:0;max-width:94px}
  .meters{display:flex;flex-shrink:0;gap:2px;margin:6px 0 28px;background:#0d1013;border-radius:4px;box-shadow:inset 0 2px 4px #0007,0 1px #ffffff16;padding:4px 3px;width:clamp(14px,1.15vw,19px)}
  .meters.stereo{width:clamp(20px,1.85vw,33px)}
  .group{height:100%;display:flex;flex-direction:column;justify-content:center;align-items:center;gap:7px}
  .group small{font-size:10px}
  .switches .inherited{color:#ff9087;box-shadow:inset 0 0 0 1px #ff706a}
  .switches{display:grid;grid-template-columns:repeat(2,minmax(0,1fr));gap:5px}
  .switches button{min-height:clamp(32px,4.7dvh,47px);border:1px solid #101316;border-radius:5px;color:#c5cdd5;box-shadow:inset 0 1px #ffffff24,inset 0 -2px #14161970,0 2px 2px #0005;background:linear-gradient(#424851,#333940);font-size:clamp(9px,.8vw,13px);padding:0;font-weight:720;letter-spacing:.3px;text-transform:uppercase}
  .switches button:not(:disabled):hover{filter:brightness(1.2)}
  .switches .on{background:linear-gradient(#ff7168,#eb4d4a);box-shadow:inset 0 1px #ffa6a1,0 0 12px #fb505047;color:#400b0d}
  .switches .solo.on{background:linear-gradient(#ffda79,#edae40);box-shadow:inset 0 1px #ffefac,0 0 12px #faaf4c35;color:#3a2805}
  @media(max-width:950px){.proc button:before{display:none}.proc button.running{color:var(--cyan)}.switches{grid-template-columns:1fr}}
  @media(max-height:660px){.proc{display:none}.strip{gap:6px}}
  @media(max-height:550px){.process,.balance{display:none}.switches{grid-template-columns:1fr 1fr}.meters{margin-bottom:21px}.scribble{min-height:38px;gap:0}}
  @media(max-height:420px){.strip{gap:3px;padding-bottom:4px}.switches button{min-height:25px}}
</style>
