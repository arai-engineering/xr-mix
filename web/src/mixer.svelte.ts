import { changesTo, equal, receipt, record, snapshot, type Edit } from './processing'

export type Value = string | number
export type Values = Record<string, Value>
export type Change = { path: string, value: Value }
export interface Session {
  id: string
  name: string
  role: 'admin'|'viewer'|'operator'|'monitor'
  bus: number|null
}
export const roleNames = {admin:'Admin',viewer:'Viewer',operator:'Operator',monitor:'Monitor'}
interface MixerState {
  version:string
  session: Session
  demo: boolean
  connected: boolean
  epoch: number
  generation: number
  proposals_only: boolean
  armed: boolean
  model: string
  mixer_ip: string | null
  firmware: string
  values: Values
  fxIntegers: string[] | null
  meters: Record<string, number[]>
  scenes: string[]
  agents: string[]
  viewers: string[]
  reviewers: string[]
  pending: { id: string, agent: string, changes: Change[], review?: {check:{evidence:string,suggestion:string,limitation:string}} }[]
  activity: string[]
  profile?: { layers: Record<string, string[]>, loops: [string, string][], groups?: string[] }
}

const blank = (): MixerState => ({
  session: {id:'', name:'', role:'viewer', bus:null},
  version:'', demo: false, connected: false, epoch:0, generation:0, armed: false, proposals_only:false, model: '', mixer_ip: null, firmware: '',
  values: {}, fxIntegers: null, meters: {}, scenes: [], agents: [], viewers: [], reviewers:[], activity: [], pending: []
})

export const mixer = $state(blank())
export const edits = $state({ undo:[] as Edit[], redo:[] as Edit[], pending:0, revision:0 })
export function clearEdits() {
  edits.undo=[]
  edits.redo=[]
  edits.revision++
}
export const ui = $state({
  page: 'Mixer', detail: 'EQ', selected: '/ch/01', bank: '1–8', send: 0,
  locked: false, pairing: false, joining: false, online: false, message: '', fault: false,
  fine: false, peakReset: 0, peakHold: 1300, clipAt: -0.1, layers: {} as Record<string, string[]>
})

export const seq = (n: number) => Array.from({ length: n }, (_, i) => i + 1)
export const pad = (n: number) => String(n).padStart(2, '0')
export const clamp = (n: number, min = 0, max = 1) => Math.min(Math.max(n,min),max)
export const channels = seq(16).map(n => '/ch/' + pad(n))
export const returns = ['/rtn/aux', ...seq(4).map(n => '/rtn/' + n)]
export const buses = seq(6).map(n => '/bus/' + n)
export const effects = seq(4).map(n => '/fxsend/' + n)
export const dcas = seq(4).map(n => '/dca/' + n)
export const destinations = ['/lr', ...buses, ...effects]
export const sources = [...channels, ...returns]
export const strips = [...sources, ...destinations, ...dcas]
export const palette = ['#85919f','#ff7775','#76d695','#fbb855','#789bff','#d896ff','#56d6e0','#ced7df']
export const number = (path: string, fallback = 0) => {
  const v = mixer.values[path]
  return typeof v === 'number' ? v : fallback
}
export const defined = (path: string) => mixer.values[path] !== undefined
export const label = (id: string) => {
  const i = id.split('/').pop()
  if (id === '/lr') return 'Main LR'
  if (id === '/rtn/aux') return 'USB'
  if (channels.includes(id)) return 'CH ' + i
  if (buses.includes(id)) return 'Bus ' + i
  if (dcas.includes(id)) return 'DCA ' + i
  return (effects.includes(id) ? 'FX Send ' : 'FX ') + i
}
export const name = (id: string) => String(mixer.values[id + '/config/name'] || label(id))
export const color = (id: string) => id === '/lr' ? '#5edacc' :
  palette[number(id + '/config/color') % 8] ?? palette[0]

