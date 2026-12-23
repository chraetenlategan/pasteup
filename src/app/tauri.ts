import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { getCurrentWebview } from '@tauri-apps/api/webview'
import { open, save } from '@tauri-apps/plugin-dialog'
import { openUrl } from '@tauri-apps/plugin-opener'
import type { Backend, Boot } from './backend'

let base = ''
const MEDIA = ['jpg', 'jpeg', 'png', 'webp', 'gif', 'bmp', 'mp4', 'webm', 'm4v', 'mov']

export const tauriBackend: Backend = {
  demo: false,
  async boot() { const b = await invoke<Boot>('get_state'); base = b.base; return b },
  onState: (f) => void listen('state', (e) => f(e.payload as never)),
  onProgress: (f) => void listen('progress', (e) => f(e.payload as never)),
  onDrop: (f) => void getCurrentWebview().onDragDropEvent((e) => { if (e.payload.type === 'drop') f(e.payload.paths) }),
  patch: (patch) => invoke('patch_config', { patch }),
  add: (text, modes) => invoke('add_links', { text, modes }),
  updateItems: (ids, patch) => invoke('update_items', { ids, patch }),
  removeItems: (ids) => invoke('remove_items', { ids }),
  undoRemoval: () => invoke('undo_removal'),
  runningPrograms: () => invoke('running_programs'),
  retryItems: (ids) => invoke('retry_items', { ids }),
  removeFeed: (id, withItems) => invoke('remove_feed', { id, withItems }),
  syncFeeds: (id) => invoke('sync_feeds', { id }),
  step: (monitor, back) => invoke('step', { monitor, back }),
  show: (id, monitor) => invoke('show_item', { id, monitor }),
  setPaused: (paused) => invoke('set_paused', { paused }),
  setMode: (id) => invoke('set_mode', { id }),
  thumb: (id) => `${base}/thumb/${id}`,
  async pickFiles() { return (await open({ multiple: true, filters: [{ name: 'Pictures and videos', extensions: MEDIA }] })) ?? [] },
  async save(name, contents) {
    const path = await save({ defaultPath: name, filters: [{ name: 'Pasteup file', extensions: ['json'] }] })
    if (path) await invoke('export_file', { path, contents })
    return !!path
  },
  async open() {
    const path = await open({ filters: [{ name: 'Pasteup file', extensions: ['json'] }] })
    return path ? invoke<string>('import_file', { path }) : null
  },
  cacheSize: () => invoke('cache_size'),
  clearCache: () => invoke('clear_cache'),
  openLink: (url) => void openUrl(url),
}
