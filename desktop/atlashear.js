// Atlas Hearing: speech written down on this laptop's NVIDIA card with Qwen3-ASR (Apache-2.0), before any cloud
// service is asked (King Anjy, 2026-12-24). Optional and one click, like Atlas Voice (atlasvoice.js): its own Python
// environment in Atlas's data folder, and a small server on 127.0.0.1 (hear-server/server.py) that keeps the model
// loaded. When it isn't installed, is still loading or fails, the cloud speech models hear as before.
// What is said is never logged or saved here.
'use strict';
const path = require('path');
const fs = require('fs');
const crypto = require('crypto');
const { spawn, execFile } = require('child_process');
const { parseGpus, pythonVersion } = require('./atlasvoice');
/** Only 3.12: the pinned packages (hear-server/constraints.txt) have no build for the others. */
const pythonOk = (v) => !!v && v[0] === 3 && v[1] === 12;

const MODELS = { large: 'Qwen/Qwen3-ASR-1.7B', small: 'Qwen/Qwen3-ASR-0.6B' };
const TORCH_INDEX = 'https://download.pytorch.org/whl/cu124';
/** The version hear-server/server.py reads the model's scores from. */
const PACKAGE = 'qwen-asr==0.0.6';
/** The exact models hear-server/server.py loads (its REVISIONS). */
const REVISIONS = { [MODELS.large]: '7278e1e70fe206f11671096ffdd38061171dd6e5', [MODELS.small]: '5eb144179a02acc5e5ba31e748d22b0cf3e303b0' };
const MAX_WAV_B64 = 4_000_000;   // a piece is at most 55 s (hearlong.js): about 2.4 million characters

// ------------------------------------------------------------------ pure logic (tested in test/atlashear.test.mjs)

/** The model for a card: 1.7B with about 6 GB, 0.6B with 3 GB or more, else none. (A 6 GB card may report a little less.) */
function pickModel(vramMb) {
  const gb = (vramMb / 1024).toFixed(1);
  if (vramMb >= 5.9 * 1024) return { id: MODELS.large, size: '1.7B', why: `${gb} GB of graphics memory: the accurate model fits` };
  if (vramMb >= 3 * 1024) return { id: MODELS.small, size: '0.6B', why: `${gb} GB of graphics memory: the smaller model fits` };
  return null;
}
const venvPython = (venv) => (process.platform === 'win32' ? path.join(venv, 'Scripts', 'python.exe') : path.join(venv, 'bin', 'python'));
/** The install, as the commands it runs. The model goes into a plain folder: the usual cache makes links, which Windows refuses to most accounts (found on his laptop, 2026-12-24). */
function installPlan(python, venvDir, model, modelDir, pins) {
  const py = venvPython(venvDir);
  return [
    { label: 'Making Atlas Hearing its own Python environment', cmd: python.cmd, args: [...python.args, '-m', 'venv', venvDir] },
    { label: 'Installing PyTorch for your graphics card (about 2.5 GB)', cmd: py, args: ['-m', 'pip', 'install', '-q', '--retries', '20', '--timeout', '60', 'torch==2.6.0', 'torchaudio==2.6.0', '--index-url', TORCH_INDEX] },
    { label: 'Installing Qwen3-ASR', cmd: py, args: ['-m', 'pip', 'install', '-q', '--retries', '20', '--timeout', '60', PACKAGE, '-c', pins] },
    { label: `Downloading the hearing model (${model.size})`, cmd: py, args: ['-c', `from huggingface_hub import snapshot_download as d; d(${JSON.stringify(model.id)}, revision=${JSON.stringify(REVISIONS[model.id])}, local_dir=${JSON.stringify(modelDir)})`] },
  ];
}
/** What this was tested with: the exact version of everything Qwen3-ASR brings along. */
const constraints = (appDir) => path.join(appDir, 'hear-server', 'constraints.txt').replace('app.asar', 'app.asar.unpacked');
/** How long to wait for a recording's words before the cloud is asked instead: a few seconds, and more for a long one. */
const waitMs = (b64Length) => Math.min(45_000, 6_000 + Math.round((b64Length * 3 / 4 / 32_000) * 500));
/** The server's answer as { ok, ... } for the page: an error object can't cross from the main process whole. */
const EARLY_MS = 2000;   // after that nobody needs his words so far any more
function reading(status, body) {
  const o = body && typeof body === 'object' ? body : {};
  if (status === 200 && typeof o.text === 'string') return { ok: true, text: o.text, language: typeof o.language === 'string' ? o.language : null, unsure: o.unsure !== false, ms: Number(o.ms) || 0 };
  return { ok: false, status, unsupported: status === 422, loading: status === 503, busy: status === 503 && o.error === 'busy', error: String(o.error || `status ${status}`).slice(0, 200) };
}