export function select(id: string, detail = 'EQ') {
  ui.selected = id
  ui.detail = detail
  ui.page = 'Channel'
}
export function mixPath(id: string, send: number, key: 'fader' | 'on' | 'pan') {
  if (dcas.includes(id)) return id + '/' + key
  if (send && sources.includes(id)) return id + '/mix/' + pad(send) + '/' + (key === 'fader' ? 'level' : key)
  return id + '/mix/' + key
}
export function soloPath(id: string) {
  return '/-stat/solosw/' + pad([...sources, ...buses, ...effects, '/lr', ...dcas].indexOf(id) + 1)
}
export function levels(id: string) {
  const all = mixer.meters['1'] ?? []
  if (channels.includes(id)) return [all[channels.indexOf(id)]]
  if (returns.includes(id)) return all.slice(16 + returns.indexOf(id)*2, 18 + returns.indexOf(id)*2)
  if (buses.includes(id)) return [all[26 + buses.indexOf(id)]]
  if (effects.includes(id)) return [all[32 + effects.indexOf(id)]]
  if (dcas.includes(id)) return [mixer.meters['8']?.[dcas.indexOf(id)]]
  return all.slice(36,38)
}
export const db = (n: number) => n <= 0 ? -Infinity :
  n < 0.0625 ? n * 480 - 90 : n < 0.25 ? n * 160 - 70 : n < 0.5 ? n * 80 - 50 : n * 40 - 30
export const position = (db: number) => clamp(db < -60 ? (db + 90)/480 :
  db < -30 ? (db + 70)/160 : db < -10 ? (db + 50)/80 : (db + 30)/40)
export const signed = (n: number) => isFinite(n) ? (n >= 0.05 ? '+' : '') + (Math.abs(n)<0.05?0:n).toFixed(1) : '−∞'
export const freq = (n: number) => 20 * 1000 ** n
export const hz = (n: number) => n < 1000 ? Math.round(n) + ' Hz' : (n/1000).toFixed(2) + ' kHz'
export const q = (n: number) => 10 * (0.03 ** n)
export const panText = (n: number) => Math.abs(n - 0.5) < 0.005 ? 'C' :
  (n > 0.5 ? 'R ' : 'L ') + Math.round(Math.abs(n - 0.5)*200)

let timer: ReturnType<typeof setTimeout>
export function notify(message: string, fault = false) {
  clearTimeout(timer)
  ui.message = message
  ui.fault = fault
  timer = setTimeout(() => ui.message = '', fault ? 5500 : 2800)
}

function patch(state: Partial<MixerState> & {removed?:string[]}, fresh = false) {
  const { values, removed, ...rest } = state
  if(fresh || state.connected===false || (state.epoch!==undefined && state.epoch!==mixer.epoch)) clearEdits()
  if (fresh) Object.assign(mixer, blank(), state)
  else {
    for (const path of removed ?? []) delete mixer.values[path]
    if (values) Object.assign(mixer.values, values)
    for (const [k,v] of Object.entries(rest)) {
      if (Object.hasOwn(mixer, k) || k === 'profile') Object.assign(mixer,{[k]:v})
    }
  }
}

export async function api(url: string, body?: object, method = 'GET', signal?: AbortSignal) {
  const res = await fetch('/api/' + url, body === undefined ? {method,cache:'no-store',signal} : {
    method:'POST', headers:{ 'Content-Type':'application/json' }, body: JSON.stringify(body), signal
  })
  if (res.status === 401) {
    // A failed invitation must leave the current session intact.
    if (url === 'pair') throw new Error('Invalid or expired code. Request a new code from the host.')
    disconnect()
    Object.assign(mixer, blank())
    ui.pairing = true
  }
  const data = await res.json()
  if (!res.ok) throw new Error(data.error ?? 'Request failed')
  return data
}

let socket: WebSocket | undefined
let retry: ReturnType<typeof setTimeout>
let generation = 0
function disconnect() {
  generation++
  clearTimeout(retry)
  ui.online = false
  socket?.close()
  socket = undefined
}

// Other tabs on this origin share the cookie. Never leave a guest on an old
// admin socket or show a different identity from the one sending commands.
const tabs = typeof BroadcastChannel==='undefined' ? null : new BroadcastChannel('xr-mix-session')
if (tabs) tabs.onmessage = ()=>location.reload()

export async function connect() {
  clearTimeout(retry)
  const request = ++generation
  try {
    const data: MixerState = await api('state')
    if (request!==generation) return
    if (data.session.id!==mixer.session.id) {
      ui.page = 'Mixer'
      ui.bank = '1–8'
      ui.send = 0
      ui.locked = false
      ui.selected = '/ch/01'
      ui.message = ''
    }
    patch(data, true)
    ui.pairing = false
    const ws = new WebSocket((location.protocol === 'https:' ? 'wss://' : 'ws://') + location.host + '/ws')
    socket = ws
    let last = performance.now()
    const watchdog = setInterval(() => {
      if (socket === ws && performance.now()-last > 4000) {
        clearInterval(watchdog)
        ui.online = false
        mixer.meters = {}
        socket = undefined
        ws.close()
        void connect()
      }
    },1000)
    ws.onopen = () => { if (socket === ws) ui.online = true }
    ws.onmessage = event => {
      if (socket !== ws) return
      last = performance.now()
      try { patch(JSON.parse(event.data)) } catch { ws.close() }
    }
    ws.onclose = () => {
      clearInterval(watchdog)
      if (socket !== ws) return
      ui.online = false
      mixer.meters = {}
      if (!ui.pairing) retry = setTimeout(connect, 1600)
    }
  } catch {
    if (request!==generation) return
    ui.online = false
    if (!ui.pairing) retry = setTimeout(connect, 2200)
  }
}
export async function pair(code: string) {
  await api('pair',{code})
  disconnect()
  tabs?.postMessage('paired')
  await connect()
  if (ui.pairing || !socket) throw new Error('Could not open the session. Allow cookies for XR Mix and reload this page.')
}

