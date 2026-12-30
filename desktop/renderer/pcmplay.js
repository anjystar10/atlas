// Playing speech while the service is still making it (R34): the sound comes in parts, gets the very same finish
// (finish.js, step by step instead of all at once) and is laid end to end on the sound card's own clock, so there is no
// seam between parts.
import { DEFAULT, TAIL_S, Biquad } from './finish.js';

/** One low-level delay-line step of the finish's room; the same arithmetic as finish.js room(). */
function roomStep(fs) {
  const pre = Math.floor(0.008 * fs), past = new Float64Array(Math.max(1, pre)); let at = 0;
  const combs = [0.0231, 0.0267, 0.0299, 0.0323].map((s) => ({ buf: new Float64Array(Math.floor(s * fs)), idx: 0, lp: 0 }));
  const alls = [0.005, 0.0017].map((s) => ({ buf: new Float64Array(Math.max(1, Math.floor(s * fs))), idx: 0 }));
  return (v) => {
    const inp = past[at]; past[at] = v; at = (at + 1) % past.length;
    let y = 0;
    for (const c of combs) { const o = c.buf[c.idx]; c.lp = o * (1 - 0.35) + c.lp * 0.35; c.buf[c.idx] = inp + c.lp * 0.62; c.idx = (c.idx + 1) % c.buf.length; y += o * 0.25; }
    for (const a of alls) { const b = a.buf[a.idx], w = y + b * 0.5; a.buf[a.idx] = w; a.idx = (a.idx + 1) % a.buf.length; y = b - w * 0.5; }
    return y;
  };
}
const step = (q) => { let x1 = 0, x2 = 0, y1 = 0, y2 = 0; return (v) => { const y = q.b0 * v + q.b1 * x1 + q.b2 * x2 - q.a1 * y1 - q.a2 * y2; x2 = x1; x1 = v; y2 = y1; y1 = y; return y; }; };

/** What the finish did to the loudness of a voice, remembered so the next piece starts at the right level. */
export const levels = new Map();
/**
 * finish.js process() for sound that is still arriving. Everything in it looks back only, but for one number: the whole
 * clip's loudness, which sets the level at the end. Here that is the loudness so far, together with what this [voice]
 * gave before; it settles within the first moments (test/pcmplay.test.mjs measures how near it stays).
 */
