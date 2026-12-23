import type { SceneItem, Widgets } from '../shared/types'

const WMO: [number, string][] = [
  [0, 'Clear'], [2, 'Partly cloudy'], [3, 'Overcast'], [48, 'Fog'], [57, 'Drizzle'], [67, 'Rain'], [77, 'Snow'], [82, 'Showers'], [86, 'Snow showers'], [99, 'Thunderstorm'],
]
export const weatherName = (code: number) => WMO.find(([max]) => code <= max)?.[1] ?? ''

export function greeting(hour: number, name: string): string {
  const part = hour < 5 ? 'Good night' : hour < 12 ? 'Good morning' : hour < 18 ? 'Good afternoon' : 'Good evening'
  return name.trim() ? `${part}, ${name.trim()}` : part
}

export function countdown(target: string, now = Date.now()): string {
  // A bare date means local midnight, not UTC.
  const t = new Date(target.length === 10 ? `${target}T00:00` : target).getTime()
  if (!Number.isFinite(t)) return ''
  const left = t - now
  if (left <= 0) return 'Today'
  const days = Math.floor(left / 86_400_000), hours = Math.floor(left / 3_600_000) % 24
  if (days > 1) return `${days} days`
  if (days === 1) return `1 day ${hours} h`
  return `${hours} h ${Math.floor(left / 60_000) % 60} min`
}

type Name = keyof Widgets

/** The small lines of text around the clock. */
export class WidgetsView {
  readonly els = {} as Record<Name, HTMLElement>
  private cfg!: Widgets
  private timer = 0
  private weather: { key: string; at: number; text: string } = { key: '', at: 0, text: '' }

  constructor(private root: HTMLElement) {
    for (const n of ['greeting', 'weather', 'stats', 'countdown', 'note', 'caption'] as Name[]) {
      const e = document.createElement('div')
      e.className = `widget line ${n}`
      e.hidden = true
      root.append(e)
      this.els[n] = e
    }
  }
  update(w: Widgets, showing?: SceneItem) {
    this.cfg = w
    this.els.caption.textContent = [showing?.title, showing?.credit].filter(Boolean).join(' · ')
    for (const n of Object.keys(this.els) as Name[]) {
      this.els[n].hidden = !w[n].on
      this.els[n].style.setProperty('--size', String(w[n].size))
    }
    this.resume()
  }
  resume() { clearTimeout(this.timer); if (this.cfg) this.tick() }
  pause() { clearTimeout(this.timer) }
  stats(v: { cpu: number; memory: number }) { this.els.stats.textContent = `CPU ${v.cpu}%   Memory ${v.memory}%` }

  private tick = () => {
    const w = this.cfg
    if (!Object.values(w).some((x) => x.on)) return
    this.els.greeting.textContent = greeting(new Date().getHours(), w.greeting.name)
    this.els.note.textContent = w.note.text
    const left = w.countdown.date ? countdown(w.countdown.date) : 'Pick a date'
    this.els.countdown.textContent = w.countdown.label ? `${left} · ${w.countdown.label}` : left
    if (!this.els.stats.textContent) this.els.stats.textContent = 'CPU –   Memory –'
    if (w.weather.on) void this.refreshWeather()
    this.timer = window.setTimeout(this.tick, 60_000 - (Date.now() % 60_000) + 50)
  }

  private async refreshWeather() {
    const { lat, lon, units, place } = this.cfg.weather
    const e = this.els.weather
    if (lat == null || lon == null) { e.textContent = 'Choose a place for the weather'; return }
    const key = `${lat},${lon},${units}`
    if (key !== this.weather.key || Date.now() - this.weather.at > 30 * 60_000) {
      this.weather = { key, at: Date.now(), text: key === this.weather.key ? this.weather.text : '…' }
      try {
        const r = await fetch(`https://api.open-meteo.com/v1/forecast?latitude=${lat}&longitude=${lon}&current=temperature_2m,weather_code&temperature_unit=${units}`)
        const c = (await r.json()).current
        this.weather.text = `${Math.round(c.temperature_2m)}° ${weatherName(c.weather_code)}`
      } catch {
        this.weather.at = Date.now() - 25 * 60_000 // try again in five minutes
        if (this.weather.text === '…') this.weather.text = 'Weather unavailable'
      }
    }
    e.textContent = place ? `${this.weather.text} · ${place}` : this.weather.text
  }
  destroy() { clearTimeout(this.timer); this.root.replaceChildren() }
}
