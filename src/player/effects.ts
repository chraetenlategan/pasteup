import type { Effect, EffectKind } from '../shared/types'
import { context, fit, FULL, NOISE, Program, rgb } from './gl'

/** Effects that bend the picture itself and so need its pixels. */
export const WATER: EffectKind[] = ['ripples', 'lake', 'glass', 'heat']
const OVERLAY: Partial<Record<EffectKind, number>> = { fog: 0, scanlines: 1 }

interface Spec { id: number; max: number; glow?: boolean }
const PARTICLES: Partial<Record<EffectKind, Spec>> = {
  snow: { id: 0, max: 900 }, rain: { id: 1, max: 900 }, petals: { id: 2, max: 140 }, leaves: { id: 3, max: 110 },
  fireflies: { id: 4, max: 90, glow: true }, embers: { id: 5, max: 260, glow: true }, bubbles: { id: 6, max: 110 },
  stars: { id: 7, max: 420, glow: true }, dust: { id: 8, max: 90, glow: true }, meteors: { id: 9, max: 12, glow: true },
}

/*
 * Particles have no memory: the graphics card works out where each one is from
 * its random seed and the time. The processor only issues one draw call.
 */
const VERT = `
layout(location = 0) in vec4 s;
uniform float kind, t, speed, size, wind, asp;
out vec2 q; out float a; out float tone;
const float TAU = 6.2831853;
void main() {
  vec2 corner = vec2(gl_VertexID & 1, gl_VertexID >> 1) * 2. - 1.;
  q = corner; a = 1.; tone = s.w;
  float depth = mix(.35, 1., s.z), v = mix(.3, 2.2, speed), k = mix(.45, 2.2, size);
  vec2 p = vec2(s.x, s.y), half_ = vec2(.004); float rot = 0.;
  if (kind == 0.) {
    p.y = fract(s.y + t * .06 * v * depth);
    p.x = s.x + sin(t * .5 * v + s.w * TAU) * .012 + t * wind * .05 * depth;
    half_ = vec2(.0045 * k * depth); a = mix(.35, .95, s.z);
  } else if (kind == 1.) {
    float fall = 1.5 * v * depth;
    p.y = fract(s.y + t * fall); p.x = s.x + p.y * wind * .25 + t * wind * .08;
    half_ = vec2(.0009 * k, .028 * k * depth); rot = -atan(wind * .25 * asp, 1.); a = .32 * depth;
  } else if (kind == 2. || kind == 3.) {
    p.y = fract(s.y + t * .05 * v * depth);
    p.x = s.x + sin(t * .7 * v + s.w * TAU) * .03 + t * wind * .07 * depth + p.y * wind * .1;
    rot = t * (.6 + s.w) * v + s.w * TAU;
    half_ = vec2(.012, .012) * k * depth; half_.x *= .25 + .75 * abs(cos(t * (.9 + s.x) * v + s.y * TAU)); a = .92;
  } else if (kind == 4.) {
    vec2 w = vec2(sin(t * .13 * v + s.x * 40.) + sin(t * .21 * v + s.y * 30.), cos(t * .17 * v + s.z * 40.) + sin(t * .11 * v + s.w * 30.));
    p = vec2(s.x, .35 + s.y * .6) + w * .045;
    half_ = vec2(.014 * k * depth); a = pow(.5 + .5 * sin(t * (.6 + s.w) * v + s.z * TAU), 3.);
  } else if (kind == 5.) {
    float life = fract(s.y + t * .09 * v * depth);
    p.y = 1.03 - life * mix(.4, 1.05, s.w); p.x = s.x + sin(life * 9. + s.z * TAU) * .02 + life * wind * .25;
    half_ = vec2(.0055 * k * depth * (1. - life * .6)); a = (1. - life) * (.6 + .4 * sin(t * 9. + s.x * 90.));
  } else if (kind == 6.) {
    p.y = 1.1 - fract(s.y + t * .035 * v * depth) * 1.2; p.x = s.x + sin(t * .6 * v + s.w * TAU) * .012 + (1. - p.y) * wind * .15;
    half_ = vec2(.02 * k * depth * depth); a = .7;
  } else if (kind == 7.) {
    p.y = s.y * s.y * .8; half_ = vec2(.0032 * k * (.4 + s.z * s.z)); a = .35 + .65 * pow(.5 + .5 * sin(t * (.4 + 1.6 * s.w) * v + s.z * 60.), 2.);
  } else if (kind == 8.) {
    p = fract(s.xy + vec2(sin(t * .05 * v + s.z * TAU) * .05 + t * wind * .02, -t * .008 * v * depth));
    half_ = vec2(.035 * k * s.z + .004); a = .16 * sin(fract(s.w + t * .04 * v) * 3.1416);
  } else {
    float cyc = t * .07 * v + s.w * 13., n = floor(cyc), f = fract(cyc);
    vec2 r = fract(vec2(s.x * 57. + n * .37, s.y * 91. + n * .61));
    float go = clamp(f / .09, 0., 1.);
    p = vec2(r.x * 1.1 + .1, r.y * .45) + vec2(-.32 / asp, .16) * go;
    rot = atan(.32, .16); half_ = vec2(.0016 * k, .07 * k); a = sin(go * 3.1416) * step(f, .09);
  }
  if (kind != 4. && kind != 9.) p.x = fract(p.x * .9 + .05) * 1.1 - .05;
  if (kind == 0. || kind == 1. || kind == 2. || kind == 3.) p.y = p.y * 1.12 - .06;
  float c = cos(rot), n = sin(rot);
  vec2 off = mat2(c, n, -n, c) * (corner * half_);
  vec2 xy = vec2(p.x * asp + off.x, p.y + off.y);
  gl_Position = vec4(xy.x / asp * 2. - 1., 1. - xy.y * 2., 0, 1);
}`

