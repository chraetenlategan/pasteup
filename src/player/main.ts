import '../shared/fonts'
import type { Scene } from '../shared/types'
import { Stage } from './stage'

const params = new URLSearchParams(location.search)
const preview = params.has('preview')
// The page lives at /<token>/app/player/index.html
const base = location.pathname.split('/app/')[0]

const report = (body: object) => {
  if (!preview) void fetch(`${base}/report`, { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify(body) }).catch(() => {})
}
const stage = new Stage(document.getElementById('stage')!, {
  preview,
  onShown: (id) => report({ id }),
  onFailed: (id, error) => { if (!id.startsWith('scene:')) report({ id, error }) },
})

const events = new EventSource(`${base}/events?monitor=${encodeURIComponent(params.get('monitor') ?? '')}${preview ? '' : '&wall=1'}`)
events.addEventListener('scene', (e) => stage.update(JSON.parse(e.data) as Scene))
events.addEventListener('stats', (e) => stage.stats(JSON.parse(e.data)))
events.addEventListener('cursor', (e) => { const [x, y] = JSON.parse(e.data); stage.cursor(x, y) })
// Where the desktop does pass the mouse through (Linux), use it directly.
addEventListener('mousemove', (e) => stage.cursor(e.clientX / innerWidth, e.clientY / innerHeight))
addEventListener('contextmenu', (e) => e.preventDefault())
