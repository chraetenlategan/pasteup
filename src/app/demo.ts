import defaults from '../shared/defaults.json'
import type { Config, Item, Scene, Style } from '../shared/types'
import { Stage } from '../player/stage'
import type { AppState, Backend } from './backend'
import { merge, THEMES } from './store.svelte'

/** A small engine that runs in the browser, for the demo on the website. */
const KEY = 'pasteup-demo'
const MONITORS = [{ key: 'left', name: 'Left', x: 0, y: 0, width: 1920, height: 1080 }, { key: 'right', name: 'Right', x: 1920, y: 0, width: 1920, height: 1080 }]
const id = () => Math.random().toString(36).slice(2, 11)
const wait = () => new Promise((r) => setTimeout(r, 0))

/** Wikimedia serves any picture at a few fixed widths. */
export const wiki = (url: string, width: number) => url.replace(/\/\d+px-/, `/${width}px-`)

let cfg: Config
const current: Record<string, string | null> = {}
const past: Record<string, string[]> = {}
let paused = false
let removed: Item[] | null = null
let tell: (s: AppState) => void = () => {}
const stages = new Map<Stage, string>()

const key = (m: string) => (cfg.layout === 'independent' ? m : 'left')
const modeOf = (m: string) => (cfg.layout === 'independent' && cfg.monitors[m]?.mode) || cfg.activeMode
const pool = (m: string) => cfg.library.filter((i) => !i.hidden && !i.error && ((x) => x === 'all' || (x === 'favourites' ? i.favourite : i.modes.includes(x)))(modeOf(m)))
const state = (): AppState => ({
  config: structuredClone(cfg),
  runtime: { paused, monitors: MONITORS.map((m) => ({ ...m, scale: 1, primary: m.key === 'left', current: current[key(m.key)] ?? null, paused: paused ? 'paused' : null, secondsLeft: null })) },
})
function style(m: string): Style {
  const mode = cfg.modes.find((x) => x.id === modeOf(m))
  return [mode?.theme, cfg.monitors[m]?.theme].reduce<Style>((s, t) => { const th = [...cfg.themes, ...THEMES].find((x) => x.id === t); return th ? merge(s, th.style) : s }, cfg.style)
}
function scene(m: string): Scene {
  const pin = cfg.layout === 'independent' ? cfg.monitors[m]?.pinned : null
  const main = cfg.library.find((i) => i.id === (pin ?? current[key(m)]))
  const tall = (i: Item) => i.kind === 'image' && i.height > i.width
  const items = main ? [main, ...(tall(main) ? pool(m).filter((i) => i !== main && tall(i)).slice(0, 3) : [])] : []
  const mon = MONITORS.find((x) => x.key === m)!
  return {
    monitor: mon, span: cfg.layout === 'span' ? { x: 0, y: 0, width: 3840, height: 1080 } : null, style: style(m), night: null, paused, performance: cfg.performance,
    items: items.length ? items.map((i) => ({ id: i.id, kind: i.kind, url: i.media, title: i.title, credit: i.credit, focus: i.focus, width: i.width, height: i.height })) : [{ id: 'dusk', kind: 'scene', url: 'dusk', title: '', focus: [0.5, 0.5], width: 0, height: 0 }],
  }
}
function announce() {
  localStorage.setItem(KEY, JSON.stringify(cfg))
  for (const [st, m] of stages) st.update(scene(m))
  tell(state())
}
function next(m: string, back = false) {
  const k = key(m), list = pool(k), h = (past[k] ??= [])
  if (back) { const p = h.pop(); if (p) current[k] = p; return }
  if (!list.length) { current[k] = null; return }
  const at = list.findIndex((i) => i.id === current[k])
  const choices = list.filter((i) => i.id !== current[k])
  if (current[k]) h.push(current[k]!)
  current[k] = (cfg.rotation.order === 'shuffle' && choices.length ? choices[Math.floor(Math.random() * choices.length)] : list[(at + 1) % list.length]).id
}
function settle() {
  for (const m of new Set(MONITORS.map((x) => key(x.key)))) if (!pool(m).some((i) => i.id === current[m])) next(m)
  announce()
}

export function attach(node: HTMLElement, m: string): () => void {
  const st = new Stage(node, { preview: true })
  stages.set(st, m)
  st.update(scene(m))
  const move = (e: MouseEvent) => { const r = node.getBoundingClientRect(); st.cursor((e.clientX - r.left) / r.width, (e.clientY - r.top) / r.height) }
  addEventListener('mousemove', move)
  return () => { removeEventListener('mousemove', move); stages.delete(st); st.destroy() }
}

