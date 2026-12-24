export type Value = string | number
export type Values = Record<string, Value>
export type Change = { path: string, value: Value }
interface MixerState {
  demo: boolean
  connected: boolean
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
  pending: { id: string, agent: string, changes: Change[] }[]
  activity: string[]
  profile?: { layers: Record<string, string[]>, loops: [string, string][], groups?: string[] }
}

const blank = (): MixerState => ({
  demo: false, connected: false, armed: false, model: '', mixer_ip: null, firmware: '',
  values: {}, fxIntegers: null, meters: {}, scenes: [], agents: [], viewers: [], activity: [], pending: []
})

export const mixer = $state(blank())
export const ui = $state({
  page: 'Mixer', detail: 'EQ', selected: '/ch/01', bank: '1–8', send: 0,
  locked: false, pairing: false, online: false, message: '', fault: false,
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
  if (fresh) Object.assign(mixer, blank(), state)
  else {
    for (const path of removed ?? []) delete mixer.values[path]
    if (values) Object.assign(mixer.values, values)
    for (const [k,v] of Object.entries(rest)) {
      if (Object.hasOwn(mixer, k) || k === 'profile') Object.assign(mixer,{[k]:v})
    }
  }
}

async function api(url: string, body?: object) {
  const res = await fetch('/api/' + url, body === undefined ? {cache:'no-store'} : {
    method:'POST', headers:{ 'Content-Type':'application/json' }, body: JSON.stringify(body)
  })
  if (res.status === 401) {
    ui.pairing = true
    if (url === 'pair') throw new Error('Invalid or expired code. Request a new code in the terminal.')
  }
  const data = await res.json()
  if (!res.ok) throw new Error(data.error ?? 'Request failed')
  return data
}

let socket: WebSocket | undefined
let retry: ReturnType<typeof setTimeout>
export async function connect() {
  clearTimeout(retry)
  try {
    const data: MixerState = await api('state')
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
    ui.online = false
    if (!ui.pairing) retry = setTimeout(connect, 2200)
  }
}
export async function pair(code: string) {
  await api('pair',{code})
  socket?.close()
  socket = undefined
  await connect()
  if (ui.pairing) throw new Error('Could not open the session. Allow cookies for XR Mix and reload this page.')
}
export function writable() {
  return ui.online && !ui.locked && (mixer.demo || mixer.connected)
}

export async function command(body: Record<string,unknown>, message?: string) {
  if (!ui.online || (ui.locked && body.action !== 'scene')) {
    notify(ui.locked ? 'Unlock the console first' : 'Reconnecting to server', true)
    return
  }
  try {
    const result = await api('command',body)
    if (message) notify(message)
    return result
  } catch (error) { notify((error as Error).message, true) }
}

export function change(changes: Change[], warning?: string) {
  if (!writable() || !changes.length) return
  if (warning && !window.confirm(warning)) return
  return command({action:'set', changes, confirm: Boolean(warning)})
}
export const set = (path: string,value: Value,warning?: string) => change([{path,value}],warning)
export const toggle = (path: string,warning?: string) => set(path,number(path) ? 0 : 1,warning)
