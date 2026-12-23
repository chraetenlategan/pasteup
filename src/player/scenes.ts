import { context, fit, FULL, NOISE, Program, type GL } from './gl'

/** Wallpapers drawn by the graphics card: no file, no download. */
const SCENES: Record<string, string> = {
  aurora: `
    float hills = .8 + .06 * noise(vec2(p.x * 3., 4.)) + .03 * noise(vec2(p.x * 11., 9.));
    c = mix(vec3(.01, .03, .09), vec3(.04, .12, .18), uv.y);
    vec2 g = floor(p * 160.); float st = hash(g);
    c += step(.9975, st) * (.4 + .6 * sin(t * 2. + st * 900.)) * (1. - uv.y);
    for (int i = 0; i < 4; i++) {
      float f = float(i);
      float y = .28 + f * .09 + .16 * (fbm(vec2(p.x * 1.1 + f * 3.1, t * .06 + f)) - .5) * 2.;
      float d = uv.y - y;
      float ray = .55 + .45 * noise(vec2(p.x * 26. + f * 9., t * .35));
      float band = smoothstep(.0, .02, d + .02) * exp(-max(d, 0.) * -0.) * exp(-abs(d) * (d > 0. ? 26. : 5.5));
      c += band * ray * mix(vec3(.1, .95, .55), vec3(.5, .25, .95), f / 3.) * .42;
    }
    c = mix(c, vec3(.008, .018, .03), smoothstep(hills - .003, hills + .003, uv.y));`,
  silk: `
    vec2 q = p * 1.3; float a = 0.;
    for (int i = 0; i < 4; i++) { q += vec2(sin(q.y * 1.7 + t * .11 + a), cos(q.x * 1.4 - t * .09)) * .45; a += 1.3; }
    float s = .5 + .5 * sin(q.x * 3.2 + q.y * 2.1);
    float sh = pow(.5 + .5 * sin(q.x * 3.2 + q.y * 2.1 + .9), 10.);
    c = mix(vec3(.16, .05, .16), vec3(.78, .28, .36), s);
    c = mix(c, vec3(.98, .74, .56), sh * .7);`,
  starfield: `
    vec2 q = (uv - .5) * vec2(asp, 1.);
    float neb = fbm(q * 2.2 + t * .008); float neb2 = fbm(q * 3.1 - t * .006 + 40.);
    c = vec3(.012, .012, .035) + vec3(.22, .08, .3) * pow(neb, 3.) * 1.6 + vec3(.05, .16, .3) * pow(neb2, 3.) * 1.6;
    for (int i = 0; i < 5; i++) {
      float z = fract(float(i) / 5. + t * .012); float sc = mix(16., .8, z);
      vec2 g = q * sc + float(i) * 17.; vec2 id = floor(g); vec2 h = hash2(id);
      float d = length(fract(g) - .2 - .6 * h);
      c += step(.55, h.x) * smoothstep(.07, .0, d) * sin(z * 3.1416) * mix(vec3(.7, .8, 1.), vec3(1., .85, .7), h.y);
    }`,
  contours: `
    float h = fbm(p * 1.7 + vec2(t * .012, -t * .008)) * 11.;
    float w = fwidth(h) * 1.1;
    float line = smoothstep(w, 0., abs(fract(h) - .5) - .0);
    float major = smoothstep(w * 1.6, 0., abs(fract(h / 4.) - .5) * 4.);
    c = mix(vec3(.09, .19, .2), vec3(.14, .31, .3), h / 11.);
    c = mix(c, vec3(.55, .78, .68), line * .35 + major * .3);`,
  dusk: `
    vec2 q = p + .35 * vec2(fbm(p * .9 + t * .02), fbm(p * .9 - t * .017 + 9.));
    float v = uv.y + (q.x - p.x) * .7 - .15;
    c = mix(vec3(.14, .1, .25), vec3(.47, .2, .38), smoothstep(.0, .5, v));
    c = mix(c, vec3(.91, .46, .4), smoothstep(.4, .78, v));
    c = mix(c, vec3(.98, .76, .54), smoothstep(.72, 1.05, v));
    float hill = .84 + .07 * fbm(vec2(p.x * 1.4, 2.)); float hill2 = .9 + .08 * fbm(vec2(p.x * 2.1 + 5., 7.));
    c = mix(c, vec3(.3, .14, .3), smoothstep(hill, hill + .004, uv.y));
    c = mix(c, vec3(.12, .07, .17), smoothstep(hill2, hill2 + .004, uv.y));`,
  lava: `
    float m = 0.;
    for (int i = 0; i < 8; i++) {
      float f = float(i); vec2 h = hash2(vec2(f, 3.));
      vec2 b = vec2(asp * (.5 + .42 * sin(t * (.05 + .06 * h.x) + f * 2.4)), .5 + .55 * sin(t * (.07 + .07 * h.y) + f * 1.7));
      float r = .06 + .09 * h.y; m += r * r / (dot(p - b, p - b) + .0008);
    }
    float e = smoothstep(.85, 1.05, m);
    c = mix(vec3(.13, .04, .16), vec3(.3, .06, .2), uv.y);
    c += vec3(.5, .1, .12) * smoothstep(.2, 1., m) * .5;
    c = mix(c, mix(vec3(.93, .27, .2), vec3(1., .72, .3), smoothstep(1., 3., m)), e);`,
}

export const SCENE_NAMES = Object.keys(SCENES)

export class SceneView {
  readonly canvas = document.createElement('canvas')
  private gl: GL | null
  private prog: Program | null = null
  constructor(name: string) {
    this.gl = context(this.canvas, false)
    if (this.gl) {
      this.prog = new Program(this.gl, FULL, `
        in vec2 uv; out vec4 o; uniform float t, asp; ${NOISE}
        void main() { vec2 p = uv * vec2(asp, 1.); vec3 c = vec3(0); ${SCENES[name] ?? SCENES.dusk}
          c += (hash(gl_FragCoord.xy + fract(t)) - .5) / 128.; o = vec4(c, 1); }`)
    }
  }
  draw(t: number, quality: number) {
    const gl = this.gl
    // Soft pictures: 1080 lines are plenty even on a 4K screen.
    if (!gl || !this.prog || !fit(this.canvas, quality, 1080)) return
    gl.viewport(0, 0, this.canvas.width, this.canvas.height)
    this.prog.use()
    this.prog.set('t', t)
    this.prog.set('asp', this.canvas.width / this.canvas.height)
    gl.drawArrays(gl.TRIANGLES, 0, 3)
  }
  destroy() { this.gl?.getExtension('WEBGL_lose_context')?.loseContext() }
}
