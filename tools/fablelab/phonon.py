"""D: another voice altogether. Phonon 31M (Gradium, Apache-2.0) with its own stock British men, on this runner's processor.
  python phonon.py <out dir> <voice> [takes]"""
import json, pathlib, sys, time, wave
import numpy as np, psutil, ptts
out, voice, takes = pathlib.Path(sys.argv[1]), sys.argv[2], int(sys.argv[3]) if len(sys.argv) > 3 else 1
out.mkdir(parents=True, exist_ok=True); ptts.set_num_threads(4); t0 = time.time()
tts = ptts.TTS('hf://gradium/phonon-31m-en@a924866d9e6e2ad91fc3c797d3ef28587f021026', lang='en', quant='q8', voice_catalog='hf://gradium/phonon-voices@6eb682034a8b7ddf8b0cc14664975b93f1bcb403')
tts.synth('Just getting ready.', voice=voice); rep = {'name': f'phonon-{voice}', 'settings': {'voice': voice}, 'loadMs': int((time.time() - t0) * 1000), 'lines': {}}
for l in json.load(open(pathlib.Path(__file__).with_name('lines.json'), encoding='utf8')):
    first, x = [], None
    for _ in range(takes):
        t = time.perf_counter(); got = []
        with tts.stream(l['text'], voice=voice) as s:
            for pcm in s:
                if not got: first.append((time.perf_counter() - t) * 1000)
                got.append(np.array(pcm, dtype=np.float32))
        whole = (time.perf_counter() - t) * 1000; x = np.concatenate(got)
    for n in (f"{l['id']}.wav", f"{l['id']}.raw.wav"):
        with wave.open(str(out / n), 'wb') as w: w.setnchannels(1); w.setsampwidth(2); w.setframerate(tts.sample_rate); w.writeframes((np.clip(x, -1, 1) * 32767).astype('<i2').tobytes())
    rep['lines'][l['id']] = {'sounds': [], 'firstMs': round(sorted(first)[len(first) // 2]), 'wholeMs': round(whole), 'secs': len(x) / tts.sample_rate, 'f0': []}
m = psutil.Process().memory_info(); rep['peakMb'] = round(getattr(m, 'peak_wset', m.rss) / 2**20)
json.dump(rep, open(out / 'report.json', 'w')); print(rep)