export class FinishLive {
  constructor(rate, a = DEFAULT, voice = '', known = null) {
    const fs = rate; Object.assign(this, { fs, a, voice, n: 0, sumIn: 0, sumOut: 0, gain: 1, lim: 1, queue: [] });
    const eq = [step(Biquad.highPass(fs, 80, 0.707)), step(Biquad.peak(fs, 300, 1.0, a.boxDb)), step(Biquad.peak(fs, 3200, 0.9, a.presenceDb))];
    if (8000 < 0.45 * fs) eq.push(step(Biquad.highShelf(fs, 8000, a.airDb)));
    const band = step(Biquad.highPass(fs, 2500, 0.707)), harm = step(Biquad.highPass(fs, 4000, 0.707)), room = roomStep(fs);
    const past = new Float64Array(Math.ceil(0.0075 * fs) + 4), base = 0.007 * fs, depth = 0.00035 * fs;
    const att = Math.exp(-1 / (0.004 * fs)), rel = Math.exp(-1 / (0.09 * fs)), knee = 6; let env = 0;
    this.one = (v, i) => {
      let y = v; for (const f of eq) y = f(y);
      if (a.exciter > 0) y += a.exciter * harm(Math.tanh(4 * band(y)) / 4);
      if (a.chorus > 0) {
        past[i % past.length] = y;
        const p = i - (base + depth * Math.sin(2 * Math.PI * 0.4 * i / fs));
        if (p >= 0) { const k = Math.floor(p), f = p - k; y += a.chorus * (past[k % past.length] * (1 - f) + past[(k + 1) % past.length] * f); }
      }
      const l = Math.abs(y); env = l > env ? att * env + (1 - att) * l : rel * env + (1 - rel) * l;
      const over = 20 * Math.log10(Math.max(env, 1e-9)) - a.thresholdDb;
      y *= 10 ** (-(over <= -knee / 2 ? 0 : over >= knee / 2 ? over * (1 - 1 / a.ratio) : (1 - 1 / a.ratio) * (over + knee / 2) ** 2 / (2 * knee)) / 20);
      return a.room > 0 ? y + a.room * room(y) : y;
    };
    this.ahead = Math.max(1, Math.floor(0.002 * fs)); this.back = Math.exp(-1 / (0.06 * fs));
    this.known = known; this.prior = levels.get(voice) || { in: 1.7 * 1.7 * 0.002 * fs * 5, out: 0.002 * fs * 5 };   // before any: what the finish does to Atlas's own voice, five quiet seconds of it
  }
  /** [x]: samples in -1..1; returns those that are ready (2 ms fewer: the limiter looks ahead). */
  push(x, tail = false) {
    const out = new Float64Array(x.length);
    for (let i = 0; i < x.length; i++) {
      const y = this.one(x[i], this.n + i); out[i] = y;
      if (!tail) { this.sumIn += x[i] * x[i]; this.sumOut += y * y; }
    }
    this.n += x.length;
    const p = this.prior, want = this.known ?? (this.sumOut + (p ? p.out : 0) > 1e-9 ? Math.sqrt((this.sumIn + (p ? p.in : 0)) / (this.sumOut + (p ? p.out : 0))) : 1);
    const from = this.started ? this.gain : want; this.started = this.started || this.sumOut > 1e-9; this.gain = want;
    for (let i = 0; i < out.length; i++) this.queue.push(out[i] * (from + (want - from) * (i + 1) / out.length));
    return this.#limit(tail ? 0 : this.ahead);
  }
  #limit(keep) {
    const q = this.queue, top = 0.89, n = Math.max(0, q.length - keep), out = new Float32Array(n);
    for (let i = 0; i < n; i++) {
      let need = 1; for (let k = i; k <= i + this.ahead && k < q.length; k++) { const p = Math.abs(q[k]); if (p > top) need = Math.min(need, top / p); }
      this.lim = need < this.lim ? need : this.back * this.lim + (1 - this.back) * need;
      out[i] = Math.max(-top, Math.min(top, q[i] * this.lim));
    }
    this.queue = q.slice(n); return out;
  }
  /** The end of the clip: what was held back, and the room's tail. */
  end() {
    const out = this.push(new Float64Array(Math.floor(TAIL_S * this.fs)), true);
    // ten seconds' worth of it is remembered: the next piece starts at its level, and still follows a change
    const k = Math.min(1, 10 * this.fs / Math.max(1, this.n)); if (this.sumOut > 1e-9) { const p = this.prior, o = p ? Math.max(0, 1 - this.n / (10 * this.fs)) : 0; levels.set(this.voice, { in: this.sumIn * k + (p ? p.in * o : 0), out: this.sumOut * k + (p ? p.out * o : 0) }); }
    return out;
  }
}

/** This much sound is ready before a clip starts (and, after it ran dry, before it goes on). */
export const READY_S = 0.25, AGAIN_S = 0.5;
let card = null, meter = null;
/** One connection to the sound card for all of Atlas's speech, opened the first time it speaks. */
function open(rate) {
  if (card && card.state !== 'closed' && card.sampleRate === rate) return card;
  if (card) { try { card.close(); } catch {} }
  card = new AudioContext({ sampleRate: rate }); meter = null;
  if (card.createAnalyser) { meter = card.createAnalyser(); meter.fftSize = 1024; meter.connect(card.destination); }
  return card;
}
/** How loud the speech playing now is, 0 to 1, or null when none is played this way (the HUD's meter). */
export function level() { if (!meter || !playing) return null; const b = new Float32Array(1024); meter.getFloatTimeDomainData(b); let s = 0; for (const v of b) s += v * v; return Math.sqrt(s / b.length); }
let playing = 0;
let restTimer = 0;
/** An answer is on its way: opens the connection now, so its first sound needn't wait for that. */
export function warm() { clearTimeout(restTimer); try { open(24000); } catch {} }
/** Nothing more to say: the connection closes in a while, so the sound card and a headset aren't kept awake. */
export function rest() { clearTimeout(restTimer); if (card) restTimer = setTimeout(() => { if (card && !playing) { try { card.close(); } catch {} card = null; meter = null; } }, 20_000); }

