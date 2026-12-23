import type { Clock } from '../shared/types'

const h = (cls: string, text = '') => { const e = document.createElement('div'); e.className = cls; e.textContent = text; return e }
const two = (n: number) => String(n).padStart(2, '0')

export interface Now { h: number; m: number; s: number; date: Date }

/** Wall time in another zone, or here when the zone is empty or unknown. */
export function timeIn(zone: string, date = new Date()): Now {
  if (zone) {
    try {
      const p = new Intl.DateTimeFormat('en-GB', { timeZone: zone, hour: 'numeric', minute: 'numeric', second: 'numeric', hourCycle: 'h23' }).formatToParts(date)
      const g = (t: string) => Number(p.find((x) => x.type === t)?.value ?? 0)
      return { h: g('hour'), m: g('minute'), s: g('second'), date }
    } catch { /* unknown zone: fall through */ }
  }
  return { h: date.getHours(), m: date.getMinutes(), s: date.getSeconds(), date }
}

const NUM = ['twelve', 'one', 'two', 'three', 'four', 'five', 'six', 'seven', 'eight', 'nine', 'ten', 'eleven']
const STEP = ['', 'five', 'ten', 'a quarter', 'twenty', 'twenty-five', 'half']

export function inWords(hour: number, minute: number): string {
  const n = Math.round(minute / 5) % 12
  const up = minute >= 58 ? 1 : 0
  const past = n <= 6
  const name = NUM[(hour + up + (past ? 0 : 1)) % 12]
  if (n === 0) return `It’s ${name} o’clock`
  return `It’s ${STEP[past ? n : 12 - n]} ${past ? 'past' : 'to'} ${name}`
}

const DATES: Record<Clock['dateStyle'], Intl.DateTimeFormatOptions> = {
  long: { weekday: 'long', day: 'numeric', month: 'long' }, medium: { weekday: 'short', day: 'numeric', month: 'short' },
  short: { day: 'numeric', month: 'numeric', year: 'numeric' }, iso: { day: '2-digit', month: '2-digit', year: 'numeric' },
}
export function dateText(style: Clock['dateStyle'], date: Date, zone = ''): string {
  // Swedish dates are written the ISO way: 2026-12-23.
  return new Intl.DateTimeFormat(style === 'iso' ? 'sv-SE' : undefined, { ...(DATES[style] ?? DATES.long), timeZone: safeZone(zone) }).format(date)
}

export class ClockView {
  readonly el = h('widget clock')
  private face = h('face')
  private date = h('date')
  private label = h('zone')
  private timer = 0
  private last = ''
  private cfg!: Clock

  constructor() { this.el.append(this.label, this.face, this.date) }

  update(c: Clock) {
    const rebuilt = !this.cfg || this.cfg.face !== c.face || this.cfg.hour24 !== c.hour24 || this.cfg.seconds !== c.seconds
    this.cfg = c
    this.el.hidden = !c.on
    this.el.dataset.face = c.face
    this.el.dataset.plate = c.plate
    const s = this.el.style
    s.setProperty('--size', String(c.size))
    s.setProperty('--ink', c.color)
    s.setProperty('--accent', c.accent)
    s.setProperty('--plate', c.plateColor)
    s.setProperty('--plate-a', `${c.plateOpacity * 100}%`)
    s.setProperty('--radius', String(c.plateRadius))
    s.setProperty('--shadow', String(c.shadow))
    s.setProperty('--spacing', String(c.spacing ?? 0))
    s.setProperty('--date', String(c.dateSize ?? 1))
    s.fontFamily = `"${c.font}", system-ui, sans-serif`
    s.fontWeight = String(c.weight)
    s.opacity = String(c.opacity)
    this.label.textContent = c.label
    this.label.hidden = !c.label
    this.date.hidden = !c.date
    if (rebuilt) { this.last = ''; this.face.replaceChildren() }
    clearTimeout(this.timer)
    if (c.on) this.tick()
  }

  /** Wakes once a second only when seconds are visible, else once a minute. */
  private resting = false
  private tick = () => {
    const c = this.cfg
    this.draw(timeIn(c.zone))
    const step = this.resting ? 60_000 : (c.seconds ? 1000 : 60_000)
    this.timer = window.setTimeout(this.tick, step - (Date.now() % step) + 15)
  }
  /** Resting clocks still turn once a minute, so an uncovered desktop never shows an old time. */
  pause() { this.resting = true; if (this.cfg?.on) { clearTimeout(this.timer); this.tick() } }
  stop() { clearTimeout(this.timer) }
  resume() { this.resting = false; if (this.cfg?.on) { clearTimeout(this.timer); this.tick() } }

