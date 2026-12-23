// The Atlas Mind: a star of light inside a shell that carries the voice, with a glowing cluster for each part of Atlas.
// Every named point is something real (minddata.js). It replaced the liquid orb everywhere on the PC.
//
// Two kinds. 'full' fills its box, can be turned, zoomed and tapped, and names its clusters. 'mini' is the same Mind
// small: the floating one, the chat's corner, the listening screen, alarms.
//
// Kept light: nothing is drawn while it can't be seen, 30 frames a second at rest, fewer still when Atlas's window
// isn't in use, and fewer pixels if the graphics chip can't keep up. With no graphics chip, one still picture is drawn
// by the processor and only breathes.
import { LV, LF, PV, PF, QV, BF, CF } from './mindshaders.js';
import { partsFrom, shapeOf, MAX_NODES } from './minddata.js';

// ------------------------------------------------------------------ what every Mind shows (app.js says where from)

let source = () => ({}), parts = partsFrom(), shape = shapeOf(parts);
const minds = new Set();
export function setSource(f) { source = f; refresh(); }
export function refresh() {
  try { parts = partsFrom(source()); } catch (e) { console.warn('mind data', e); return; }
  const s = shapeOf(parts), rebuilt = s !== shape; shape = s;
  for (const m of [...minds]) { if (!m.el.isConnected && m.seen) { m.destroy(); continue; } m.update(rebuilt); }
}

// ------------------------------------------------------------------ the shape: points and lines, always built the same way

const mix = (a, b, t) => a.map((x, i) => x + (b[i] - x) * t);
const norm = (a) => { const l = Math.hypot(...a) || 1; return a.map((x) => x / l); };
const dist = (a, b) => Math.hypot(a[0] - b[0], a[1] - b[1], a[2] - b[2]);
const ease = (a, b, x) => { x = Math.min(1, Math.max(0, (x - a) / (b - a))); return x * x * (3 - 2 * x); };
const ICE = [0.62, 0.78, 1], WHITE = [0.95, 0.97, 1], XYZ = [0, 1, 2];

function random(seed) { let s = seed; const r = () => { s = (s * 16807) % 2147483647; return s / 2147483647; }; return { r, g: () => { let t = 0; for (let i = 0; i < 4; i++) t += r(); return (t - 2) * 0.9; } }; }

