"""Measures every version: pitch (range and movement, in semitones), what the pitch does at the end, loudness movement, pauses,
whether the words survive (Whisper), whether it's still the same voice (speaker similarity to A) and a naturalness guess (UTMOS).
None of it says which one sounds better.   python measure.py <dir of versions> <out.json>"""
import json, pathlib, re, sys
import numpy as np, parselmouth, librosa, torch, jiwer
from faster_whisper import WhisperModel
from resemblyzer import VoiceEncoder, preprocess_wav
_load = torch.load

def trusting(*a, **k):   # Resemblyzer's own weights are in the old format, from its own PyPI package
    return _load(*a, **{**k, 'weights_only': False})

torch.load = trusting
root = pathlib.Path(sys.argv[1]); lines = {l['id']: l['text'] for l in json.load(open(pathlib.Path(__file__).with_name('lines.json'), encoding='utf8'))}
asr, enc = WhisperModel('small.en', device='cpu', compute_type='int8'), VoiceEncoder('cpu')
mos = torch.hub.load('tarepan/SpeechMOS:v1.2.0', 'utmos22_strong', trust_repo=True)
norm = lambda s: re.sub(r'[^a-z0-9 ]', '', s.lower().replace('10', 'ten').replace('40', 'forty').replace('2 ', 'two ').replace('kilometers', 'kilometres').replace('canceled', 'cancelled')).split()
def one(f):
    s = parselmouth.Sound(str(f)); p = s.to_pitch_ac(time_step=0.01, pitch_floor=60, pitch_ceiling=400); hz = p.selected_array['frequency']; t = p.xs(); v = hz > 0
    st = 12 * np.log2(hz[v] / 100); tv = t[v]; end = st[tv > tv[-1] - 0.25]; before = st[(tv <= tv[-1] - 0.25) & (tv > tv[-1] - 1.0)]
    i = s.to_intensity(minimum_pitch=75, time_step=0.01).values[0]; loud = i[i > i.max() - 30]
    y, _ = librosa.load(f, sr=16000); q = i < i.max() - 30; runs = [len(r) for r in ''.join('q' if a else '.' for a in q).strip('q').split('.') if len(r) >= 8]
    return {'middleHz': round(float(np.median(hz[v])), 1), 'rangeSt': round(float(np.percentile(st, 95) - np.percentile(st, 5)), 2), 'moveSt': round(float(st.std()), 2), 'endSt': round(float(np.median(end) - np.median(before)), 2) if len(end) and len(before) else None,
            'loudSd': round(float(loud.std()), 2), 'pauses': [r * 10 for r in runs], 'mos': round(float(mos(torch.from_numpy(y)[None], 16000)), 2)}
res, refs = {}, {}
vers = sorted((d for d in root.iterdir() if (d / 'report.json').exists()), key=lambda d: (d.name != 'A', d.name))
for d in vers:
    rep = json.load(open(d / 'report.json')); r = res[d.name] = {k: rep[k] for k in ('settings', 'loadMs', 'peakMb')}; r['lines'] = {}
    for k, text in lines.items():
        m = one(d / f'{k}.wav'); heard = ' '.join(s.text for s in asr.transcribe(librosa.load(d / f'{k}.wav', sr=16000)[0], beam_size=5)[0])
        e = enc.embed_utterance(preprocess_wav(d / f'{k}.raw.wav')); refs.setdefault(k, e)
        m |= {'heard': heard.strip(), 'wer': round(jiwer.wer(' '.join(norm(text)), ' '.join(norm(heard))), 2), 'sameVoice': round(float(e @ refs[k]), 3), **{x: rep['lines'][k][x] for x in ('firstMs', 'wholeMs', 'secs', 'sounds')}}
        fs = [x for c in rep['lines'][k]['f0'] for x in c if x > 50]
        if fs: m['modelRangeSt'] = round(float(12 * np.log2(np.percentile(fs, 95) / np.percentile(fs, 5))), 2)
        r['lines'][k] = m
    L = list(r['lines'].values()); r['mean'] = {x: round(float(np.mean([l[x] for l in L])), 2) for x in ('middleHz', 'rangeSt', 'moveSt', 'loudSd', 'mos', 'wer', 'sameVoice', 'firstMs')}
    print(f"{d.name:22}", r['mean'], 'peak', r['peakMb'], '| end:', {k: l['endSt'] for k, l in r['lines'].items()}, '| range:', {k: l['rangeSt'] for k, l in r['lines'].items()}, '| wrong:', {k: l['heard'] for k, l in r['lines'].items() if l['wer']}, flush=True)
json.dump(res, open(sys.argv[2], 'w'), indent=1, ensure_ascii=False)
