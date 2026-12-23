/** Every setting by the name on screen, with the other words people use for it. */
const LIST: [page: string, labels: string][] = [
  ['wall', 'Change every: interval timer speed frequency rotate|Order: shuffle random sequence|Show favourites twice as often|New picture when Pasteup starts|New picture when I unlock the screen|Monitors: screens displays span stretch same|What to show: mode'],
  ['library', 'Boards you follow: pinterest feed sync playlist folder|Search titles: find picture'],
  ['modes', 'Schedule: time day automatic|Create mode: category group'],
  ['themes', 'Yours: save share theme file|Surprise me: random look'],
  ['look', 'Fit: crop fill collage side by side blurred edges stretch|Gap between: spacing|Changing pictures: transition animation fade slide|Movement: drift parallax follow mouse zoom|Colour: filter|Brightness: darker lighter|Contrast|Colour strength: saturation grey black white|Hue shift|Blur|Dark edges: vignette|Film grain: noise|Tint: overlay|Evening light: night dim warm blue light schedule'],
  ['effects', 'Ripples: water|Lake: reflection water|Wet window: rain glass drops|Rain|Bubbles|Snow: winter|Fog: mist|Petals: blossom spring|Leaves: autumn|Heat haze|Fireflies|Embers: fire sparks|Stars|Shooting stars: meteors|Floating lights: dust bokeh|Scanlines: crt retro'],
  ['clock', 'Show a clock: time|Face: analog digital flip ring words|Font|Weight: bold thin|Letter spacing|Place: position corner|Colours|24-hour time: 12 am pm|Show seconds|Show the date: day|Behind the clock: glass background plate|Another time zone: world|Greeting: name hello|Weather: temperature|Countdown: event|Note: text reminder|Name of the picture: caption title credit|Processor and memory use: cpu ram stats'],
  ['desktop', 'Taskbar: transparent hide centre|Hide desktop icons|System colours: dark light windows|System wallpaper: lock screen keep'],
  ['settings', 'Wallpaper: live plain static|Rest when: pause covered fullscreen game|Rest on battery: laptop power|Rest while the screen is locked|Rest for programs: game app pause|Free its memory: ram release|Smoothness: fps frame rate|Effect detail: quality|YouTube size: resolution 4k|Video sound: volume mute audio|Keys: shortcut hotkey keyboard|Appearance: dark light|Accent: colour|Start when I sign in: autostart startup boot|Start without opening this window: hidden tray|Downloaded: cache storage clear|Save a backup: export|Restore from a file: import|Reset all settings: default'],
]
export interface Hit { page: string; label: string }
const ALL = LIST.flatMap(([page, items]) => items.split('|').map((x) => { const [label, words = ''] = x.split(':'); return { page, label, words: `${label} ${words}`.toLowerCase() } }))

export function search(text: string): Hit[] {
  const parts = text.toLowerCase().split(/\s+/).filter(Boolean)
  if (!parts.length) return []
  // Match from the start of a word: "rain" should not find "grain".
  const has = (words: string, p: string) => words.split(/[^a-z0-9]+/).some((w) => w.startsWith(p))
  const own = (h: { label: string }) => (has(h.label.toLowerCase(), parts[0]) ? 0 : 1)
  return ALL.filter((h) => parts.every((p) => has(h.words, p))).sort((a, b) => own(a) - own(b)).slice(0, 9)
}

/** Scrolls to the setting on a page that has just opened, and lets it glow once. */
export function reveal(label: string) {
  const names = document.querySelectorAll<HTMLElement>('.body h2, .body label, .body .label, .body .name, .body b, .body .btn')
  const at = [...names].find((e) => e.textContent?.trim().startsWith(label))
  const box = at?.closest<HTMLElement>('.setting, .switch') ?? at
  box?.scrollIntoView({ block: 'center', behavior: 'smooth' })
  box?.animate([{ boxShadow: '0 0 0 6px color-mix(in srgb, var(--accent) 35%, transparent)', borderRadius: '6px' }, { boxShadow: '0 0 0 6px transparent', borderRadius: '6px' }], { duration: 1800, easing: 'ease-in' })
}
