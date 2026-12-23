import defaults from '../shared/defaults.json'
import builtin from '../shared/themes.json'
import type { Caps, Config, Item, Mode, MonitorCfg, Style, Theme } from '../shared/types'
import type { AddResult, AppState, Backend } from './backend'

export const THEMES = builtin as unknown as Theme[]
export const DEFAULT_STYLE = defaults.style as unknown as Style

export let api: Backend
export const s = $state({
  config: null as unknown as Config,
  runtime: { monitors: [], paused: false } as AppState['runtime'],
  caps: null as unknown as Caps,
  version: '', base: '',
  monitor: '' as string,
  at: Date.now(),
  adding: null as null | { done: number; total: number; link: string },
  toast: null as null | { text: string; bad?: boolean; undo?: () => void },
  /** The evening light sliders are in use, so previews show it whatever the time. */
  peek: false,
})

type Json = Record<string, unknown>
const isObj = (v: unknown): v is Json => !!v && typeof v === 'object' && !Array.isArray(v)
export function merge<T>(base: T, over: unknown): T {
  if (!isObj(base) || !isObj(over)) return over as T
  const out: Json = { ...base }
  for (const [k, v] of Object.entries(over)) out[k] = k in out ? merge(out[k], v) : v
  return out as T
}

let pending: Json = {}
let timer = 0
let sending = 0

export async function start(backend: Backend) {
  api = backend
  const b = await api.boot()
  Object.assign(s, { config: b.config, caps: b.caps, version: b.version, base: b.base })
  take(b)
  api.onState(take)
  api.onProgress((p) => { if (s.adding) s.adding = p })
  api.onDrop((paths) => void add(paths.join('\n'), []))
}

function take(st: AppState) {
  // Edits still on their way must not flicker back to the old value.
  const keep = $state.snapshot(pending) as Json
  let c = merge(st.config, keep)
  if (keep.monitors) c = { ...c, monitors: keep.monitors as Config['monitors'] }
  s.config = sending && !Object.keys(keep).length ? { ...c, style: s.config.style } : c
  s.runtime = st.runtime
  s.at = Date.now()
  if (!st.runtime.monitors.some((m) => m.key === s.monitor)) {
    s.monitor = (st.runtime.monitors.find((m) => m.primary) ?? st.runtime.monitors[0])?.key ?? ''
  }
}

export const get = (path: string): any => path.split('.').reduce((o: any, k) => o?.[k], s.config)

/** Changes one setting by path, on screen now and in the engine moments later. */
export function set(path: string, value: unknown) {
  const keys = path.split('.')
  let node: any = s.config
  for (const k of keys.slice(0, -1)) node = node[k]
  node[keys.at(-1)!] = value
  // Arrays and the monitor list travel whole; the engine replaces them.
  const patch: Json = {}
  let p: Json = patch, from: any = s.config
  for (let i = 0; i < keys.length; i++) {
    from = from[keys[i]]
    if (i === keys.length - 1 || Array.isArray(from) || keys[0] === 'monitors') { p[keys[i]] = $state.snapshot(from); break }
    p = p[keys[i]] = {}
  }
  pending = merge(pending, patch)
  clearTimeout(timer)
  timer = window.setTimeout(flush, 120)
}

async function flush() {
  const patch = pending
  pending = {}
  sending++
  try {
    const problems = await api.patch(patch)
    if (problems.length) say(problems.join(' '), true)
  } catch (e) { say(String(e), true) } finally { sending-- }
}

let toastTimer = 0
export function say(text: string, bad = false, undo?: () => void) {
  s.toast = { text, bad, undo: undo && (() => { s.toast = null; undo() }) }
  clearTimeout(toastTimer)
  toastTimer = window.setTimeout(() => (s.toast = null), bad || undo ? 9000 : 4000)
}
/** Runs an engine call and shows its error, if any, in plain words. */
export async function run<T>(p: Promise<T>): Promise<T | undefined> {
  try { return await p } catch (e) { say(e instanceof Error ? e.message : String(e), true) }
}