/**
 * One clip that may still be arriving. add(bytes) as 16-bit sound comes in, end() after the last, fail(error) if it broke
 * off. `ready` resolves once it can start (or rejects: nothing usable came). play() → { ok, cut, secs }: it played to its
 * end, or what there was of it was played and then it broke off after [secs] seconds. stop() is silence at once.
 */
export class Clip {
  constructor({ rate = 24000, finish = null } = {}) {
    Object.assign(this, { rate, fin: finish, odd: null, wait: [], secs: 0, bytes: 0, over: false, error: null, src: new Set(), at: 0, begun: false, dry: 0, late: 0, stopped: false, out: null, onstart: null });
    this.ready = new Promise((ok, no) => { this.ok = ok; this.no = no; }); this.ready.catch(() => {});
  }
  add(b) {
    if (this.over || !b.length) return;
    this.bytes += b.length;
    if (this.odd) { const j = new Uint8Array(b.length + 1); j[0] = this.odd[0]; j.set(b, 1); b = j; this.odd = null; }
    if (b.length % 2) { this.odd = b.slice(-1); b = b.subarray(0, b.length - 1); }
    const n = b.length >> 1, dv = new DataView(b.buffer, b.byteOffset, n * 2), x = new Float32Array(n);
    for (let i = 0; i < n; i++) x[i] = dv.getInt16(2 * i, true) / 32768;
    this.#queue(this.fin ? this.fin.push(x) : x);
  }
  #queue(x) { if (x.length) { this.wait.push(x); this.secs += x.length / this.rate; } if (this.secs >= READY_S) this.ok(this); this.#pump(); }
  end() { if (this.over) return; if (this.bytes < 200) return this.fail(new Error('sent no audio')); if (this.fin) this.#queue(this.fin.end()); this.over = true; this.ok(this); this.#pump(); }
  fail(e) { if (this.over) return; this.over = true; this.error = e; this.no(e); this.#pump(); }
  /** Seconds of sound still to play of what has come so far. */
  get left() { return this.begun ? Math.max(0, this.at - card.currentTime) + this.wait.reduce((s, x) => s + x.length, 0) / this.rate : this.secs; }
  get played() { return Math.max(0, this.secs - this.left); }
  play() {
    return new Promise((resolve) => {
      this.out = (r) => { if (this.out) { this.out = null; playing--; resolve(r); } };
      playing++;
      try { this.ctx = open(this.rate); if (this.ctx.state === 'suspended') this.ctx.resume().catch(() => {}); } catch (e) { this.error = e; return this.out({ ok: false, secs: 0 }); }
      this.begun = true; this.at = 0; this.#pump();
    });
  }
  #pump() {
    if (!this.begun || !this.out || this.stopped) return;
    const now = this.ctx.currentTime, have = this.wait.reduce((s, x) => s + x.length, 0) / this.rate;
    if (this.at <= now) {   // nothing is playing: start, or go on after it ran dry
      if (!this.over && have < (this.at ? AGAIN_S : READY_S)) { if (this.at && !this.dry) this.dry = this.at; return; }
      if (have) { const t = now + 0.01; if (this.dry) { this.late = Math.max(this.late, t - this.dry); this.dry = 0; } if (!this.at && this.onstart) this.onstart(); this.at = t; }
    }
    while (this.wait.length) {
      const x = this.wait.shift(), b = this.ctx.createBuffer(1, x.length, this.rate), s = this.ctx.createBufferSource();
      b.getChannelData(0).set(x); s.buffer = b; s.connect(meter || this.ctx.destination); s.start(this.at); this.at += x.length / this.rate;
      this.src.add(s); s.onended = () => { this.src.delete(s); if (!this.src.size) this.#pump(); };
    }
    if (this.over && !this.src.size) this.out({ ok: !this.error, cut: !!this.error, secs: this.secs });
  }
  stop() { this.stopped = true; for (const s of this.src) { s.onended = null; try { s.stop(); } catch {} } this.src.clear(); this.wait = []; if (this.out) this.out({ ok: true, secs: this.secs }); }
}