const FRAG = `
in vec2 q; in float a; in float tone; out vec4 o; uniform float kind, glow; uniform vec3 color;
void main() {
  float d = length(q), m; vec3 c = color;
  if (kind == 0.) m = smoothstep(1., .25, d);
  else if (kind == 1.) m = (1. - abs(q.x)) * smoothstep(-1., .8, q.y) * smoothstep(1., .85, q.y);
  else if (kind == 2.) {
    float notch = smoothstep(.0, .25, length(q - vec2(0, -1.05)) - .28);
    m = smoothstep(1., .9, length(q * vec2(1.35, 1.))) * notch; c = mix(color, color * vec3(.86, .62, .7), smoothstep(-.6, 1., q.y) * .7 + tone * .15);
  } else if (kind == 3.) {
    float w = (1. - q.y * q.y) * .62; m = smoothstep(w, w - .08, abs(q.x));
    c = mix(color, mix(vec3(.75, .25, .1), vec3(.85, .62, .15), tone), .65) * (1. - .3 * smoothstep(.05, .0, abs(q.x)));
  } else if (kind == 6.) {
    m = smoothstep(1., .92, d) * (.12 + .75 * smoothstep(.7, .97, d)) + smoothstep(.22, .05, length(q - vec2(-.4, .45))) * .8;
  } else if (kind == 8.) m = smoothstep(1., .75, d);
  else if (kind == 9.) m = (1. - abs(q.x)) * pow(clamp(q.y * .5 + .5, 0., 1.), 2.5);
  else { m = pow(max(0., 1. - d), 2.2) + smoothstep(.22, .08, d); }
  float k = clamp(m, 0., 1.) * a;
  o = vec4(c * k, k * (1. - glow));
}`

const OVER = `
in vec2 uv; out vec4 o; uniform float kind, t, asp, amount, speed, size, wind, rows; uniform vec3 color; ${NOISE}
void main() {
  float k;
  if (kind == 0.) {
    vec2 p = uv * vec2(asp, 1.) * mix(3.2, 1., size); float v = mix(.02, .22, speed);
    float n = fbm(p + vec2(-t * v * (.4 + wind), t * v * .12)); n = fbm(p * .8 + n * 1.4 + vec2(-t * v * .5, 0));
    k = smoothstep(.25, .85, n) * amount * (.45 + .55 * uv.y);
  } else {
    float n = mix(700., 180., size); float l = .5 + .5 * cos(uv.y * n * 6.2831);
    k = l * amount * .55 + amount * .12 * smoothstep(.12, 0., abs(fract(uv.y - t * .12 * speed) - .5));
  }
  o = vec4(color * k, k);
}`

/** Everything drawn on top of the picture. */
export class Particles {
  readonly canvas = document.createElement('canvas')
  private gl = context(this.canvas, true)
  private parts?: Program
  private over?: Program
  private buf: WebGLBuffer | null = null
  private vao: WebGLVertexArrayObject | null = null

