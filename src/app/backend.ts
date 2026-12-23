import type { Caps, Config, MonitorState } from '../shared/types'

export interface AppState { config: Config; runtime: { monitors: MonitorState[]; paused: boolean; keyProblems?: string[] } }
export interface AddResult { links: number; added: number; feeds: number; errors: { link: string; reason: string }[] }
export interface Boot extends AppState { caps: Caps; version: string; base: string }

/** What the settings window needs from an engine: the desktop app or the browser demo. */
export interface Backend {
  demo: boolean
  boot(): Promise<Boot>
  onState(f: (s: AppState) => void): void
  onProgress(f: (p: { done: number; total: number; link: string }) => void): void
  onDrop(f: (paths: string[]) => void): void
  patch(patch: object): Promise<string[]>
  add(text: string, modes: string[]): Promise<AddResult>
  updateItems(ids: string[], patch: object): Promise<void>
  removeItems(ids: string[]): Promise<void>
  undoRemoval(): Promise<boolean>
  runningPrograms(): Promise<string[]>
  retryItems(ids: string[]): Promise<void>
  removeFeed(id: string, withItems: boolean): Promise<void>
  syncFeeds(id: string): Promise<number>
  step(monitor: string | null, back: boolean): Promise<void>
  show(id: string, monitor: string | null): Promise<void>
  setPaused(paused: boolean): Promise<void>
  setMode(id: string): Promise<void>
  thumb(id: string): string
  pickFiles(): Promise<string[]>
  save(name: string, contents: string): Promise<boolean>
  open(): Promise<string | null>
  cacheSize(): Promise<number>
  clearCache(): Promise<number>
  openLink(url: string): void
}