export async function leave() {
  try {
    await api('leave',{})
    disconnect()
    tabs?.postMessage('left')
    location.reload()
  } catch (error) { notify((error as Error).message,true) }
}

export function busLink(bus:number) {
  if (!buses.includes('/bus/'+bus)) return -1
  const first = bus%2 ? bus : bus-1
  return number('/config/buslink/'+first+'-'+(first+1),-1)
}

export function standaloneBus(bus:number) {
  return busLink(bus)===0
}

export function writable(path?:string) {
  if (!ui.online || ui.locked || !(mixer.demo || mixer.connected)) return false
  const {role,bus}=mixer.session
  if (role==='admin' || role==='operator') return true
  if (role!=='monitor' || !bus || !standaloneBus(bus) || !path ||
      !channels.some(id=>path===mixPath(id,bus,'fader'))) return false
  const tap=number(path.replace(/level$/,'tap'),-1)
  return tap>=0 && tap<=4
}

export async function command(body: Record<string,unknown>, message?: string, replay=false) {
  if (!ui.online || (ui.locked && body.action !== 'scene')) {
    notify(ui.locked ? 'Unlock the console first' : 'Reconnecting to server', true)
    return
  }
  const role=mixer.session.role
  if (role==='viewer' && body.action!=='scene') return
  if (role==='monitor' && !(body.action==='set' && Array.isArray(body.changes) &&
      body.changes.every(c=>writable(c.path)))) return
  if (role!=='admin' && ['arm','disarm','approve','reject','revoke'].includes(String(body.action))) return
  // Capture pending proposal paths before approval removes the request.
  const changes:Change[]|undefined=body.action==='approve'
    ? mixer.pending.find(req=>req.id===body.id)?.changes
    : body.action==='set'&&Array.isArray(body.changes) ? body.changes : undefined
  const paths=changes&&writable() ? changes.map(c=>c.path) : []
  const context=snapshot(mixer.values,paths)
  const revision=edits.revision
  if(context) edits.pending++
  try {
    const result = await api('command',body)
    if(revision===edits.revision && !replay){
      if(body.action==='recall') clearEdits()
      if(context){
        const edit=result.epoch===mixer.epoch
          ? receipt(context,paths,result,body.action==='set' && !body.expected) : undefined
        if(edit){
          if(!equal(edit.before,edit.after)){
            record(edits.undo,edit)
            edits.redo=[]
          }
        }else clearEdits()
      }
    }
    if (message) notify(message)
    return result
  } catch (error) { notify((error as Error).message, true) }
  finally { if(context) edits.pending-- }
}

export async function replayEdit(direction:'undo'|'redo') {
  const stack=edits[direction]
  const current=stack.at(-1)
  if(!writable() || !current || edits.pending) return
  const expected=direction==='undo'?current.after:current.before
  const target=direction==='undo'?current.before:current.after
  if(!equal(expected,mixer.values)) return notify('Mix changed. Check the live settings.',true)
  const changes=changesTo(current.paths,expected,target)
  const result=await command({action:'set',changes,expected,epoch:mixer.epoch},undefined,true)
  if(!result) return false
  if(stack.at(-1)!==current || edits[direction]!==stack) return
  stack.pop()
  const opposite=direction==='undo'?'redo':'undo'
  edits[opposite].push(current)
}

export function change(changes: Change[], warning?: string) {
  if (!changes.length || !changes.every(c=>writable(c.path))) return
  if (warning && !window.confirm(warning)) return
  return command({action:'set', changes, confirm: Boolean(warning)})
}
export const set = (path: string,value: Value,warning?: string) => change([{path,value}],warning)
export const toggle = (path: string,warning?: string) => set(path,number(path) ? 0 : 1,warning)
