import { describe, expect, it } from 'vitest'
import { search } from '../app/find'
import { dateText, inWords, timeIn } from './clock'
import { arrange } from './media'
import { countdown, greeting, weatherName } from './widgets'

const WIDE = 16 / 9

describe('arrange', () => {
  it('fills the screen when little is lost', () => expect(arrange([3 / 2], WIDE, 'smart', 0).mode).toBe('cover'))
  it('hangs portrait pins side by side, using the full width', () => {
    const r = arrange([2 / 3, 2 / 3, 2 / 3, 2 / 3], WIDE, 'smart', 0)
    expect(r.mode).toBe('collage')
    expect(r.widths).toHaveLength(3)
    expect(r.widths.reduce((a, b) => a + b)).toBeCloseTo(1)
  })
  it('leaves room for gaps', () => {
    const r = arrange([2 / 3, 2 / 3, 2 / 3], WIDE, 'collage', 0.01)
    expect(r.widths.reduce((a, b) => a + b) + 0.02).toBeCloseTo(1)
  })
  it('uses a blurred backdrop when a portrait picture is alone', () => expect(arrange([2 / 3], WIDE, 'smart', 0).mode).toBe('backdrop'))
  it('fills a portrait monitor with a portrait picture', () => expect(arrange([2 / 3, 2 / 3], 9 / 16, 'smart', 0).mode).toBe('cover'))
})

describe('clock', () => {
  it.each([[9, 0, 'It’s nine o’clock'], [9, 15, 'It’s a quarter past nine'], [9, 30, 'It’s half past nine'], [9, 45, 'It’s a quarter to ten'],
    [11, 58, 'It’s twelve o’clock'], [23, 40, 'It’s twenty to twelve'], [12, 50, 'It’s ten to one'], [0, 2, 'It’s twelve o’clock']])(
    '%i:%i in words', (h, m, s) => expect(inWords(h, m)).toBe(s))
  it('reads other time zones', () => expect(timeIn('Asia/Tokyo', new Date('2026-01-01T15:30:00Z'))).toMatchObject({ h: 0, m: 30 }))
  it('survives an unknown zone', () => expect(timeIn('Mars/Base').h).toBe(new Date().getHours()))
})

describe('widgets', () => {
  it('greets by time of day', () => { expect(greeting(8, ' Ana ')).toBe('Good morning, Ana'); expect(greeting(20, '')).toBe('Good evening') })
  it('counts down from local midnight', () => {
    const now = new Date(2026, 0, 1, 12).getTime()
    expect(countdown('2026-01-11', now)).toBe('9 days')
    expect(countdown('2026-01-02', now)).toBe('12 h 0 min')
    expect(countdown('2025-01-01', now)).toBe('Today')
    expect(countdown('nonsense', now)).toBe('')
  })
  it('names the weather', () => { expect(weatherName(0)).toBe('Clear'); expect(weatherName(95)).toBe('Thunderstorm') })
})

describe('finding a setting', () => {
  it('knows other words for it', () => expect(search('ram').map((h) => h.label)).toContain('Free its memory'))
  it('puts a match on the name first', () => expect(search('rain')[0].label).toBe('Rain'))
  it('needs every word', () => expect(search('taskbar banana')).toEqual([]))
})

describe('dateText', () => {
  it('writes ISO dates in ISO order', () => expect(dateText('iso', new Date(2026, 11, 23))).toBe('2026-12-23'))
  it('survives an unknown zone', () => expect(dateText('iso', new Date(2026, 11, 23), 'Mars/Base')).toBe('2026-12-23'))
})