  constructor() {
    this.canvas.className = 'fx'
    this.canvas.addEventListener('webglcontextlost', (e) => { e.preventDefault(); this.parts = undefined })
    this.canvas.addEventListener('webglcontextrestored', () => this.init())
    this.init()
  }
  private init() {
    const gl = this.gl
    if (!gl) return
    this.parts = new Program(gl, VERT, FRAG)
    this.over = new Program(gl, FULL, OVER)
    this.vao = gl.createVertexArray()
    this.buf = gl.createBuffer()
    gl.bindVertexArray(this.vao)
    gl.bindBuffer(gl.ARRAY_BUFFER, this.buf)
    gl.bufferData(gl.ARRAY_BUFFER, Float32Array.from({ length: 900 * 4 }, Math.random), gl.STATIC_DRAW)
    gl.enableVertexAttribArray(0)
    gl.vertexAttribPointer(0, 4, gl.FLOAT, false, 0, 0)
    gl.vertexAttribDivisor(0, 1)
  }
  draw(effects: Effect[], t: number, quality: number) {
    const gl = this.gl
    if (!gl || !this.parts || !this.over || !fit(this.canvas, quality)) return
    const { width, height } = this.canvas
    gl.viewport(0, 0, width, height)
    gl.clearColor(0, 0, 0, 0)
    gl.clear(gl.COLOR_BUFFER_BIT)
    gl.enable(gl.BLEND)
    gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA)
    gl.bindVertexArray(this.vao)
    for (const e of effects) {
      const over = OVERLAY[e.kind], part = PARTICLES[e.kind]
      const p = part ? this.parts : this.over
      if (!part && over === undefined) continue
      p.use()
      p.set('kind', part ? part.id : over!)
      p.set('t', t); p.set('asp', width / height)
      p.set('speed', e.speed); p.set('size', e.size); p.set('wind', e.wind)
      p.set('color', ...rgb(e.color))
      if (part) {
        p.set('glow', part.glow ? 1 : 0)
        gl.drawArraysInstanced(gl.TRIANGLE_STRIP, 0, 4, Math.max(1, Math.round(part.max * e.amount)))
      } else {
        p.set('amount', e.amount)
        gl.drawArrays(gl.TRIANGLES, 0, 3)
      }
    }
  }
}

const BEND = `
in vec2 uv; out vec4 o;
uniform sampler2D pic; uniform float t, asp; uniform vec4 rip, lake, glass, heat; uniform vec3 mouse[8]; ${NOISE}
vec3 look(vec2 p, float lod) { return textureLod(pic, clamp(p, .001, .999), lod).rgb; }

/* A ring that spreads from c and fades; returns the push away from its centre. */
vec2 ring(vec2 p, vec2 c, float age, float life, float reach) {
  vec2 d = p - c; float l = length(d) + 1e-4, r = age * reach, w = .018 + .02 * age;
  float x = (l - r) / w; float amp = exp(-x * x) * (1. - age / life) * smoothstep(0., .1, age);
  return d / l * amp * sin(x * 2.4);
}
/* Drops on glass: xy is how far each bends the view, z is how much it covers. */
vec3 beads(vec2 p, float n, float seed) {
  vec2 g = p * n, id = floor(g), h = hash2(id + seed), f = fract(g) - .5;
  float life = fract(h.x + t * .04 * (.4 + glass.y)); vec2 d = f - (h - .5) * .55;
  float r = .3 * h.y * smoothstep(0., .08, life) * smoothstep(1., .75, life);
  float m = smoothstep(r, r * .55, length(d)); return vec3(-d * m, m);
}
vec3 runs(vec2 p, float n, float seed) {
  vec2 g = p * vec2(n, n * .22); float col = floor(g.x); float h0 = hash(vec2(col, seed));
  g.y -= t * (.06 + .22 * glass.y) * (.5 + h0) + h0 * 31.;
  vec2 id = vec2(col, floor(g.y)); vec2 h = hash2(id + seed); if (h.x > .62) return vec3(0);
  vec2 f = vec2(fract(g.x) - .5, fract(g.y));
  float sway = (h.y - .5) * .5 + sin(f.y * 11. + h.x * 40.) * .05 * f.y;
  float head = .72 + .1 * sin(t * .7 + h.x * 20.);
  vec2 d = vec2(f.x - sway, (f.y - head) * 4.5); float r = .15 + .1 * h.y;
  float m = smoothstep(r, r * .5, length(d * vec2(1., d.y < 0. ? .8 : 1.)));
  float tail = smoothstep(r * .55, r * .2, abs(d.x)) * smoothstep(head, head - .04, f.y) * smoothstep(.05, .5, f.y);
  vec2 tr = vec2(d.x, fract(f.y * 9.) - .5); float drip = smoothstep(.12, .05, length(tr)) * tail;
  return vec3(-d * m - tr * drip, max(m, max(drip, tail * .55)));
}
void main() {
  vec2 p = uv, a = vec2(asp, 1.); float lod = 0., light = 0.;
  if (lake.x > 0.) {
    float line = 1. - mix(.12, .5, lake.z);
    if (uv.y > line) {
      float k = (uv.y - line) / (1. - line); float near = mix(90., 14., pow(k, .6)); float sp = t * mix(.3, 2., lake.y);
      float w = noise(vec2(uv.x * asp * near * .35, near * 2.2 + sp)) - .5; float w2 = noise(vec2(uv.x * asp * near * .8 + 9., k * 60. - sp * 1.6)) - .5;
      p.y = line - (uv.y - line) * .92 + (w + w2 * .5) * .05 * lake.x * (.25 + k); p.x += (w2 + w * .4) * .025 * lake.x * (.3 + k);
      light -= .1 + .12 * k; light += smoothstep(.28, .5, w) * .18 * lake.x; lod = .6 + k;
      light += .1 * smoothstep(.006, 0., uv.y - line);
    }
  }
  if (rip.x > 0.) {
    vec2 push = vec2(0); float sp = mix(.35, 1.4, rip.y), reach = mix(.12, .38, rip.z);
    for (int i = 0; i < 10; i++) {
      if (float(i) >= 1. + rip.x * 9.) break;
      float c = t * sp * .33 + float(i) * .377; vec2 h = hash2(vec2(float(i) * 3.7, floor(c)));
      push += ring(uv * a, h * a, fract(c) * 3., 3., reach);
    }
    for (int i = 0; i < 8; i++) { float age = t - mouse[i].z; if (age > 0. && age < 2.) push += ring(uv * a, mouse[i].xy * a, age, 2., reach) * .7; }
    p += push / a * .02; light += dot(push, vec2(-.5, -.7)) * .22;
  }
  if (heat.x > 0.) {
    float sp = t * mix(.4, 2.6, heat.y), f = mix(38., 9., heat.z);
    p += (vec2(noise(vec2(uv.x * f * asp, uv.y * f * .6 + sp)), noise(vec2(uv.x * f * asp + 50., uv.y * f * .6 + sp * 1.3))) - .5) * .014 * heat.x * (.25 + .75 * uv.y);
  }
  if (glass.x > 0.) {
    float n = mix(30., 11., glass.z); vec2 g = uv * a;
    vec3 d = beads(g, n * 1.6, 3.) * step(.25, glass.x) + beads(g, n * .9, 8.);
    d += runs(g, n * .7, 1.); if (glass.x > .45) d += runs(g * 1.4 + 3., n * .75, 6.);
    float cover = clamp(d.z, 0., 1.);
    lod = max(lod, mix(1.2 + 3.2 * glass.x, 0., cover)); p += d.xy * .11 / a;
    light += dot(d.xy, vec2(.3, .9)) * .35 + (1. - cover) * .025;
  }
  o = vec4(look(p, lod) + light, 1);
}`

