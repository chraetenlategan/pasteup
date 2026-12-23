export type GL = WebGL2RenderingContext

export function context(canvas: HTMLCanvasElement, alpha: boolean): GL | null {
  return canvas.getContext('webgl2', { alpha, premultipliedAlpha: true, antialias: false, depth: false, powerPreference: 'low-power' })
}

export class Program {
  private at = new Map<string, WebGLUniformLocation | null>()
  readonly handle: WebGLProgram
  constructor(private gl: GL, vert: string, frag: string) {
    const p = gl.createProgram()!
    for (const [type, src] of [[gl.VERTEX_SHADER, vert], [gl.FRAGMENT_SHADER, frag]] as const) {
      const s = gl.createShader(type)!
      gl.shaderSource(s, '#version 300 es\nprecision highp float;\n' + src)
      gl.compileShader(s)
      if (!gl.getShaderParameter(s, gl.COMPILE_STATUS) && !gl.isContextLost()) throw new Error(gl.getShaderInfoLog(s) ?? 'shader')
      gl.attachShader(p, s)
    }
    gl.linkProgram(p)
    if (!gl.getProgramParameter(p, gl.LINK_STATUS) && !gl.isContextLost()) throw new Error(gl.getProgramInfoLog(p) ?? 'link')
    this.handle = p
  }
  use() { this.gl.useProgram(this.handle) }
  set(name: string, ...v: number[]) {
    if (!this.at.has(name)) this.at.set(name, this.gl.getUniformLocation(this.handle, name))
    const l = this.at.get(name)!
    const gl = this.gl
    if (v.length === 1) gl.uniform1f(l, v[0])
    else if (v.length === 2) gl.uniform2f(l, v[0], v[1])
    else if (v.length === 3) gl.uniform3f(l, v[0], v[1], v[2])
    else gl.uniform4f(l, v[0], v[1], v[2], v[3])
  }
}

/** One triangle that covers the screen; `uv` runs 0..1 from the top left. */
export const FULL = `
out vec2 uv;
void main() {
  vec2 p = vec2(gl_VertexID == 1 ? 3. : -1., gl_VertexID == 2 ? 3. : -1.);
  uv = vec2(p.x * .5 + .5, .5 - p.y * .5);
  gl_Position = vec4(p, 0, 1);
}`

export const NOISE = `
float hash(vec2 p) { p = fract(p * vec2(123.34, 456.21)); p += dot(p, p + 45.32); return fract(p.x * p.y); }
vec2 hash2(vec2 p) { float n = hash(p); return vec2(n, hash(p + n + 17.1)); }
float noise(vec2 p) {
  vec2 i = floor(p), f = fract(p); f = f * f * (3. - 2. * f);
  return mix(mix(hash(i), hash(i + vec2(1, 0)), f.x), mix(hash(i + vec2(0, 1)), hash(i + vec2(1, 1)), f.x), f.y);
}
float fbm(vec2 p) { float a = .5, s = 0.; for (int i = 0; i < 4; i++) { s += a * noise(p); p = p * 2.03 + 11.7; a *= .5; } return s; }
`

export function rgb(hex: string): [number, number, number] {
  const n = parseInt(hex.replace('#', '').padEnd(6, '0').slice(0, 6), 16) || 0
  return [(n >> 16) / 255, ((n >> 8) & 255) / 255, (n & 255) / 255]
}

/** Matches the canvas to its box; returns false while it has no size. */
export function fit(canvas: HTMLCanvasElement, quality: number, maxHeight = 2160): boolean {
  const h0 = canvas.clientHeight * devicePixelRatio
  const k = Math.min(1, maxHeight / Math.max(1, h0)) * quality
  const w = Math.round(canvas.clientWidth * devicePixelRatio * k)
  const h = Math.round(h0 * k)
  if (!w || !h) return false
  if (canvas.width !== w || canvas.height !== h) { canvas.width = w; canvas.height = h }
  return true
}