/** points: xyz rgb size group seed kind. lines: a b rgb from to phase group width light. */
function build(list, mini) {
  const pts = [], seg = [], places = []; let { r, g } = random(7);
  const P = (p, c, s, gr, k) => pts.push(...p, ...c, s, gr, r(), k);
  const L = (a, b, c, t0, t1, ph, gr, w, l) => seg.push(...a, ...b, ...c, t0, t1, ph, gr, w, l);
  const path = (f, n, c, gr, w, l) => { const ph = r(); let a = f(0); for (let i = 1; i <= n; i++) { const b = f(i / n); L(a, b, c, (i - 1) / n, i / n, ph, gr, w, l); a = b; } };
  // the star: long points along the axes, shorter ones between
  const dirs = [];
  for (const s of [1, -1]) {
    dirs.push([[s, 0, 0], 0.92], [[0, s, 0], 0.92], [[0, 0, s], 0.8]);
    for (const a of [1, -1]) dirs.push([norm([s, a, 0]), 0.62], [norm([s, 0, a]), 0.5], [norm([0, s, a]), 0.5]);
  }
  for (let i = 0; i < (mini ? 700 : 1700); i++) {
    const [d, len] = dirs[i % dirs.length], t = r() ** 1.7, w = 0.15 * (1 - t) ** 1.6 + 0.006;
    P(XYZ.map((k) => d[k] * t * len + g() * w), mix(WHITE, [0.45, 0.5, 1], t * 0.9), 1.5 + r() * 1.8, 6, 0);
  }
  // the shell that carries the voice
  const n = mini ? 200 : 460, shell = [];
  for (let i = 0; i < n; i++) { const y = 1 - (2 * (i + 0.5)) / n, q = Math.sqrt(1 - y * y), a = i * 2.39996; shell.push([Math.cos(a) * q, y, Math.sin(a) * q]); }
  const gap = (p) => 0.5 + 0.5 * Math.sin(p[0] * 3.1 + 1) * Math.sin(p[1] * 2.7 + p[2] * 1.9);
  for (let i = 0; i < n; i++) {
    const p = shell[i]; P(p, mix(ICE, [0.55, 0.4, 1], r()), (gap(p) < 0.42 ? 1.1 : 2) + r() * 1.6, 7, 1);
    if (gap(p) < 0.42) continue;   // left open: a half-finished constellation, not a neat ball
    for (const j of nearest(shell, i, 3)) if (j > i && gap(shell[j]) > 0.3) L(p, shell[j], [0.42, 0.55, 1], 0, 1, r(), 7, 0.8, 0.34);
  }
  // loose threads
  for (let i = 0; i < (mini ? 46 : 120); i++) {
    const d = norm([g(), g(), g() * 0.55]), q = norm([g(), g(), g()]), len = 0.6 + r() * (mini ? 1.2 : 1.7), bend = (r() - 0.5) * 0.9, c = mix(ICE, [0.5, 0.42, 1], r());
    const f = (t) => XYZ.map((k) => d[k] * (1 + len * t) + q[k] * bend * t * t + q[(k + 1) % 3] * 0.09 * Math.sin(t * 7 + i));
    path(f, mini ? 9 : 14, c, 6, 0.75 + r() * 0.5, 0.2); P(f(1), WHITE, 1.6 + r() ** 3 * 4, 6, 2);
    if (mini) continue;
    for (let b = 0, many = Math.floor(r() * 3.4); b < many; b++) {
      const at = 0.35 + r() * 0.5, o = f(at), way = norm(XYZ.map((k) => d[k] * 0.9 + g() * 0.9)), far = 0.18 + r() * 0.5, curl = (r() - 0.5) * 0.5;
      const w = (t) => XYZ.map((k) => o[k] + way[k] * far * t + q[k] * curl * t * t);
      path(w, 6, c, 6, 0.5 + r() * 0.3, 0.17); P(w(1), mix(ICE, WHITE, r()), 1 + r() * 1.6, 6, 2);
    }
  }
  // the clusters: each has its own dice, so remembering one more thing doesn't rearrange the others
  list.forEach((c, gr) => {
    ({ r, g } = random(1000 + gr * 77));
    const a = (c.angle * Math.PI) / 180, at = [Math.cos(a) * 2.85, Math.sin(a) * 2.35, c.depth * 2], ns = [at], shown = Math.min(c.count, mini ? 24 : MAX_NODES);
    const wide = 0.45 + 0.55 * Math.min(1, shown / 26);
    for (let i = 0; i < shown; i++) ns.push([at[0] + g() * 0.64 * wide, at[1] + g() * 0.52 * wide, at[2] + g() * 0.55 * wide]);
    places.push({ at, nodes: ns.slice(1) });
    const lit = shown ? 1 : 0.4;
    ns.forEach((p, i) => {
      P(p, mix(c.color, WHITE, i <= 8 ? 0.35 : r() * 0.2).map((x) => x * lit), i === 0 ? 8 : i <= 8 ? 5.2 : 2.4 + r() * 2, gr, 2);
      for (const j of nearest(ns, i, i <= 8 ? 5 : 3)) if (j > i) L(p, ns[j], c.color, 0, 1, r(), gr, 0.75, 0.32);
    });
    for (let i = 0; i < (shown ? (mini ? 9 : 17) : 5); i++) {
      const to = ns[Math.floor(r() * Math.min(ns.length, 24))], s = norm(XYZ.map((k) => at[k] + g() * 2.1));
      const m1 = XYZ.map((k) => s[k] * 1.55 + g() * 0.8), m2 = XYZ.map((k) => s[k] + (to[k] - s[k]) * 0.72 + g() * 0.7);
      path((t) => { const u = 1 - t; return XYZ.map((k) => u * u * u * s[k] + 3 * u * u * t * m1[k] + 3 * u * t * t * m2[k] + t * t * t * to[k]); }, mini ? 11 : 18, mix(c.color, ICE, 0.25).map((x) => x * lit), gr, 0.85 + r() * 0.6, 0.24);
    }
  });
  if (!mini) { ({ r, g } = random(99)); for (let i = 0; i < 420; i++) P([g() * 6, g() * 4.4, g() * 4 - 1], mix(ICE, [0.6, 0.4, 1], r()), 1 + r() * 1.3, 6, 3); }
  return { pts: new Float32Array(pts), seg: new Float32Array(seg), places };
}
function nearest(ps, i, n) {
  const best = [];
  for (let j = 0; j < ps.length; j++) {
    if (j === i) continue;
    const d = dist(ps[i], ps[j]); if (best.length === n && d >= best[n - 1][0]) continue;
    best.push([d, j]); best.sort((a, b) => a[0] - b[0]); if (best.length > n) best.pop();
  }
  return best.map((b) => b[1]);
}

// ------------------------------------------------------------------ how each state looks

