import type { Look, Performance, Scene, SceneItem } from '../shared/types'
import type { Source } from './effects'
import { SceneView } from './scenes'

export interface MediaOptions {
  look: Look; performance: Performance; width: number; height: number
  /** The settings preview never plays YouTube; it shows the cover instead. */
  preview: boolean
  paused: () => boolean
}

export interface Slide {
  readonly key: string
  readonly el: HTMLElement
  /** Resolves when there is something worth showing; rejects with a reason. */
  readonly ready: Promise<void>
  /** Needs a redraw on every frame. */
  readonly moving: boolean
  draw?(t: number, quality: number): void
  /** The picture as pixels, for water effects. Null when unavailable. */
  pixels?(quality: number): Source | null
  play(): void
  pause(): void
  volume?(v: number): void
  resize?(w: number, h: number): void
  destroy(): void
}

const el = (cls: string, tag = 'div') => Object.assign(document.createElement(tag), { className: cls })

/** Everything that forces a slide to be rebuilt rather than restyled. */
export function slideKey(scene: Scene): string {
  const l = scene.style.look
  return JSON.stringify([scene.items.map((i) => i.id), l.fit, l.gap, scene.span, scene.performance.videoHeight, scene.items[0]?.focus])
}

export function makeSlide(scene: Scene, o: MediaOptions): Slide {
  const main = scene.items[0]
  const key = slideKey(scene)
  switch (main.kind) {
    case 'video': return videoSlide(key, main, o)
    case 'youtube': return o.preview ? stillYoutube(key, main) : youtubeSlide(key, main, o)
    case 'scene': return sceneSlide(key, main)
    default: return imageSlide(key, scene.items.filter((i) => i.kind === 'image'), o)
  }
}

// ---------- pictures ----------

async function load(url: string): Promise<HTMLImageElement> {
  // Ask for readable pixels first; settle for a picture we can only show.
  for (const cors of ['anonymous', null]) {
    const img = new Image()
    img.crossOrigin = cors
    img.decoding = 'async'
    img.src = url
    if (await img.decode().then(() => true, () => false)) return img
  }
  throw new Error('The picture could not be opened.')
}

interface Tile { img: HTMLImageElement; x: number; y: number; w: number; h: number; focus: [number, number]; mode: 'cover' | 'contain' | 'stretch'; blur?: boolean }

/** How the pictures share the screen, in fractions of it. */
export function arrange(aspects: number[], screen: number, fit: Look['fit'], gap: number): { mode: 'cover' | 'contain' | 'stretch' | 'backdrop' | 'collage'; widths: number[] } {
  const a = aspects[0]
  if (fit === 'fill') return { mode: 'cover', widths: [1] }
  if (fit === 'contain') return { mode: 'contain', widths: [1] }
  if (fit === 'stretch') return { mode: 'stretch', widths: [1] }
  if (fit === 'backdrop') return { mode: 'backdrop', widths: [1] }
  // Share of the picture that survives when it is cropped to fill the screen.
  const kept = Math.min(a / screen, screen / a)
  if (fit === 'smart' && kept > 0.62) return { mode: 'cover', widths: [1] }
  if (a < screen && aspects.length > 1) {
    const use: number[] = []
    let sum = 0
    for (const x of aspects) {
      use.push(x)
      sum += x
      if (sum >= screen * 0.85) break
    }
    const each = (1 - gap * (use.length - 1)) / sum
    // Too few portrait pictures to go round would crop each one hard.
    if (sum >= screen * 0.6) return { mode: 'collage', widths: use.map((x) => x * each) }
  }
  return { mode: 'backdrop', widths: [1] }
}