export type Source = HTMLCanvasElement | HTMLVideoElement

/** Redraws the picture through moving water. */
export class Water {
  readonly canvas = document.createElement('canvas')
  private gl = context(this.canvas, false)
  private prog?: Program
  private tex: WebGLTexture | null = null
  private loaded: Source | null = null
  private touches: [number, number, number][] = Array.from({ length: 8 }, () => [0, 0, -9])
  private next = 0
  private last = { x: -1, y: -1, t: 0 }

  constructor() {
    this.canvas.className = 'water'
    this.canvas.addEventListener('webglcontextlost', (e) => { e.preventDefault(); this.prog = undefined; this.loaded = null })
    this.canvas.addEventListener('webglcontextrestored', () => this.init())
    this.init()
  }
  private init() {
    const gl = this.gl
    if (!gl) return
    this.prog = new Program(gl, FULL, BEND)
    this.tex = gl.createTexture()
    gl.bindTexture(gl.TEXTURE_2D, this.tex)
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_LINEAR)
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE)
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE)
  }
  touch(x: number, y: number, t: number) {
    if (Math.hypot(x - this.last.x, y - this.last.y) < 0.025 || t - this.last.t < 0.12) return
    this.last = { x, y, t }
    this.touches[this.next++ % 8] = [x, y, t]
  }
  forget() { this.loaded = null }
  /** `moving` sources are uploaded every frame, still ones only once. */
  draw(src: Source, moving: boolean, effects: Effect[], t: number, quality: number): boolean {
    const gl = this.gl
    if (!gl || !this.prog || !fit(this.canvas, quality, 1440)) return false
    if (moving || this.loaded !== src) {
      try {
        gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGB, gl.RGB, gl.UNSIGNED_BYTE, src)
      } catch {
        return false // pixels are off limits, e.g. a picture from another site
      }
      gl.generateMipmap(gl.TEXTURE_2D)
      this.loaded = src
    }
    gl.viewport(0, 0, this.canvas.width, this.canvas.height)
    this.prog.use()
    this.prog.set('t', t)
    this.prog.set('asp', this.canvas.width / this.canvas.height)
    for (const [name, kind] of [['rip', 'ripples'], ['lake', 'lake'], ['glass', 'glass'], ['heat', 'heat']] as const) {
      const e = effects.find((x) => x.kind === kind)
      this.prog.set(name, e?.amount ?? 0, e?.speed ?? 0, e?.size ?? 0, 0)
    }
    this.touches.forEach((m, i) => this.prog!.set(`mouse[${i}]`, ...m))
    gl.drawArrays(gl.TRIANGLES, 0, 3)
    return true
  }
}