const STATES = {
  idle: { level: 0, flare: 0.25, glow: 0.5, act: [0.1, 0.1, 0.1, 0.1, 0.1, 0.1, 0.25], lead: [0.45, 0.5, 1] },
  listening: { level: 0, flare: 0.35, glow: 0.72, act: [0.1, 0.1, 0.1, 0.1, 0.1, 0.1, 0.5], lead: [0.35, 0.8, 1] },
  thinking: { level: 0.12, flare: 1.25, glow: 0.95, act: [0.95, 0.5, 0.4, 0.25, 0.25, 0.6, 1], lead: [0.62, 0.42, 1] },
  speaking: { level: 0, flare: 0.6, glow: 0.95, act: [0.2, 0.2, 0.15, 0.1, 0.1, 0.15, 0.7], lead: [0.5, 0.65, 1] },
  working: { level: 0.08, flare: 0.45, glow: 0.65, act: [0.2, 0.08, 1.25, 0.08, 0.08, 0.7, 0.5], lead: [0.25, 0.75, 1] },
  needs: { level: 0.05, flare: 0.3, glow: 0.62, act: [0.05, 0.05, 1, 0.05, 0.05, 0.05, 0.3], lead: [1, 0.72, 0.3], gold: true },
};

let asleep = false;
export const awake = () => !asleep;
/** Told by the app when its window is shown or put away. The page can't tell by itself: it keeps running in the tray for voice and bots. */
export function setAwake(on) {
  if (asleep === !on) return; asleep = !on;
  if (on) for (const m of minds) if (m.resting) { m.resting = false; m.tick = 0; m.last = 0; requestAnimationFrame(m.frame); }
}

export class Mind {
  /** [onOpen](part): "Open" in a cluster's panel. [lift]: the part of the height kept clear below, for words. */
  constructor(container, { kind = 'mini', size = 0, lift = 0, onOpen = null } = {}) {
    this.kind = kind; this.lift = lift; this.onOpen = onOpen;
    this.el = document.createElement('div'); this.el.className = 'mind ' + kind;
    if (size) this.el.style.width = this.el.style.height = size + 'px';
    container.appendChild(this.el);
    this.energy = 0; this.level = 0; this.state = 'idle';
    this.reduce = matchMedia('(prefers-reduced-motion: reduce)').matches;
    this.cur = { level: 0, flare: 0, glow: 0.1, act: new Float32Array(8), gold: new Float32Array(8), lead: [0.45, 0.5, 1], F: [0, 0, 0], zoom: 1, C: [0, 0], S: 1, st: [1, 1] };
    this.cam = { yaw: 0, pitch: 0, vy: 0, vp: 0, zoom: 1 }; this.R = [1, 0, 0, 0, 1, 0, 0, 0, 1];
    this.t = 20; this.last = 0; this.quality = 1; this.speed = { n: 0, sum: 0, before: 0, prev: 1, done: false };
    this.hint = kind === 'full' ? 9 : 0; this.focus = null; this.touching = false;
    this.shapeNow = build(parts, kind !== 'full');
    minds.add(this);
    if (kind === 'full') this.controls();
    this.start();
    this.frame = this.frame.bind(this); requestAnimationFrame(this.frame);
  }
  setState(s) { if (STATES[s]) this.state = s; }
  setLevel(l) { this.level = Math.max(0, Math.min(1, Number(l) || 0)); }
  destroy() { this.dead = true; minds.delete(this); this.free(); this.el.remove(); }
  free() { if (this.gl) this.gl.getExtension('WEBGL_lose_context')?.loseContext(); this.gl = null; }