  private draw(n: Now) {
    const c = this.cfg
    this.date.textContent = dateText(c.dateStyle, n.date, c.zone)
    const hour = c.hour24 ? n.h : n.h % 12 || 12
    const hh = c.hour24 ? two(hour) : String(hour), mm = two(n.m), ss = two(n.s)
    const f = this.face
    switch (c.face) {
      case 'stacked': f.replaceChildren(h('', two(hour)), h('second-line', mm), ...(c.seconds ? [h('small', ss)] : [])); break
      case 'words': f.textContent = inWords(n.h, n.m); break
      case 'analog': this.analog(n); break
      case 'ring': this.ring(n, `${hh}:${mm}`); break
      case 'flip': this.flip([hh.padStart(2, '0'), mm, ...(c.seconds ? [ss] : [])]); break
      default: {
        const colon = () => { const e = document.createElement('span'); e.className = 'colon'; e.textContent = ':'; return e }
        const small = document.createElement('small')
        small.textContent = (c.seconds ? ss : '') + (c.hour24 ? '' : (c.seconds ? ' ' : '') + (n.h < 12 ? 'am' : 'pm'))
        f.replaceChildren(hh, colon(), mm, ...(small.textContent ? [small] : []))
      }
    }
  }

  private analog(n: Now) {
    if (!this.last) {
      const ticks = Array.from({ length: 60 }, (_, i) => `<line class="${i % 5 ? 'min' : 'hr'}" x1="50" x2="50" y1="3" y2="${i % 5 ? 4.6 : 8}" transform="rotate(${i * 6} 50 50)"/>`).join('')
      this.face.innerHTML = `<svg viewBox="0 0 100 100"><g>${ticks}</g><line class="hand h" x1="50" y1="55" x2="50" y2="26"/><line class="hand m" x1="50" y1="57" x2="50" y2="12"/><line class="hand s" x1="50" y1="60" x2="50" y2="8"/><circle cx="50" cy="50" r="1.8"/></svg>`
      this.last = 'built'
    }
    const set = (q: string, deg: number) => this.face.querySelector(q)!.setAttribute('transform', `rotate(${deg} 50 50)`)
    set('.h', (n.h % 12) * 30 + n.m / 2)
    set('.m', n.m * 6 + n.s / 10)
    set('.s', n.s * 6)
    ;(this.face.querySelector('.s') as SVGElement).style.display = this.cfg.seconds ? '' : 'none'
  }

  private ring(n: Now, text: string) {
    const r = 46, len = 2 * Math.PI * r
    const part = this.cfg.seconds ? (n.m * 60 + n.s) / 3600 : n.m / 60
    if (!this.last) {
      this.face.innerHTML = `<svg viewBox="0 0 100 100"><circle class="track" cx="50" cy="50" r="${r}"/><circle class="arc" cx="50" cy="50" r="${r}" transform="rotate(-90 50 50)" stroke-dasharray="${len}"/></svg><b></b>`
      this.last = 'built'
    }
    ;(this.face.querySelector('.arc') as SVGElement).style.strokeDashoffset = String(len * (1 - part))
    this.face.querySelector('b')!.textContent = text
  }

  private flip(parts: string[]) {
    if (this.face.children.length !== parts.length) {
      this.face.replaceChildren(...parts.map((p) => { const e = h('leaf'); e.dataset.v = p; e.innerHTML = '<i class="top"></i><i class="bottom"></i><i class="flap"></i>'; for (const i of e.children) i.textContent = p; return e }))
      return
    }
    parts.forEach((p, i) => {
      const e = this.face.children[i] as HTMLElement
      if (e.dataset.v === p) return
      const [top, bottom, flap] = e.children as unknown as HTMLElement[]
      flap.textContent = e.dataset.v!
      top.textContent = p
      e.dataset.v = p
      flap.animate([{ transform: 'rotateX(0)' }, { transform: 'rotateX(-90deg)' }], { duration: 260, easing: 'ease-in', fill: 'forwards' }).finished
        .then((a) => { bottom.textContent = p; flap.textContent = p; a.cancel() }, () => {})
    })
  }
}

function safeZone(z: string): string | undefined {
  if (!z) return undefined
  try { new Intl.DateTimeFormat('en', { timeZone: z }); return z } catch { return undefined }
}
