import '../src/shared/fonts'
import '../src/app/app.css'
import './site.css'
import defaults from '../src/shared/defaults.json'
import themes from '../src/shared/themes.json'
import type { Scene, Style } from '../src/shared/types'
import { Stage } from '../src/player/stage'
import { merge } from '../src/app/store.svelte'

// The page hangs on the real wallpaper engine, running the app's own themes.
const wall = document.getElementById('wall')!
const credit = document.getElementById('credit')!
const stage = new Stage(wall, { preview: true })
type Pic = { url: string; title: string; credit: string; page: string }
const pictures: Pic[] = []
let theme = 'lakeside'
let at = 0

function scene(): Scene {
  const p = pictures[at]
  const style = merge(structuredClone(defaults.style) as unknown as Style, themes.find((t) => t.id === theme)!.style)
  // The headline has the left side, so the clock keeps to the right.
  style.clock.position = innerWidth < 760 ? 'top-left' : 'middle-right'
  if (innerWidth < 760) Object.assign(style.clock, { y: 14, size: Math.min(style.clock.size, 14) })
  style.look.vignette = Math.max(style.look.vignette, 0.35)
  const w = wall.clientWidth, h = wall.clientHeight
  return {
    monitor: { x: 0, y: 0, width: w, height: h }, span: null, style, paused: hidden,
    performance: { ...defaults.performance, quality: 0.75 } as Scene['performance'],
    items: [p
      ? { id: p.url, kind: 'image', url: p.url, title: p.title, focus: [0.5, 0.5], width: 1920, height: 1280 }
      : { id: 'dusk', kind: 'scene', url: 'dusk', title: '', focus: [0.5, 0.5], width: 0, height: 0 }],
  }
}
let hidden = false
const show = () => {
  stage.update(scene())
  const p = pictures[at]
  credit.replaceChildren(p ? Object.assign(document.createElement('a'), { href: p.page, textContent: `${p.title}. ${p.credit}` }) : '')
}

const bar = document.querySelector('.themes')!
for (const t of themes) {
  const b = Object.assign(document.createElement('button'), { className: 'chip', textContent: t.name })
  b.setAttribute('aria-pressed', String(t.id === theme))
  b.onclick = () => {
    theme = t.id
    if (pictures.length) at = (at + 1) % pictures.length
    for (const x of bar.children) x.setAttribute('aria-pressed', String(x === b))
    show()
  }
  bar.append(b)
}
addEventListener('mousemove', (e) => stage.cursor(e.clientX / wall.clientWidth, (e.clientY + scrollY) / wall.clientHeight))
new IntersectionObserver(([e]) => { hidden = !e.isIntersecting; show() }).observe(wall)

show()
const lists = await Promise.all(['nature', 'cars', 'city', 'space'].map((m) => fetch(`./collections/${m}.json`).then((r) => r.json()).catch(() => ({ items: [] }))))
for (let i = 0; i < 5; i++) for (const l of lists) if (l.items[i]) pictures.push(l.items[i])
show()