  // ---- drawing with the graphics chip
  start() {
    const c = document.createElement('canvas'); c.setAttribute('aria-hidden', 'true'); this.canvas = c; this.el.prepend(c);
    const gl = c.getContext('webgl2', { alpha: true, premultipliedAlpha: true, antialias: false });
    if (!gl || software(gl)) return this.still();
    this.gl = gl;
    c.addEventListener('webglcontextlost', (e) => { e.preventDefault(); this.prog = null; clearTimeout(this.wait); this.wait = setTimeout(() => { if (!this.dead && !this.prog && this.gl) { this.still(); this.last = 0; } }, 4000); });   // the chip never came back: the picture
    c.addEventListener('webglcontextrestored', () => { clearTimeout(this.wait); if (!this.dead && this.gl) this.setup(); });
    try { this.setup(); } catch (e) { console.warn('mind', e.message); this.free(); c.remove(); this.start2d(); }
  }
  setup() {
    const gl = this.gl;
    const make = (v, f) => {
      const p = gl.createProgram();
      for (const [t, s] of [[gl.VERTEX_SHADER, v], [gl.FRAGMENT_SHADER, f]]) { const sh = gl.createShader(t); gl.shaderSource(sh, s); gl.compileShader(sh); if (!gl.getShaderParameter(sh, gl.COMPILE_STATUS)) throw new Error(gl.getShaderInfoLog(sh) || 'shader'); gl.attachShader(p, sh); }
      gl.linkProgram(p); if (!gl.getProgramParameter(p, gl.LINK_STATUS)) throw new Error(gl.getProgramInfoLog(p) || 'link');
      const u = {}; for (let i = 0; i < gl.getProgramParameter(p, gl.ACTIVE_UNIFORMS); i++) { const n = gl.getActiveUniform(p, i).name; u[n.replace('[0]', '')] = gl.getUniformLocation(p, n); }
      return { p, u };
    };
    this.float = gl.getExtension('EXT_color_buffer_float') || gl.getExtension('EXT_color_buffer_half_float');
    this.prog = { line: make(LV, LF), point: make(PV, PF), blur: make(QV, BF), comp: make(QV, CF) };
    this.lineVao = gl.createVertexArray(); this.pointVao = gl.createVertexArray(); this.empty = gl.createVertexArray();
    this.quad = gl.createBuffer(); this.segBuf = gl.createBuffer(); this.ptsBuf = gl.createBuffer(); this.targets = null; this.w = this.h = 0;
    const attr = (loc, n, stride, off, each) => { gl.enableVertexAttribArray(loc); gl.vertexAttribPointer(loc, n, gl.FLOAT, false, stride * 4, off * 4); if (each) gl.vertexAttribDivisor(loc, 1); };
    gl.bindVertexArray(this.lineVao);
    gl.bindBuffer(gl.ARRAY_BUFFER, this.quad); gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([0, -1, 0, 1, 1, -1, 1, 1]), gl.STATIC_DRAW); attr(0, 2, 2, 0);
    gl.bindBuffer(gl.ARRAY_BUFFER, this.segBuf); attr(1, 3, 15, 0, 1); attr(2, 3, 15, 3, 1); attr(3, 3, 15, 6, 1); attr(4, 4, 15, 9, 1); attr(5, 2, 15, 13, 1);
    gl.bindVertexArray(this.pointVao); gl.bindBuffer(gl.ARRAY_BUFFER, this.ptsBuf); attr(0, 3, 10, 0); attr(1, 3, 10, 3); attr(2, 4, 10, 6);
    gl.bindVertexArray(null); this.upload();
  }
  upload() { const gl = this.gl; if (!gl) return; for (const [b, d] of [[this.segBuf, this.shapeNow.seg], [this.ptsBuf, this.shapeNow.pts]]) { gl.bindBuffer(gl.ARRAY_BUFFER, b); gl.bufferData(gl.ARRAY_BUFFER, d, gl.STATIC_DRAW); } }
  target(w, h) {
    const gl = this.gl, t = gl.createTexture(), f = gl.createFramebuffer(); gl.bindTexture(gl.TEXTURE_2D, t);
    if (this.float) gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA16F, w, h, 0, gl.RGBA, gl.HALF_FLOAT, null); else gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA8, w, h, 0, gl.RGBA, gl.UNSIGNED_BYTE, null);
    for (const [k, v] of [[gl.TEXTURE_MIN_FILTER, gl.LINEAR], [gl.TEXTURE_MAG_FILTER, gl.LINEAR], [gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE], [gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE]]) gl.texParameteri(gl.TEXTURE_2D, k, v);
    gl.bindFramebuffer(gl.FRAMEBUFFER, f); gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, t, 0);
    return { t, f, w, h };
  }
  fit() {
    const gl = this.gl, c = this.canvas, dpr = Math.min(window.devicePixelRatio || 1, this.kind === 'full' ? 1.5 : 2) * this.quality;
    const w = Math.max(2, Math.round(this.W * dpr)), h = Math.max(2, Math.round(this.H * dpr)); if (w === this.w && h === this.h) return;
    c.width = this.w = w; c.height = this.h = h;
    if (this.targets) for (const x of Object.values(this.targets)) { gl.deleteTexture(x.t); gl.deleteFramebuffer(x.f); }
    const part = (n) => [Math.max(1, Math.floor(w / n)), Math.max(1, Math.floor(h / n))], a = this.kind === 'full' ? 3 : 2, b = a * 3;
    this.targets = { s: this.target(w, h), a: this.target(...part(a)), b: this.target(...part(a)), c: this.target(...part(b)), d: this.target(...part(b)) };
  }
  draw() {
    this.fit();
    const gl = this.gl, t = this.targets, k = this.w / this.W, P = this.prog, cur = this.cur, T = this.t;
    const common = ({ p, u }) => {
      gl.useProgram(p); gl.uniform2f(u.uRes, this.w, this.h); gl.uniform2f(u.uC, cur.C[0] * k, cur.C[1] * k); gl.uniform2f(u.uStretch, ...cur.st); gl.uniform1f(u.uS, cur.S * k);
      gl.uniform1f(u.uT, T); gl.uniform1f(u.uLevel, cur.level); gl.uniform1f(u.uFlare, cur.flare); gl.uniformMatrix3fv(u.uR, false, this.R); gl.uniform3f(u.uF, ...cur.F);
      gl.uniform3f(u.uSweep, ...norm([Math.cos(T * 0.9), Math.sin(T * 0.55) * 0.6, Math.sin(T * 0.9) * 0.5 + 0.45])); gl.uniform1fv(u.uA, cur.act); gl.uniform1fv(u.uG, cur.gold);
    };
    gl.disable(gl.DEPTH_TEST); gl.bindFramebuffer(gl.FRAMEBUFFER, t.s.f); gl.viewport(0, 0, this.w, this.h); gl.clearColor(0, 0, 0, 1); gl.clear(gl.COLOR_BUFFER_BIT); gl.enable(gl.BLEND); gl.blendFunc(gl.ONE, gl.ONE);
    common(P.line); gl.bindVertexArray(this.lineVao); gl.drawArraysInstanced(gl.TRIANGLE_STRIP, 0, 4, this.shapeNow.seg.length / 15);
    common(P.point); gl.bindVertexArray(this.pointVao); gl.drawArrays(gl.POINTS, 0, this.shapeNow.pts.length / 10);
    gl.disable(gl.BLEND); gl.bindVertexArray(this.empty); gl.useProgram(P.blur.p); gl.activeTexture(gl.TEXTURE0); gl.uniform1i(P.blur.u.s, 0);
    const pass = (a, b, x, y) => { gl.bindFramebuffer(gl.FRAMEBUFFER, b.f); gl.viewport(0, 0, b.w, b.h); gl.bindTexture(gl.TEXTURE_2D, a.t); gl.uniform2f(P.blur.u.d, x / b.w, y / b.h); gl.drawArrays(gl.TRIANGLES, 0, 3); };
    pass(t.s, t.a, 1.2, 0); pass(t.a, t.b, 0, 1.2); pass(t.b, t.c, 1.3, 0); pass(t.c, t.d, 0, 1.3); pass(t.d, t.c, 2.2, 0); pass(t.c, t.d, 0, 2.2);
    gl.bindFramebuffer(gl.FRAMEBUFFER, null); gl.viewport(0, 0, this.w, this.h); gl.useProgram(P.comp.p); const u = P.comp.u, o = this.toPx([0, 0, 0]);
    [['s', t.s], ['b1', t.b], ['b2', t.d]].forEach(([n, x], i) => { gl.activeTexture(gl.TEXTURE0 + i); gl.bindTexture(gl.TEXTURE_2D, x.t); gl.uniform1i(u[n], i); }); gl.activeTexture(gl.TEXTURE0);
    gl.uniform2f(u.uRes, this.w, this.h); gl.uniform2f(u.uC, cur.C[0] * k, cur.C[1] * k); gl.uniform2f(u.uOff, (o[0] - cur.C[0]) * k, (o[1] - cur.C[1]) * k); gl.uniform1f(u.uS, cur.S * k);
    gl.uniform1f(u.uE, cur.glow); gl.uniform1f(u.uTurn, Math.sin(T * 0.13) * 0.12); gl.uniform3f(u.uLead, ...cur.lead); gl.uniform1f(u.uLight, light() ? 1 : 0); gl.drawArrays(gl.TRIANGLES, 0, 3);
  }

  // ---- without one: a still picture, drawn once per change
  still() { this.canvas.remove(); this.gl = null; this.start2d(); }
  start2d() { const c = document.createElement('canvas'); c.setAttribute('aria-hidden', 'true'); this.canvas = c; this.el.prepend(c); this.flat = c.getContext('2d'); this.flatKey = ''; }
  draw2d() {
    const needs = this.showing() === 'needs', key = [this.W, this.H, shape, light(), needs].join();
    this.canvas.style.transform = this.reduce ? '' : `scale(${(1 + 0.012 * Math.sin(this.t * 1.1) + 0.05 * this.cur.level).toFixed(4)})`;
    if (key === this.flatKey) return; this.flatKey = key;
    const c = this.canvas, x = this.flat, dpr = Math.min(window.devicePixelRatio || 1, 1.5), { seg, pts } = this.shapeNow, ink = light();
    c.width = Math.round(this.W * dpr); c.height = Math.round(this.H * dpr); x.setTransform(dpr, 0, 0, dpr, 0, 0); x.clearRect(0, 0, this.W, this.H);
    x.globalCompositeOperation = ink ? 'source-over' : 'lighter';
    const col = (r, g, b, a) => { const d = ink ? 0.45 : 1; return `rgba(${Math.round(Math.min(1, r) * 255 * d)},${Math.round(Math.min(1, g) * 255 * d)},${Math.round(Math.min(1, b) * 255 * d)},${a.toFixed(3)})`; };
    for (let i = 0; i < seg.length; i += 15) {
      const a = this.toPx([seg[i], seg[i + 1], seg[i + 2]]), b = this.toPx([seg[i + 3], seg[i + 4], seg[i + 5]]), gold = needs && (seg[i + 12] === 2 || seg[i + 12] === 6);
      x.strokeStyle = gold ? col(1, 0.76, 0.32, 0.3) : col(seg[i + 6], seg[i + 7], seg[i + 8], seg[i + 12] === 7 ? 0.2 : 0.3); x.lineWidth = Math.max(0.6, seg[i + 13] * this.cur.S * 0.013);
      x.beginPath(); x.moveTo(a[0], a[1]); x.lineTo(b[0], b[1]); x.stroke();
    }
    for (let i = 0; i < pts.length; i += 10) {
      const p = this.toPx([pts[i], pts[i + 1], pts[i + 2]]), kind = pts[i + 9], q = Math.max(0.5, pts[i + 6] * this.cur.S * 0.0052 * p[2]);
      x.fillStyle = col(pts[i + 3], pts[i + 4], pts[i + 5], kind === 3 ? 0.25 : kind === 2 ? 0.95 : 0.55); x.beginPath(); x.arc(p[0], p[1], q, 0, 7); x.fill();
    }
    const o = this.toPx([0, 0, 0]), g = x.createRadialGradient(o[0], o[1], 0, o[0], o[1], this.cur.S * 1.1);
    if (ink) { g.addColorStop(0, 'rgba(60,44,190,0.85)'); g.addColorStop(0.18, 'rgba(80,66,210,0.4)'); g.addColorStop(1, 'rgba(90,80,220,0)'); }
    else { g.addColorStop(0, 'rgba(255,255,255,1)'); g.addColorStop(0.14, needs ? 'rgba(255,214,140,0.7)' : 'rgba(200,210,255,0.7)'); g.addColorStop(0.5, needs ? 'rgba(255,190,90,0.14)' : 'rgba(120,130,255,0.16)'); g.addColorStop(1, 'rgba(90,100,255,0)'); }
    x.fillStyle = g; x.beginPath(); x.arc(o[0], o[1], this.cur.S * 1.1, 0, 7); x.fill();
  }

  // ---- every frame
  /** What it looks like now: a bot that needs you turns it gold, unless you are in the middle of talking. */
  showing() {
    const b = parts[2]; let s = this.state;
    if (s === 'idle' && this.energy > 0.5) s = 'thinking';
    if (s === 'idle' || s === 'working') s = b.needs ? 'needs' : s === 'idle' && b.busy ? 'working' : s;
    return s;
  }
  frame(now) {
    if (this.dead) return;
    if (asleep) { this.resting = true; return; }   // closed to the tray or minimised: not even a timer
    if (!this.el.isConnected) { if (this.seen) this.destroy(); else requestAnimationFrame(this.frame); return; }   // its page was redrawn
    this.seen = true; requestAnimationFrame(this.frame);
    const raw = now - (this.tick || now); this.tick = now;
    if (document.hidden) return;
    const s = this.showing(), busy = this.touching || !(s === 'idle' || s === 'working' || s === 'needs') || this.level > 0.02;
    const gap = this.reduce ? 250 : busy ? 15 : this.kind === 'full' && !document.hasFocus() ? 80 : this.kind === 'full' ? 40 : 55;
    if (now - this.last < gap) return;
    if (!this.el.checkVisibility({ visibilityProperty: true })) { this.last = now; return; }   // the HUD is over it, or it's on another page
    this.W = this.el.clientWidth; this.H = this.el.clientHeight; if (this.W < 4 || this.H < 4) return;
    const dt = this.last ? Math.min(0.1, (now - this.last) / 1000) : 0.016; this.last = now;
    this.measure(raw); this.step(s, dt);
    if (this.gl) { if (this.prog) this.draw(); } else if (this.flat) this.draw2d();
    if (this.labels && (this.focus || this.hint > 0 || this.named)) this.placeLabels();
  }
  /** Too slow? Draw fewer pixels; but keep the sharpness if that doesn't help. */
  measure(ms) {
    const q = this.speed; if (q.done || !this.gl || ms <= 0 || ms > 400 || ++q.n < 30) return;
    q.sum += ms; if (q.n < 90) return;
    const avg = q.sum / 61; q.n = q.sum = 0;
    if (q.before && avg > q.before * 0.92) { this.quality = q.prev; q.done = true; } else if (avg > 24 && this.quality > 0.55) { q.before = avg; q.prev = this.quality; this.quality *= 0.8; } else q.done = true;
  }
  step(name, dt) {
    const s = STATES[name], cur = this.cur, cam = this.cam, full = this.kind === 'full', T = (this.t += this.reduce ? 0 : dt);
    const e = 1 - Math.exp(-dt * 4.5), f = 1 - Math.exp(-dt * 3), lv = Math.max(s.level, this.level);
    cur.level += (lv - cur.level) * (1 - Math.exp(-dt * 16));
    const beat = 0.55 + 0.45 * Math.max(0, Math.sin(T * (name === 'thinking' ? 2.3 : 1.05))) ** 3;
    cur.flare += (s.flare * beat - cur.flare) * e; cur.glow += (s.glow * (0.86 + 0.2 * beat) + lv * 0.35 - cur.glow) * e;
    for (let i = 0; i < 7; i++) {
      let a = s.act[i]; if (this.focus && i < 6) a = i === this.focus.g ? 1.35 : Math.min(a, 0.12);
      cur.act[i] += (a - cur.act[i]) * e; cur.gold[i] += ((s.gold && (i === 2 || i === 6) ? 0.9 : 0) - cur.gold[i]) * e;
    }
    cur.gold[7] = cur.gold[6] * 0.7; cur.lead = mix(cur.lead, s.lead, e); this.hint = Math.max(0, this.hint - dt);
    if (!this.touching) { cam.vy *= 0.94; cam.vp *= 0.94; cam.yaw = (cam.yaw + cam.vy) * (1 - dt * 0.12); cam.pitch = (cam.pitch + cam.vp) * (1 - dt * 0.35); }
    cam.pitch = Math.max(-1.1, Math.min(1.1, cam.pitch));
    const y = cam.yaw + Math.sin(T * 0.16) * 0.42, p = cam.pitch + Math.sin(T * 0.11) * 0.16 + 0.06, c = Math.cos(y), n = Math.sin(y), d = Math.cos(p), q = Math.sin(p);
    this.R = [c, q * n, -d * n, 0, d, q, n, -q * c, d * c];
    const zoom = cam.zoom * (this.focus ? 1.35 : 1); cur.zoom += (zoom - cur.zoom) * f;
    const H = this.H * (1 - this.lift), W = this.W, wide = W / H > 1.15, S = full ? Math.min(W / (wide ? 9.6 : 7.7), H / 7.9) : Math.min(W, H) / 6.6;
    cur.S = S * cur.zoom; cur.C = [W / 2, full ? H * 0.5 : H / 2]; cur.st = !full ? [1, 1] : wide ? [Math.min(1.5, Math.max(1, W / S / 7.6)), 1] : [1, Math.min(1.4, H / S / 8.4)];
    const at = this.focus ? this.toView(this.shapeNow.places[this.focus.g].at).map((x) => x * 0.42) : [0, 0, 0];
    cur.F = cur.F.map((x, i) => x + (at[i] * (i === 2 ? 0.3 : 1) - x) * f);
  }
  toView(p) { const R = this.R, v = XYZ.map((r) => R[r] * p[0] + R[r + 3] * p[1] + R[r + 6] * p[2]), k = ease(1, 2.6, Math.hypot(...v)), st = this.cur.st; v[0] *= 1 + (st[0] - 1) * k; v[1] *= 1 + (st[1] - 1) * k; return v; }
  toPx(p) { const v = this.toView(p), F = this.cur.F, k = 7.5 / Math.max(7.5 - (v[2] - F[2]), 0.8); return [this.cur.C[0] + (v[0] - F[0]) * this.cur.S * k, this.cur.C[1] - (v[1] - F[1]) * this.cur.S * k, k]; }

  // ---- turning, zooming, opening a cluster (the full one)
  controls() {
    const box = this.labels = document.createElement('div'); box.className = 'mind-labels'; this.el.appendChild(box);
    this.tags = parts.map((p, g) => {
      const b = document.createElement('button'); b.className = 'mind-label'; b.textContent = p.name; b.style.setProperty('--c', `rgb(${mix(p.color, WHITE, 0.45).map((x) => Math.round(x * 255)).join()})`);
      b.style.setProperty('--ink', `rgb(${p.color.map((x) => Math.round(x * x * 105)).join()})`);
      b.onclick = () => this.open(g); b.onfocus = () => { this.hint = 5; }; box.appendChild(b); return b;
    });
    const info = this.info = document.createElement('div'); info.className = 'mind-info'; info.hidden = true; this.el.appendChild(info);
    const fingers = new Map(); let moved = 0, pinch = 0;
    this.el.addEventListener('pointerdown', (e) => { if (e.target.closest('button, .mind-info') || e.button) return; this.el.setPointerCapture(e.pointerId); fingers.set(e.pointerId, [e.clientX, e.clientY]); if (fingers.size === 1) moved = 0; pinch = 0; this.touching = true; this.hint = 5; });
    this.el.addEventListener('pointermove', (e) => {
      const o = fingers.get(e.pointerId); if (!o) { this.hint = Math.max(this.hint, 3); return; }
      const dx = e.clientX - o[0], dy = e.clientY - o[1]; fingers.set(e.pointerId, [e.clientX, e.clientY]); moved += Math.hypot(dx, dy); this.hint = 4;
      if (fingers.size === 2) { const [a, b] = [...fingers.values()], d = Math.hypot(a[0] - b[0], a[1] - b[1]); if (pinch) this.zoomBy(d / pinch); pinch = d; return; }
      this.cam.vy = dx * 0.006; this.cam.vp = dy * 0.005; this.cam.yaw += this.cam.vy; this.cam.pitch += this.cam.vp;
    });
    const up = (e) => {
      if (!fingers.delete(e.pointerId)) return; pinch = 0; this.touching = fingers.size > 0;
      if (moved < 6 && e.type === 'pointerup') this.tap(e);
    };
    this.el.addEventListener('pointerup', up); this.el.addEventListener('pointercancel', up);
    this.el.addEventListener('wheel', (e) => { if (e.target.closest('.mind-info')) return; e.preventDefault(); this.zoomBy(Math.exp(-e.deltaY * 0.0012)); }, { passive: false });
    this.el.addEventListener('keydown', (e) => { if (e.key === 'Escape' && this.focus) { e.stopPropagation(); this.close(); } });
  }
  zoomBy(k) { this.cam.zoom = Math.min(2.6, Math.max(0.7, this.cam.zoom * k)); this.hint = 4; }
  tap(e) {
    const r = this.el.getBoundingClientRect(), x = e.clientX - r.left, y = e.clientY - r.top; let best = [Infinity, -1];
    this.shapeNow.places.forEach((c, g) => { const q = this.toPx(c.at), d = Math.hypot(q[0] - x, q[1] - y); if (d < Math.max(40, this.cur.S * 0.95) && d < best[0]) best = [d, g]; });
    if (best[1] >= 0) return this.open(best[1]);
    if (this.focus) return this.close();
    const o = this.toPx([0, 0, 0]); if (Math.hypot(o[0] - x, o[1] - y) < this.cur.S * 1.15 && this.onCore) this.onCore();
  }
  open(g) { this.focus = { g }; this.fillInfo(); }
  close() { this.focus = null; this.info.hidden = true; }
  fillInfo() {
    const p = parts[this.focus.g], box = this.info; box.replaceChildren(); box.hidden = false;
    const add = (tag, cls, text, to = box) => { const x = document.createElement(tag); if (cls) x.className = cls; x.textContent = text; to.appendChild(x); return x; };
    add('h2', '', p.name); add('button', 'mind-x', '×').onclick = () => this.close(); box.lastChild.setAttribute('aria-label', 'Close');
    add('p', '', p.count ? p.about : p.none);
    if (p.count) { const ul = add('ul', '', ''); for (const it of p.items.slice(0, 6)) { const li = add('li', '', '', ul); add('span', '', it.title, li); if (it.note) add('small', it.note === 'Needs you' ? 'warn' : '', it.note, li); } if (p.count > 6) add('p', 'more', `and ${p.count - 6} more`); }
    if (this.onOpen) add('button', 'btn', `Open ${p.name}`).onclick = () => { const f = this.onOpen; this.close(); f(p); };
  }
  placeLabels() {
    const put = this.tags.map((b, g) => {
      const on = this.focus ? this.focus.g === g : this.hint > 0; b.classList.toggle('on', on);
      const q = this.toPx(this.shapeNow.places[g].at), w = b.offsetWidth || 80, size = this.cur.S * (0.45 + 0.55 * Math.min(1, parts[g].count / 26));
      const above = q[1] - size * q[2] - 24, y = above < 6 ? q[1] + size * 0.85 * q[2] : above;
      return { b, on, w, x: Math.min(this.W - w - 8, Math.max(8, q[0] - w / 2)), y };
    });
    // names never cover each other: the lower of two that touch moves down
    this.named = put.some((p) => p.on);
    const shown = put.filter((p) => p.on).sort((a, b) => a.y - b.y);
    shown.forEach((p, i) => { for (const o of shown.slice(0, i)) if (Math.abs(p.y - o.y) < 24 && p.x < o.x + o.w && o.x < p.x + p.w) p.y = o.y + 24; });
    for (const p of put) { const at = p.b.labelY ?? p.y; p.b.labelY = at + (p.y - at) * 0.25; p.b.style.transform = `translate(${Math.round(p.x)}px,${Math.round(p.b.labelY)}px)`; }
  }
  update(rebuilt) { if (rebuilt) { this.shapeNow = build(parts, this.kind !== 'full'); this.upload(); this.flatKey = ''; } if (this.focus && this.info) this.fillInfo(); }
}

const light = () => document.documentElement.dataset.theme === 'light';
function software(gl) { const x = gl.getExtension('WEBGL_debug_renderer_info'); return /swiftshader|llvmpipe|software|basic render/i.test(String(gl.getParameter(x ? x.UNMASKED_RENDERER_WEBGL : gl.RENDERER))); }