function imageSlide(key: string, items: SceneItem[], o: MediaOptions): Slide {
  const root = el('slide pictures')
  let tiles: Tile[] = []
  let still: HTMLCanvasElement | null = null

  const ready = (async () => {
    const first = await load(items[0].url)
    let imgs = [{ img: first, item: items[0] }]
    const screen = o.width / o.height
    const a = first.naturalWidth / first.naturalHeight
    const fit = o.look.fit
    if (items.length > 1 && a < screen && (fit === 'collage' || fit === 'smart')) {
      // A companion that fails to load is simply left out.
      const rest = await Promise.allSettled(items.slice(1).map(async (item) => ({ img: await load(item.url), item })))
      imgs = imgs.concat(rest.flatMap((r) => (r.status === 'fulfilled' ? [r.value] : [])))
    }
    const gap = (o.look.gap / 100) / screen
    const plan = arrange(imgs.map(({ img }) => img.naturalWidth / img.naturalHeight), screen, fit, gap)
    if (plan.mode === 'collage') {
      let x = 0
      tiles = plan.widths.map((w, i) => {
        const t: Tile = { img: imgs[i].img, x, y: 0, w, h: 1, focus: imgs[i].item.focus, mode: 'cover' }
        x += w + gap
        return t
      })
    } else if (plan.mode === 'backdrop') {
      tiles = [
        { img: first.cloneNode() as HTMLImageElement, x: 0, y: 0, w: 1, h: 1, focus: items[0].focus, mode: 'cover', blur: true },
        { img: first, x: 0, y: 0, w: 1, h: 1, focus: [0.5, 0.5], mode: 'contain' },
      ]
    } else {
      tiles = [{ img: first, x: 0, y: 0, w: 1, h: 1, focus: items[0].focus, mode: plan.mode }]
    }
    for (const t of tiles) {
      Object.assign(t.img.style, {
        left: `${t.x * 100}%`, top: `${t.y * 100}%`, width: `${t.w * 100}%`, height: `${t.h * 100}%`,
        objectFit: t.mode === 'stretch' ? 'fill' : t.mode, objectPosition: `${t.focus[0] * 100}% ${t.focus[1] * 100}%`,
      })
      if (t.blur) t.img.className = 'behind'
      t.img.alt = ''
      root.append(t.img)
    }
  })()

  return {
    key, el: root, ready, moving: false,
    pixels(quality) {
      if (!tiles.length) return null
      const h = Math.min(1440, Math.round(o.height * quality)), w = Math.round((h * o.width) / o.height)
      if (still?.width === w && still.height === h) return still
      still = document.createElement('canvas')
      still.width = w
      still.height = h
      const c = still.getContext('2d')!
      for (const t of tiles) {
        const [bx, by, bw, bh] = [t.x * w, t.y * h, t.w * w, t.h * h]
        const { naturalWidth: iw, naturalHeight: ih } = t.img
        const k = t.mode === 'contain' ? Math.min(bw / iw, bh / ih) : Math.max(bw / iw, bh / ih)
        const [dw, dh] = t.mode === 'stretch' ? [bw, bh] : [iw * k, ih * k]
        c.save()
        c.beginPath()
        c.rect(bx, by, bw, bh)
        c.clip()
        if (t.blur) c.filter = `blur(${h * 0.04}px) brightness(.6)`
        c.drawImage(t.img, bx + (bw - dw) * t.focus[0], by + (bh - dh) * t.focus[1], dw, dh)
        c.restore()
      }
      return still
    },
    play() {}, pause() {},
    resize(w, h) { o.width = w; o.height = h },
    destroy() { root.remove(); tiles = []; still = null },
  }
}

// ---------- video files ----------

function videoSlide(key: string, item: SceneItem, o: MediaOptions): Slide {
  const root = el('slide')
  const v = el('', 'video') as HTMLVideoElement
  Object.assign(v, { src: item.url, loop: true, muted: true, playsInline: true, preload: 'auto', disablePictureInPicture: true })
  v.style.objectPosition = `${item.focus[0] * 100}% ${item.focus[1] * 100}%`
  const fit = o.look.fit
  v.style.objectFit = fit === 'stretch' ? 'fill' : fit === 'contain' ? 'contain' : 'cover'
  root.append(v)
  let shade: HTMLCanvasElement | null = null
  const ready = new Promise<void>((ok, fail) => {
    v.addEventListener('loadeddata', () => {
      const a = v.videoWidth / v.videoHeight, s = o.width / o.height
      const tall = Math.min(a / s, s / a) < 0.62
      if (fit === 'backdrop' || fit === 'collage' || (fit === 'smart' && tall)) {
        // One blurred frame behind is enough; a second playing copy is not worth it.
        shade = document.createElement('canvas')
        shade.width = 64
        shade.height = Math.max(1, Math.round(64 / a))
        shade.getContext('2d')!.drawImage(v, 0, 0, shade.width, shade.height)
        shade.className = 'behind'
        root.prepend(shade)
        v.style.objectFit = 'contain'
      }
      ok()
    }, { once: true })
    v.addEventListener('error', () => fail(new Error('The video could not be played.')), { once: true })
    v.addEventListener('abort', () => fail(new Error('aborted')), { once: true })
  })
  return {
    key, el: root, ready, moving: false,
    pixels: () => (v.readyState >= 2 && v.style.objectFit === 'cover' ? cropped(v, o) : null),
    play: () => void v.play().catch(() => {}),
    pause: () => v.pause(),
    volume(x) { v.volume = x; v.muted = x === 0 },
    destroy() { v.pause(); v.removeAttribute('src'); v.load(); root.remove() },
  }
}

let crop: HTMLCanvasElement | null = null
function cropped(v: HTMLVideoElement, o: MediaOptions): Source {
  crop ??= document.createElement('canvas')
  const h = Math.min(720, o.height), w = Math.round((h * o.width) / o.height)
  if (crop.width !== w || crop.height !== h) { crop.width = w; crop.height = h }
  const k = Math.max(w / v.videoWidth, h / v.videoHeight), dw = v.videoWidth * k, dh = v.videoHeight * k
  crop.getContext('2d')!.drawImage(v, (w - dw) / 2, (h - dh) / 2, dw, dh)
  return crop
}

