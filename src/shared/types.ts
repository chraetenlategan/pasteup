export type Kind = 'image' | 'video' | 'youtube' | 'scene'

export interface Item {
  id: string; kind: Kind; src: string; media: string; fallback: string | null; thumb: string | null
  title: string; credit: string; modes: string[]; favourite: boolean; hidden: boolean
  focus: [number, number]; width: number; height: number; feed: string | null; added: number; error: string | null
}
export interface Mode { id: string; name: string; color: string; interval: number | null; theme: string | null }
export interface Feed { id: string; url: string; name: string; modes: string[]; hours: number; synced: number; error: string | null }
export interface MonitorCfg { enabled: boolean; mode: string | null; theme: string | null; pinned: string | null; seconds: number | null }
export interface Rule { id: string; days: number[]; start: string; mode: string }

export type EffectKind =
  | 'snow' | 'rain' | 'petals' | 'leaves' | 'fireflies' | 'embers' | 'bubbles' | 'stars' | 'meteors' | 'dust'
  | 'fog' | 'scanlines' | 'ripples' | 'lake' | 'glass' | 'heat'
export interface Effect { kind: EffectKind; amount: number; speed: number; size: number; wind: number; color: string }

export interface Look {
  fit: 'smart' | 'fill' | 'backdrop' | 'collage' | 'contain' | 'stretch'
  blur: number; brightness: number; contrast: number; saturate: number; hue: number
  vignette: number; grain: number; tint: string; tintAmount: number
  motion: 'none' | 'drift' | 'parallax'; motionAmount: number; gap: number
}
export interface Transition { kind: 'fade' | 'slide' | 'unroll' | 'zoom' | 'iris' | 'blur' | 'wipe' | 'doors' | 'push' | 'random' | 'none'; seconds: number }
export type Position =
  | 'top-left' | 'top' | 'top-right' | 'middle-left' | 'middle' | 'middle-right' | 'bottom-left' | 'bottom' | 'bottom-right'
export interface Clock {
  on: boolean; face: 'digital' | 'stacked' | 'words' | 'analog' | 'flip' | 'ring'
  font: string; weight: number; hour24: boolean; seconds: boolean; date: boolean
  position: Position; x: number; y: number; size: number; color: string; accent: string; opacity: number; shadow: number
  plate: 'none' | 'glass' | 'solid' | 'outline'; plateColor: string; plateOpacity: number; plateRadius: number
  zone: string; label: string; spacing: number; dateStyle: 'long' | 'medium' | 'short' | 'iso'; dateSize: number
}
interface W { on: boolean; position: Position; size: number }
export interface Widgets {
  greeting: W & { name: string }
  weather: W & { place: string; lat: number | null; lon: number | null; units: 'celsius' | 'fahrenheit' }
  stats: W
  countdown: W & { label: string; date: string }
  note: W & { text: string }
  caption: W
}
export interface Style { look: Look; transition: Transition; effects: Effect[]; clock: Clock; widgets: Widgets }
/** Themes may leave out anything they do not care about. */
export type PartialStyle = { [K in keyof Style]?: K extends 'effects' ? Effect[] : Partial<Style[K]> }
export interface Theme { id: string; name: string; note: string; style: PartialStyle }

export interface Performance {
  renderer: 'live' | 'still'; fps: number; quality: number; pauseWhenCovered: 'maximized' | 'fullscreen' | 'never'
  pauseOnBattery: boolean; pauseWhenLocked: boolean; volume: number; videoHeight: number; cacheMb: number
  releaseAfter: number; restApps: string[]
}
export interface DesktopCfg {
  taskbarVisibility: 'leave' | 'show' | 'autohide' | 'hidden'; taskbarOpacity: number
  taskbarAlign: 'leave' | 'left' | 'center'; taskbarSearch: 'leave' | 'hide' | 'icon' | 'box'
  taskView: 'leave' | 'show' | 'hide'; colorMode: 'leave' | 'light' | 'dark'; hideIcons: boolean; mirrorToSystem: boolean
}
export interface Night { on: boolean; from: string; to: string; dim: number; warmth: number }
export interface Config {
  library: Item[]; modes: Mode[]; feeds: Feed[]; activeMode: string; monitors: Record<string, MonitorCfg>
  layout: 'independent' | 'same' | 'span'
  rotation: { seconds: number; order: 'shuffle' | 'sequence' | 'newest'; changeOnStart: boolean; favouritesOften: boolean; changeOnUnlock: boolean }
  night: Night
  schedule: { enabled: boolean; rules: Rule[] }
  style: Style; themes: Theme[]; performance: Performance; desktop: DesktopCfg
  hotkeys: { enabled: boolean; next: string; previous: string; pause: string; mode: string; favourite: string; hide: string }
  app: { appearance: 'system' | 'light' | 'dark'; accent: string; autostart: boolean; startHidden: boolean; welcomed: boolean }
}
export interface MonitorState {
  key: string; name: string; x: number; y: number; width: number; height: number; scale: number; primary: boolean
  current: string | null; paused: string | null; secondsLeft: number | null
}
export interface Caps {
  os: string; desktop: string; live: boolean; taskbarVisibility: string[]; taskbarOpacity: boolean; taskbarAlign: boolean
  taskbarSearch: boolean; taskView: boolean; colorMode: boolean; hideIcons: boolean; coverDetection: boolean; note: string
}

/** What one wallpaper page is told to show. */
export interface SceneItem { id: string; kind: Kind; url: string; title: string; credit?: string; focus: [number, number]; width: number; height: number }
export interface Scene {
  night?: { dim: number; warmth: number } | null
  monitor: { x: number; y: number; width: number; height: number } | null
  span: { x: number; y: number; width: number; height: number } | null
  items: SceneItem[]; style: Style; paused: boolean; performance: Performance
}
