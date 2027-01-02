"""Joins each chosen version's lines into one file, brings all files to the same loudness (BS.1770; one gain for the whole file, so
the lively and the quiet lines keep their difference), writes MP3 and checks the MP3 itself: not silent, not clipped, not cut off.
  python master.py <dir of versions> <out dir>"""
import hashlib, json, pathlib, subprocess, sys
import librosa, numpy as np, pyloudnorm, soundfile as sf
src, out = pathlib.Path(sys.argv[1]), pathlib.Path(sys.argv[2]); out.mkdir(parents=True, exist_ok=True)
here = pathlib.Path(__file__).parent; ids = [l['id'] for l in json.load(open(here / 'lines.json', encoding='utf8'))]
names = json.load(open(here / 'names.json', encoding='utf8')); GAP, RATE, WANT, TOP = 1.0, 24000, -21.0, 0.84
files = {}
for v, name in names.items():
    x = [np.zeros(int(0.3 * RATE))]
    for i in ids:
        y, r = sf.read(src / v / f'{i}.wav'); assert r == RATE and y.ndim == 1, (v, i, r); x += [y, np.zeros(int(GAP * RATE))]
    files[name] = np.concatenate(x)
m = pyloudnorm.Meter(RATE); lufs = {n: m.integrated_loudness(x) for n, x in files.items()}
# the same target for all, low enough that no file needs limiting to reach it
want = min([WANT] + [lufs[n] + 20 * np.log10(TOP / np.abs(x).max()) for n, x in files.items()])
rep = {}
for n, x in files.items():
    y = x * 10 ** ((want - lufs[n]) / 20); w = out / 'tmp.wav'; sf.write(w, y, RATE, subtype='PCM_16'); mp3 = out / f'{n}.mp3'
    subprocess.run(['ffmpeg', '-loglevel', 'error', '-y', '-i', w, '-b:a', '160k', mp3], check=True); w.unlink()
    z, _ = librosa.load(mp3, sr=RATE); loud = librosa.effects.split(z, top_db=45, frame_length=1024, hop_length=256); peak = float(np.abs(z).max())
    # each line: there is sound in it, and it has died away before the gap after it ends
    at, lines = int(0.3 * RATE), {}
    for i in ids:
        k = len(sf.read(src / next(v for v, q in names.items() if q == n) / f'{i}.wav')[0]); a = z[at:at + k]; tail = z[at + k + int(.1 * RATE):at + k + int(.8 * RATE)]
        lines[i] = {'s': round(k / RATE, 2), 'rmsDb': round(float(20 * np.log10(np.sqrt((a ** 2).mean()) + 1e-9)), 1), 'last20msDb': round(float(20 * np.log10(np.sqrt((a[-480:] ** 2).mean()) + 1e-9)), 1), 'gapDb': round(float(20 * np.log10(np.abs(tail).max() + 1e-9)), 1)}; at += k + int(GAP * RATE)
    rep[n] = {'lufs': round(float(m.integrated_loudness(z)), 2), 'peak': round(peak, 3), 'clipped': int((np.abs(z) >= 0.999).sum()), 'secs': round(len(z) / RATE, 2), 'wantedSecs': round(len(x) / RATE, 2), 'sha256': hashlib.sha256(mp3.read_bytes()).hexdigest(), 'bytes': mp3.stat().st_size, 'lines': lines}
    ok = peak < 0.99 and rep[n]['clipped'] == 0 and abs(len(z) - len(x)) < RATE * 0.2 and all(l['rmsDb'] > -45 and l['gapDb'] < -45 for l in lines.values()); rep[n]['ok'] = ok
    print(json.dumps({n: rep[n]}))
json.dump(rep, open(out / 'check.json', 'w'), indent=1); assert all(r['ok'] for r in rep.values()), 'a file failed its check'