// ---------- YouTube ----------

function stillYoutube(key: string, item: SceneItem): Slide {
  const root = el('slide')
  const img = new Image()
  img.src = `https://i.ytimg.com/vi/${item.url}/hqdefault.jpg`
  img.className = 'ytstill'
  root.append(img)
  return { key, el: root, ready: Promise.resolve(), moving: false, play() {}, pause() {}, destroy: () => root.remove() }
}

const YT = 'https://www.youtube-nocookie.com'
const YT_ERRORS: Record<number, string> = {
  2: 'YouTube does not recognise this video.', 5: 'YouTube could not play this video.', 100: 'This video was removed or is private.',
  101: 'The owner does not allow this video outside YouTube.', 150: 'The owner does not allow this video outside YouTube.',
  153: 'YouTube refused to play inside another page.',
}

function youtubeSlide(key: string, item: SceneItem, o: MediaOptions): Slide {
  const root = el('slide')
  const f = el('', 'iframe') as HTMLIFrameElement
  const list = item.url.startsWith('playlist:') ? item.url.slice(9) : null
  const q = new URLSearchParams({
    autoplay: '1', mute: '1', controls: '0', loop: '1', playsinline: '1', rel: '0', iv_load_policy: '3', disablekb: '1', fs: '0',
    enablejsapi: '1', origin: location.origin, ...(list ? { listType: 'playlist', list } : { playlist: item.url }),
  })
  f.src = `${YT}/embed/${list ? 'videoseries' : item.url}?${q}`
  f.allow = 'autoplay; encrypted-media'
  f.referrerPolicy = 'strict-origin-when-cross-origin'
  f.tabIndex = -1
  root.append(f)
  let wanted = 0
  const say = (func: string, args: unknown[] = []) => f.contentWindow?.postMessage(JSON.stringify({ event: 'command', func, args }), YT)

  // YouTube picks quality from the player's size, so lay it out at the chosen
  // height and scale it up. Always 16:9, and large enough to cover the screen.
  const size = (w: number, h: number) => {
    const cover = Math.max(h, (w * 9) / 16)
    const lay = Math.min(cover, o.performance.videoHeight)
    Object.assign(f.style, { width: `${(lay * 16) / 9}px`, height: `${lay}px`, transform: `translate(-50%,-50%) scale(${(cover / lay) * 1.02})` })
  }
  size(o.width, o.height)

  let onMessage: (e: MessageEvent) => void
  let hello = 0
  const ready = new Promise<void>((ok, fail) => {
    const late = window.setTimeout(() => fail(new Error('YouTube did not start in time.')), 25_000)
    const end = (f: () => void) => { clearTimeout(late); f() }
    hello = window.setInterval(() => f.contentWindow?.postMessage(JSON.stringify({ event: 'listening', id: 1 }), YT), 400)
    onMessage = (e) => {
      if (e.origin !== YT || e.source !== f.contentWindow) return
      let m: any
      try { m = JSON.parse(e.data) } catch { return }
      clearInterval(hello)
      if (m.event === 'onError' || m.info?.videoData?.errorCode) {
        end(() => fail(new Error(YT_ERRORS[m.info?.videoData?.errorCode ?? m.info] ?? 'YouTube could not play this video.')))
      }
      if (m.info?.playerState === 1) {
        // Give the title overlay a moment to fade before showing the player.
        end(() => setTimeout(() => { ok(); slide.volume!(wanted) }, 1200))
        if (o.paused()) say('pauseVideo')
      }
    }
    addEventListener('message', onMessage)
  })
  const slide: Slide = {
    key, el: root, ready, moving: false,
    play: () => say('playVideo'),
    pause: () => say('pauseVideo'),
    volume(v) {
      wanted = v
      if (v === 0) say('mute')
      else { say('unMute'); say('setVolume', [Math.round(v * 100)]) }
    },
    resize: size,
    destroy() { clearInterval(hello); removeEventListener('message', onMessage); f.src = 'about:blank'; root.remove() },
  }
  return slide
}

// ---------- scenes ----------

function sceneSlide(key: string, item: SceneItem): Slide {
  const view = new SceneView(item.url)
  const root = el('slide')
  root.append(view.canvas)
  return {
    key, el: root, ready: Promise.resolve(), moving: true,
    draw: (t, q) => view.draw(t, q * 0.6),
    pixels: () => (view.canvas.width > 1 ? view.canvas : null),
    play() {}, pause() {},
    destroy() { view.destroy(); root.remove() },
  }
}