const plural = (n: number, one: string, many = one + 's') => `${n} ${n === 1 ? one : many}`
export async function add(text: string, modes: string[]): Promise<AddResult | undefined> {
  if (!text.trim() || s.adding) return
  s.adding = { done: 0, total: 1, link: '' }
  const r = await run(api.add(text, modes))
  s.adding = null
  if (r?.added) say(`Added ${plural(r.added, 'item')}${r.feeds ? `, following ${plural(r.feeds, 'board')}` : ''}.`)
  else if (r && !r.errors.length) say('Already in your library.')
  return r
}

export const monitorCfg = (key: string): MonitorCfg => s.config.monitors[key] ?? { enabled: true, mode: null, theme: null, pinned: null, seconds: null }
export function setMonitor(key: string, patch: Partial<MonitorCfg>) {
  set('monitors', { ...$state.snapshot(s.config.monitors), [key]: { ...$state.snapshot(monitorCfg(key)), ...patch } })
}
export const modeOf = (key: string) => (s.config.layout === 'independent' && monitorCfg(key).mode) || s.config.activeMode
export const modeName = (id: string) => (id === 'all' ? 'Everything' : id === 'favourites' ? 'Favourites' : (s.config.modes.find((m) => m.id === id)?.name ?? id))
export const allModes = (): (Pick<Mode, 'id' | 'name' | 'color'>)[] => [{ id: 'all', name: 'Everything', color: '' }, { id: 'favourites', name: 'Favourites', color: '' }, ...s.config.modes]
export const inMode = (id: string): Item[] => s.config.library.filter((i) => (id === 'all' ? true : id === 'favourites' ? i.favourite : i.modes.includes(id)))
export const allThemes = (): Theme[] => [...s.config.themes, ...THEMES]

/** The theme, if any, that is painting over the global look on this monitor. */
export function coveringTheme(key: string): { theme: Theme; by: 'mode' | 'monitor'; mode?: string } | null {
  const own = monitorCfg(key).theme
  const mode = s.config.modes.find((m) => m.id === modeOf(key))
  const t = (id: string | null | undefined) => (id ? allThemes().find((x) => x.id === id) : undefined)
  const a = t(own)
  if (a) return { theme: a, by: 'monitor' }
  const b = t(mode?.theme)
  return b ? { theme: b, by: 'mode', mode: mode!.id } : null
}
export function applyTheme(t: Theme) {
  const was = $state.snapshot(s.config.style)
  // Greetings, places and notes are the user's own; the picture label belongs to the look.
  const base = { ...structuredClone(DEFAULT_STYLE), widgets: { ...$state.snapshot(s.config.style.widgets), caption: DEFAULT_STYLE.widgets.caption } } as Style
  set('style', merge(base, $state.snapshot(t.style)))
  if (t.name) say(`Using “${t.name}”.`, false, () => set('style', was))
}
/** Everything except what the user collected: pictures, boards, modes and saved themes. */
export function resetSettings() {
  const parts = ['style', 'performance', 'rotation', 'night', 'desktop', 'hotkeys', 'app', 'layout'] as const
  const was = parts.map((p) => [p, $state.snapshot(s.config[p])] as const)
  for (const p of parts) set(p, structuredClone((defaults as Record<string, unknown>)[p]))
  say('Settings are back to how they started.', false, () => { for (const [p, v] of was) set(p, v) })
}
/** Changes a list and offers the old one back. */
export function drop(path: string, value: unknown, text: string) {
  const was = $state.snapshot(get(path))
  set(path, value)
  say(text, false, () => set(path, was))
}

export const uid = () => Math.random().toString(36).slice(2, 10)
export function every(sec: number): string {
  if (sec < 60) return plural(sec, 'second')
  if (sec < 3600) return plural(Math.round(sec / 60), 'minute')
  if (sec < 86400) return plural(Math.round(sec / 360) / 10, 'hour')
  return plural(Math.round(sec / 86400), 'day')
}
export const INTERVALS = [10, 30, 60, 120, 300, 600, 900, 1800, 3600, 7200, 21600, 43200, 86400, 604800]
