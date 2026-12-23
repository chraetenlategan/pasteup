import type { Position, Scene, Style, Transition } from '../shared/types'
import './stage.css'
import { ClockView } from './clock'
import { Particles, Water, WATER } from './effects'
import { makeSlide, slideKey, type Slide } from './media'
import { WidgetsView } from './widgets'

export interface StageOptions {
  preview?: boolean
  onShown?(id: string): void
  onFailed?(id: string, reason: string): void
}

const KINDS: Transition['kind'][] = ['fade', 'slide', 'unroll', 'zoom', 'iris', 'blur', 'wipe', 'doors', 'push']

function frames(kind: Transition['kind']): [Keyframe[], Keyframe[]] {
  const stay = [{ opacity: 1 }, { opacity: 1 }]
  switch (kind) {
    case 'slide': return [[{ transform: 'translateX(100%)' }, { transform: 'none' }], [{ transform: 'none' }, { transform: 'translateX(-35%)' }]]
    case 'unroll': return [[{ clipPath: 'inset(0 0 100% 0)' }, { clipPath: 'inset(0)' }], stay]
    case 'zoom': return [[{ opacity: 0, transform: 'scale(1.18)' }, { opacity: 1, transform: 'none' }], stay]
    case 'iris': return [[{ clipPath: 'circle(0 at 50% 50%)' }, { clipPath: 'circle(75% at 50% 50%)' }], stay]
    case 'wipe': return [[{ clipPath: 'polygon(0 0, 0 0, -40% 100%, -40% 100%)' }, { clipPath: 'polygon(0 0, 140% 0, 100% 100%, -40% 100%)' }], stay]
    case 'doors': return [[{ clipPath: 'inset(0 50%)' }, { clipPath: 'inset(0)' }], [{ transform: 'none' }, { transform: 'scale(1.06)' }]]
    case 'push': return [[{ transform: 'translateY(100%)' }, { transform: 'none' }], [{ transform: 'none' }, { transform: 'translateY(-100%)' }]]
    case 'blur': return [[{ opacity: 0, filter: 'blur(3vh)' }, { opacity: 1, filter: 'blur(0)' }], [{ filter: 'blur(0)' }, { filter: 'blur(3vh)' }]]
    default: return [[{ opacity: 0 }, { opacity: 1 }], stay]
  }
}

/** One monitor's wallpaper. Give it a scene; it works out what changed. */
export class Stage {
  private media = this.div('media')
  private tint = this.div('tint')
  private vignette = this.div('vignette')
  private grain = this.div('grain')
  private front = this.div('front')
  private night = this.div('night')
  private clock = new ClockView()
  private widgets: WidgetsView
  private groups = new Map<Position, HTMLElement>()
  private water: Water | null = null
  private particles: Particles | null = null
  private scene: Scene | null = null
  private slide: Slide | null = null
  private coming: Slide | null = null
  private running = false
  private timer = 0
  private raf = 0
  private clockStart = performance.now()
  private t = Math.random() * 500
  private aim = { x: 0, y: 0 }
  private lean = { x: 0, y: 0 }
  private watcher: ResizeObserver

  constructor(private root: HTMLElement, private o: StageOptions = {}) {
    root.classList.add('stage')
    root.append(this.media, this.tint, this.vignette, this.grain, this.front, this.night)
    this.widgets = new WidgetsView(this.front)
    this.front.append(this.clock.el)
    this.watcher = new ResizeObserver(() => this.measure())
    this.watcher.observe(root)
    this.measure()
  }

  private div(cls: string) { const d = document.createElement('div'); d.className = cls; return d }
  private measure() {
    const { clientWidth: w, clientHeight: h } = this.root
    this.root.style.setProperty('--u', `${h / 100}px`)
    this.slide?.resize?.(this.media.clientWidth || w, this.media.clientHeight || h)
    this.wake()
  }
  private get paused() { return !!this.scene?.paused && !this.o.preview }

  update(scene: Scene) {
    const was = this.scene
    this.scene = scene
    this.place(scene)
    this.look(scene.style)
    this.clock.update(scene.style.clock)
    this.widgets.update(scene.style.widgets, scene.items[0])
    this.dusk(scene.night)
    this.anchor(scene.style)
    const key = slideKey(scene)
    if (key !== (this.coming ?? this.slide)?.key) void this.change(scene)
    this.slide?.volume?.(this.o.preview ? 0 : scene.performance.volume)
    if (was?.paused !== scene.paused) this.rest()
    else this.wake()
  }