function item(link: string, modes: string[], extra: Partial<Item> = {}): Item | string {
  const base: Item = { id: id(), kind: 'image', src: link, media: link, fallback: null, thumb: null, title: '', credit: '', modes, favourite: false, hidden: false, focus: [0.5, 0.5], width: 0, height: 0, feed: null, added: Date.now(), error: null, ...extra }
  if (link.startsWith('scene:')) return { ...base, kind: 'scene', media: link.slice(6), title: link[6].toUpperCase() + link.slice(7) }
  const yt = link.match(/(?:youtu\.be\/|v=|shorts\/|embed\/|live\/)([\w-]{11})/)
  if (yt) return { ...base, kind: 'youtube', media: yt[1], title: 'YouTube video', thumb: `https://i.ytimg.com/vi/${yt[1]}/hqdefault.jpg` }
  if (/pinterest\.|pin\.it/.test(link)) return 'Browsers may not read Pinterest pages. The desktop app can.'
  if (/^https:\/\/\S+\.(mp4|webm)(\?|$)/i.test(link)) return { ...base, kind: 'video' }
  if (/^https:\/\/\S+/.test(link)) return base
  return 'That is not a link.'
}

export const demoBackend: Backend = {
  demo: true,
  async boot() {
    const saved = localStorage.getItem(KEY)
    cfg = merge(structuredClone(defaults) as unknown as Config, saved ? JSON.parse(saved) : {})
    if (!saved) {
      cfg.library = ['aurora', 'silk', 'contours', 'starfield', 'dusk', 'lava'].map((x) => item(`scene:${x}`, []) as Item)
      for (const f of ['nature', 'cars', 'city', 'space']) {
        try {
          const c = await (await fetch(`../collections/${f}.json`)).json()
          cfg.library.push(...c.items.map((i: any) => item(wiki(i.url, 1280), [c.mode], { title: i.title, credit: i.credit, thumb: wiki(i.url, 330) })))
        } catch { /* the scenes are enough to try things out */ }
      }
    }
    for (const m of MONITORS) next(m.key)
    setInterval(() => { if (!paused && !document.hidden) { for (const m of new Set(MONITORS.map((x) => key(x.key)))) next(m); announce() } }, Math.max(20, cfg.rotation.seconds) * 1000)
    return {
      ...state(), version: 'browser demo', base: '',
      caps: { os: 'windows', desktop: 'the browser demo, where these controls have no effect', live: true, taskbarVisibility: ['show', 'autohide', 'hidden'], taskbarOpacity: true, taskbarAlign: true, taskbarSearch: true, taskView: true, colorMode: true, hideIcons: true, coverDetection: true, note: '' },
    }
  },
  onState: (f) => { tell = f },
  onProgress() {}, onDrop() {},
  async patch(p: any) {
    const monitors = p.monitors
    cfg = merge(cfg, p)
    if (monitors) cfg.monitors = monitors
    settle()
    return []
  },
  async add(text, modes) {
    await wait()
    const links = [...new Set(text.split(/\s+/).filter(Boolean))], errors = []
    let added = 0
    for (const l of links) {
      const r = item(l, modes)
      if (typeof r === 'string') errors.push({ link: l, reason: r })
      else if (!cfg.library.some((i) => i.media === r.media)) { cfg.library.push(r); added++ }
    }
    settle()
    return { links: links.length, added, feeds: 0, errors }
  },
  async updateItems(ids, p) { for (const i of cfg.library) if (ids.includes(i.id)) Object.assign(i, p); settle() },
  async removeItems(ids) { removed = cfg.library; cfg.library = cfg.library.filter((i) => !ids.includes(i.id)); settle() },
  async undoRemoval() { if (!removed) return false; cfg.library = [...removed, ...cfg.library.filter((i) => !removed!.includes(i))]; removed = null; settle(); return true },
  async runningPrograms() { return [] },
  async retryItems() {}, async removeFeed() {}, async syncFeeds() { return 0 },
  async step(m, back) { for (const k of m ? [m] : [...new Set(MONITORS.map((x) => key(x.key)))]) next(k, back); announce() },
  async show(i, m) { for (const x of m ? [m] : MONITORS.map((y) => y.key)) current[key(x)] = i; announce() },
  async setPaused(p) { paused = p; announce() },
  async setMode(m) { cfg.activeMode = m; settle() },
  thumb: (i) => { const x = cfg.library.find((y) => y.id === i); return x?.thumb ?? x?.media ?? '' },
  async pickFiles() { return [] },
  async save(name, contents) {
    const a = document.createElement('a')
    a.href = URL.createObjectURL(new Blob([contents], { type: 'application/json' }))
    a.download = name
    a.click()
    return true
  },
  open: () => Promise.reject(new Error('Opening files works in the desktop app.')),
  async cacheSize() { return 0 }, async clearCache() { return 0 },
  openLink: (u) => void open(u, '_blank', 'noopener'),
}