// ------------------------------------------------------------------ the running side (main process)

function create({ dataDir, appDir, onChange = () => {}, launch = spawn, get = fetch }) {
  const home = path.join(dataDir, 'atlas-hearing'), venv = path.join(home, 'venv'), py = venvPython(venv);
  const script = path.join(appDir, 'hear-server', 'server.py').replace('app.asar', 'app.asar.unpacked');
  const cfgFile = path.join(home, 'config.json');
  const modelDir = (id) => path.join(home, String(id).split('/').pop());
  const st = { phase: 'unknown', step: '', error: null, gpu: null, model: null, port: 0, ready: false, installing: false, languages: [], device: null };
  let proc = null, token = '', wanted = false, crashes = 0, poll = null;

  const readCfg = () => { try { return JSON.parse(fs.readFileSync(cfgFile, 'utf8')); } catch { return {}; } };
  const installed = () => !!readCfg().installed && fs.existsSync(py);
  const run = (cmd, args, ms = 120_000) => new Promise((res) => execFile(cmd, args, { timeout: ms, windowsHide: true, maxBuffer: 16e6 }, (err, out, errOut) => res({ ok: !err, out: String(out || '') + String(errOut || '') })));
  const tell = () => { try { onChange(status()); } catch {} };

  async function detect() {
    const smi = await run('nvidia-smi', ['--query-gpu=name,memory.total', '--format=csv,noheader,nounits'], 15_000);
    const gpu = (smi.ok ? parseGpus(smi.out) : []).sort((a, b) => b.vramMb - a.vramMb)[0] || null;
    let python = null;
    for (const c of process.platform === 'win32' ? [['py', ['-3.12']], ['python', []]] : [['python3.12', []], ['python3', []]]) {
      const r = await run(c[0], [...c[1], '--version'], 15_000), v = pythonVersion(r.out);
      if (r.ok && pythonOk(v)) { python = { cmd: c[0], args: c[1] }; break; }
    }
    st.gpu = gpu; st.model = gpu ? pickModel(gpu.vramMb) : null;
    if (!st.installing) st.phase = installed() ? 'installed' : !gpu ? 'no-gpu' : !st.model ? 'gpu-too-small' : !python ? 'no-python' : 'can-install';
    return { ...status(), python };
  }

  async function install() {
    if (st.installing) return status();
    const d = await detect();
    if (!d.python) throw new Error('Atlas Hearing needs Python 3.12 on this laptop (python.org).');
    if (!st.model) throw new Error('Atlas Hearing needs an NVIDIA graphics card with 3 GB of memory or more.');
    st.installing = true; st.error = null; fs.mkdirSync(home, { recursive: true });
    try {
      for (const s of installPlan(d.python, venv, st.model, modelDir(st.model.id), constraints(appDir))) {
        st.step = s.label; tell();
        const r = await run(s.cmd, s.args, 6 * 60 * 60_000);   // his internet can be slow
        if (!r.ok) throw new Error(`${s.label} failed: ${r.out.trim().split('\n').slice(-3).join(' ').slice(0, 300)}`);
      }
      fs.writeFileSync(cfgFile, JSON.stringify({ installed: true, model: st.model.id, at: Date.now() }, null, 1));
      st.phase = 'installed'; st.step = '';
    } catch (e) { st.error = e.message; st.phase = 'failed'; throw e; } finally { st.installing = false; tell(); }
    return start();
  }

  async function health() {
    if (!proc || !st.port) return;
    try {
      const r = await get(`http://127.0.0.1:${st.port}/health`, { headers: { 'X-Atlas-Token': token }, signal: AbortSignal.timeout(3000) });
      const o = await r.json(), was = st.ready;
      st.ready = !!o.ready; st.error = o.error || null; st.device = o.device || null; st.languages = Array.isArray(o.languages) ? o.languages : [];
      if (st.ready || st.error) { clearInterval(poll); poll = null; }
      if (st.ready !== was || st.error) tell();
    } catch {}
  }

  /**
   * Closing its input is what stops it. On Windows an environment's python.exe only starts the real one, so kill() alone
   * would leave that running, holding the graphics card (seen on his laptop, 2026-12-24).
   */
  const close = (p) => { try { p.stdin.end(); } catch {} const t = setTimeout(() => { try { p.kill(); } catch {} }, 4000); t.unref?.(); p.on('exit', () => clearTimeout(t)); };

  /** Starts it if it's installed and not already running. The first words are heard once the model has loaded. */
  function start() {
    wanted = true;
    if (proc || !installed()) return status();
    token = crypto.randomBytes(24).toString('hex');
    st.port = 0; st.ready = false; st.error = null; st.phase = 'installed';
    // the token goes through the environment (a command line can be read by any program); the server stops by itself
    // when its input closes, so it never outlives Atlas and keeps the graphics card
    const p = proc = launch(py, [script, '--model', modelDir(readCfg().model || MODELS.large), '--port', '0', '--until-stdin-closes'],
      { windowsHide: true, stdio: ['pipe', 'pipe', 'ignore'], env: { ...process.env, ATLAS_HEAR_TOKEN: token, HF_HUB_OFFLINE: '1', PYTHONUTF8: '1' } });
    // it says which port Windows gave it, so the token and his voice never go to another program that took one first
    let said = ''; let why = null;
    p.stdout.on('data', (b) => { if (proc !== p) return; said = (said + b).slice(-4000); const m = /^listening (\d+)\r?$/m.exec(said); if (m && !st.port) { st.port = Number(m[1]); } const f = /^load failed: (.*)$/m.exec(said); if (f) why = f[1].trim(); });
    const gone = () => {
      if (proc !== p) return;
      proc = null; st.ready = false; st.port = 0; clearInterval(poll); poll = null;
      if (wanted && ++crashes <= 3) setTimeout(() => { if (wanted) start(); }, 10_000 * crashes).unref?.();
      else if (wanted) st.error = 'It stopped several times. Press Start to try again.';
      if (why) st.error = why;
      tell();
    };
    p.on('exit', gone); p.on('error', gone);
    poll = setInterval(health, 1500); poll.unref?.();
    return status();
  }
  function stop() { wanted = false; crashes = 0; clearInterval(poll); poll = null; const p = proc; proc = null; if (p) close(p); st.ready = false; st.port = 0; }

  /** One recording's words: { ok: true, text, language, unsure } or { ok: false, unsupported, busy, error }. Never throws. [early]: his words so far, only if nothing else has to be written down (server.py early). */
  async function hear(wav, hint, language, early = false) {
    if (!st.ready || !proc || !st.port) return { ok: false, status: 503, loading: true, error: 'not running' };
    if (typeof wav !== 'string' || !wav || wav.length > MAX_WAV_B64) return { ok: false, status: 413, error: 'no recording, or too long' };
    try {
      const r = await get(`http://127.0.0.1:${st.port}/hear`, { method: 'POST', signal: AbortSignal.timeout(early ? EARLY_MS + 500 : waitMs(wav.length)),
        headers: { 'Content-Type': 'application/json', 'X-Atlas-Token': token }, body: JSON.stringify({ audio: wav, hint: String(hint || '').slice(0, 2000), language: String(language || 'auto').slice(0, 20), wait_ms: early ? EARLY_MS : waitMs(wav.length) - 500, ...(early ? { early: true } : {}) }) });
      const got = reading(r.status, await r.json().catch(() => null));
      if (got.ok) crashes = 0;   // it works: a model that dies on every recording is not started for ever
      return got;
    } catch (e) { return { ok: false, status: 0, error: e && e.name === 'TimeoutError' ? 'it took too long' : 'it stopped answering' }; }
  }

  function status() {
    return { phase: st.phase, step: st.step, error: st.error, installing: st.installing, ready: st.ready, running: !!proc, device: st.device, languages: st.languages,
      gpu: st.gpu, model: st.model && { id: st.model.id, size: st.model.size, why: st.model.why }, installedModel: readCfg().model || null };
  }
  return { detect, install, start, stop, hear, status, health };
}

module.exports = { create, pythonOk, pickModel, installPlan, waitMs, reading, MODELS, REVISIONS, PACKAGE, MAX_WAV_B64 };