  /** For a picture stretched over several monitors, show only our part. */
  private place({ monitor: m, span: s }: Scene) {
    const css = m && s
      ? { left: `${(-(m.x - s.x) / m.width) * 100}%`, top: `${(-(m.y - s.y) / m.height) * 100}%`, width: `${(s.width / m.width) * 100}%`, height: `${(s.height / m.height) * 100}%` }
      : { left: '0', top: '0', width: '100%', height: '100%' }
    Object.assign(this.media.style, css)
  }

  /** Evening light: multiplies the whole wall by a darker, warmer white. */
  private dusk(n: Scene['night']) {
    const k = n ? 1 - n.dim : 1, w = n?.warmth ?? 0
    this.night.style.backgroundColor = `rgb(${[1, 1 - w * 0.28, 1 - w * 0.62].map((c) => Math.round(255 * k * c)).join(' ')})`
    this.night.hidden = !n
  }

  private look({ look: l, effects }: Style) {
    const f: string[] = []
    if (l.blur) f.push(`blur(calc(var(--u) * ${l.blur * 0.1}))`)
    if (l.brightness !== 1) f.push(`brightness(${l.brightness})`)
    if (l.contrast !== 1) f.push(`contrast(${l.contrast})`)
    if (l.saturate !== 1) f.push(`saturate(${l.saturate})`)
    if (l.hue) f.push(`hue-rotate(${l.hue}deg)`)
    this.media.style.filter = f.join(' ') || 'none'
    this.tint.style.cssText = `background:${l.tint};opacity:${l.tintAmount}`
    this.tint.hidden = !l.tintAmount
    this.vignette.style.opacity = String(l.vignette)
    this.vignette.hidden = !l.vignette
    this.grain.style.opacity = String(l.grain * 0.5)
    this.grain.hidden = !l.grain
    if (l.motion === 'none') this.media.style.transform = l.blur ? 'scale(1.03)' : ''

    const wet = effects.some((e) => WATER.includes(e.kind)), dry = effects.some((e) => !WATER.includes(e.kind))
    if (wet && !this.water) this.media.append((this.water = new Water()).canvas)
    if (!wet && this.water) { this.water.canvas.remove(); this.water = null }
    if (dry && !this.particles) this.vignette.before((this.particles = new Particles()).canvas)
    if (!dry && this.particles) { this.particles.canvas.remove(); this.particles = null }
  }

  /** Things sharing a corner stack up instead of overlapping. */
  private anchor({ clock, widgets }: Style) {
    const seat = (pos: Position) => {
      let g = this.groups.get(pos)
      if (!g) { g = this.div(`anchor ${pos}`); this.front.append(g); this.groups.set(pos, g) }
      return g
    }
    const put = (e: HTMLElement, pos: Position) => { const g = seat(pos); if (e.parentElement !== g) g.append(e) }
    put(this.clock.el, clock.position)
    for (const [n, e] of Object.entries(this.widgets.els)) put(e, widgets[n as keyof typeof widgets].position)
    this.front.style.setProperty('--mx', String(clock.x))
    this.front.style.setProperty('--my', String(clock.y))
  }

  private async change(scene: Scene) {
    this.coming?.destroy()
    const item = scene.items[0]
    const next = makeSlide(scene, {
      look: scene.style.look, performance: scene.performance, preview: !!this.o.preview, paused: () => this.paused,
      width: this.media.clientWidth || innerWidth, height: this.media.clientHeight || innerHeight,
    })
    this.coming = next
    next.el.style.visibility = 'hidden'
    if (this.water) this.water.canvas.before(next.el)
    else this.media.append(next.el)
    if (!this.paused) next.play()
    try {
      await next.ready
    } catch (e) {
      if (this.coming !== next) return
      next.destroy()
      this.coming = null
      this.o.onFailed?.(item.id, (e as Error).message)
      return
    }
    if (this.coming !== next) return
    this.coming = null
    const old = this.slide
    this.slide = next
    next.el.style.visibility = ''
    next.volume?.(this.o.preview ? 0 : scene.performance.volume)
    this.water?.forget()
    this.o.onShown?.(item.id)
    this.wake()

    let { kind, seconds } = this.scene!.style.transition
    if (kind === 'random') kind = KINDS[Math.floor(Math.random() * KINDS.length)]
    if (!old) { kind = 'fade'; seconds = Math.min(seconds, 0.8) }
    if (kind === 'none' || seconds <= 0 || this.paused || matchMedia('(prefers-reduced-motion: reduce)').matches) { old?.destroy(); return }
    const [enter, leave] = frames(kind)
    const timing = { duration: seconds * 1000, easing: 'cubic-bezier(.45,.05,.2,1)', fill: 'both' as const }
    old?.el.animate(leave, timing)
    const a = next.el.animate(enter, timing)
    // The water layer hides both slides, so let it cross over too.
    this.water?.canvas.animate([{ opacity: 0 }, { opacity: 1 }], { duration: seconds * 1000 })
    await a.finished.catch(() => {})
    a.cancel()
    old?.destroy()
  }

