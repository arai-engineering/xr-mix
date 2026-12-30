<script lang="ts">
  import { ArrowRight } from '@lucide/svelte'
  import { mixer,number,defined,channels,buses,effects,pad,name,seq,set,writable,select,db,signed } from './mixer.svelte'
  import Param from './Param.svelte'
  import Control from './Control.svelte'
  import Studio from './Studio.svelte'
  import SignalFlow from './SignalFlow.svelte'
  let tab=$state('Inputs')
  const warning='Repatch this signal? Check all connected equipment and monitor levels first.'
  let locked=$derived(Boolean(mixer.profile?.loops?.length))
  let outputs=$derived([...channels.map(name),'USB L','USB R',...seq(4).flatMap(n=>['FX '+n+' L','FX '+n+' R']),...buses.map(name),...effects.map(name),'Main L','Main R'])
  const taps=['Analog','Analog + mute','Input','Input + mute','Pre EQ','Pre EQ + mute','Post EQ','Post EQ + mute','Pre fader','Pre fader + mute','Post fader']
</script>
<div class="row">
  <h1>Routing</h1>
  <div class="line">
    {#each ['Inputs','Outputs','Signal flow','Groups','Monitor','Studio'] as key}
      <button class={[{ enabled: key===tab }]} onclick={()=>tab=key}>{key}</button>
    {/each}
  </div>
</div>
{#if locked}
  <section class="card">
    <h3>External returns · patch locked</h3>
    {#each mixer.profile?.loops??[] as [ret,bus]}
      <div class="line"><strong>{name(bus)}</strong><ArrowRight size={14}/>Aux {bus.split('/').pop()}<ArrowRight size={14}/>Input {ret.split('/').pop()}<ArrowRight size={14}/>{name(ret)}</div>
    {/each}
  </section>
{/if}
{#if tab==='Studio'}
  <Studio/>
{:else if tab==='Signal flow'}
  <SignalFlow {taps}/>
{:else if tab==='Inputs' || tab==='Groups'}
  {const groups = $derived(tab==='Groups')}
  <section class="card">
    <h2>{groups?'DCA and mute assignments':'Physical input → channel'}</h2>
    <div class="matrix">
      <table>
        <thead><tr><th>Channel</th>
          {#each seq(groups?8:16) as n}<th>{groups?(n>4?'M'+(n-4):'D'+n):pad(n)}</th>{/each}
        </tr></thead>
        <tbody>
          {#each channels as id,i}
            <tr><th><button onclick={()=>select(id,'Config')}>{pad(i+1)} · {name(id)}</button></th>
              {#each seq(groups?8:16) as n}
                {const path = $derived(id+(groups?n>4?'/grp/mute':'/grp/dca':'/config/insrc'))}
                {const mask = $derived(1<<((n-1)%4))}
                {const active = $derived(groups?Boolean(number(path)&mask):number(path,-1)===n-1)}
                <td><button class={[{ enabled: active }]} disabled={!writable()||!defined(path)||(!groups&&locked)}
                  aria-pressed={active} aria-label={name(id)+(groups?n>4?' mute group '+(n-4):' DCA '+n:' input '+n)}
                  onclick={()=>set(path,groups?number(path)^mask:n-1,groups?undefined:warning)}>{active?'●':'·'}</button></td>
              {/each}
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
    {#if groups}<p>D1–4 control DCA levels. M1–4 assign mute groups.</p>{/if}
  </section>
{:else if tab==='Outputs'}
  <div class="grid">
    {#each ['aux','main','usb'] as group}
      <section class="card">
        <h2>{group==='aux'?'Aux outputs':group==='main'?'Main outputs':'USB recorder'}</h2>
        {#each seq(group==='aux'?4:2) as n}
          {const prefix = $derived('/routing/'+group+'/'+pad(n))}
          {const disabled = $derived(locked&&group==='aux')}
          <div class="line">
            <code>{pad(n)}</code><ArrowRight size={15}/>
            <Param label="Source" path={prefix+'/src'} options={group==='main'?['Main L','Main R']:outputs} {disabled} {warning}/>
            {#if group!=='main'}<Param label="Tap" path={prefix+'/pos'} options={taps} {disabled} {warning}/>{/if}
          </div>
        {/each}
      </section>
    {/each}
  </div>
{:else}
  <section class="card">
    <h2>Monitor / phones</h2>
    <div class="line">
      <Param label="Source" path="/config/solo/source" options={['Off','LR','LR PFL','LR AFL','Aux','USB',...buses.map(name),'Bus 1 + 2','Bus 3 + 4','Bus 5 + 6']} {warning}/>
      <Param label="Channels" path="/config/solo/chmode" options={['PFL','AFL']} {warning}/>
      <Param label="Buses" path="/config/solo/busmode" options={['PFL','AFL']} {warning}/>
      <Control label="Phones level" caption="Phones" path="/config/solo/level" {warning} format={n=>signed(db(n))+' dB'}/>
      <Control label="Source trim" caption="Trim" path="/config/solo/sourcetrim" {warning} format={n=>signed(n*30-18)+' dB'}/>
      <Param label="Mute phones" path="/config/solo/mute" {warning}/>
      <Param label="Mono" path="/config/solo/mono" {warning}/>
      <Param label="Dim" path="/config/solo/dim" {warning}/>
      <Control label="Dim attenuation" caption="Dim amount" path="/config/solo/dimatt" {warning}/>
    </div>
    <small>Mono checks the monitor mix. Dim amount uses the mixer’s normalized scale.</small>
  </section>
{/if}

<style>
  .matrix{overflow:auto}
  table{width:100%;border-spacing:3px}
  th{font:500 11px var(--mono);color:#acb8c2}
  th:first-child{position:sticky;left:0;background:#21262b;text-align:left;width:112px}
  th button{background:transparent;border:0;justify-content:flex-start}
  td,th{padding:0}
  td button{width:100%;border-radius:3px;min-width:30px;min-height:28px;padding:0;color:#626e79;background:#15191e;border-color:#323841}
  td button.enabled{color:#69f2cd;background:#21453c;border-color:#3e8b76}
</style>