  // ---------- frame loop ----------

  private get lively(): boolean {
    const s = this.scene?.style
    return !!s && (!!this.slide?.moving || s.effects.length > 0 || s.look.motion !== 'none')
  }
  private rest() {
    if (this.paused) {
      this.slide?.pause()
      this.clock.pause()
      this.widgets.pause()
      this.stop()
    } else {
      this.slide?.play()
      this.clock.resume()
      this.widgets.resume()
      this.wake()
    }
  }
  /** Starts the loop if anything moves; a still picture costs nothing. */
  private wake() {
    if (this.paused || !this.lively) {
      this.stop()
      // Resting still means showing the right picture: paint one frame.
      if (this.paused) this.paint()
      return
    }
    if (this.running) return
    this.running = true
    this.clockStart = performance.now()
    this.raf = requestAnimationFrame(this.frame)
  }
  private stop() {
    this.running = false
    cancelAnimationFrame(this.raf)
    clearTimeout(this.timer)
  }
  private frame = (now: number) => {
    if (!this.running || !this.scene) return
    const { style, performance: perf } = this.scene
    const fps = this.o.preview ? Math.min(perf.fps, 24) : perf.fps
    const dt = Math.min(0.1, (now - this.clockStart) / 1000)
    this.clockStart = now
    this.t += dt
    this.paint()
    this.move(style, dt)
    if (!this.lively) { this.stop(); return }
    // A timer instead of skipping frames lets the processor sleep in between.
    const wait = 1000 / fps - (performance.now() - now) - 4
    if (wait > 4) this.timer = window.setTimeout(() => { this.raf = requestAnimationFrame(this.frame) }, wait)
    else this.raf = requestAnimationFrame(this.frame)
  }
  private paint() {
    if (!this.scene) return
    const { style, performance: { quality: q } } = this.scene
    this.slide?.draw?.(this.t, q)
    if (this.water) {
      const wet = style.effects.filter((e) => WATER.includes(e.kind))
      const px = this.slide?.pixels?.(q)
      const moving = !!this.slide && (this.slide.moving || px instanceof HTMLVideoElement || !!this.slide.volume)
      this.water.canvas.hidden = !px || !this.water.draw(px, moving, wet, this.t, q)
    }
    this.particles?.draw(style.effects.filter((e) => !WATER.includes(e.kind)), this.t, q)
  }
  private move({ look: l }: Style, dt: number) {
    if (l.motion === 'none') return
    const a = l.motionAmount
    if (l.motion === 'drift') {
      const k = 1.02 + a * 0.12, r = a * 2.6
      this.media.style.transform = `translate(${Math.sin(this.t * 0.05) * r}%,${Math.cos(this.t * 0.037) * r}%) scale(${k + a * 0.06 * Math.sin(this.t * 0.03)})`
    } else {
      const e = 1 - Math.exp(-dt * 5)
      this.lean.x += (this.aim.x - this.lean.x) * e
      this.lean.y += (this.aim.y - this.lean.y) * e
      const r = a * 3
      this.media.style.transform = `translate(${-this.lean.x * r}%,${-this.lean.y * r}%) scale(${1.01 + a * 0.065})`
    }
  }

  /** Mouse position as fractions of the screen. */
  cursor(x: number, y: number) {
    this.aim = { x: x * 2 - 1, y: y * 2 - 1 }
    if (this.running) this.water?.touch(x, y, this.t)
  }
  stats(v: { cpu: number; memory: number }) { this.widgets.stats(v) }
  destroy() {
    this.stop()
    this.watcher.disconnect()
    this.clock.stop()
    this.widgets.destroy()
    this.coming?.destroy()
    this.slide?.destroy()
    this.root.replaceChildren()
  }
}
