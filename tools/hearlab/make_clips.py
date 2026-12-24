"""Hearing lab: make spoken test clips from lines.tsv with Piper voices (natural) and espeak-ng (robotic, always
there), plus a silent clip and a noise clip.

  python make_clips.py VOICES_DIR OUT_DIR

These are machine voices reading clean sentences, so they show that the engine and the names hint WORK, not how well it
hears King Anjy. For that, record the same lines yourself as OUT_DIR/<id>.wav (any voice name) and run score.py.
"""
import glob, os, shutil, subprocess, sys, wave

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))


def lines():
    out = []
    for row in open(os.path.join(HERE, "lines.tsv"), encoding="utf-8"):
        if row.strip():
            i, text = row.rstrip("\n").split("\t", 1)
            out.append((i, text))
    return out


def write(path, pcm, rate=16000):
    with wave.open(path, "wb") as w:
        w.setnchannels(1); w.setsampwidth(2); w.setframerate(rate); w.writeframes(pcm.astype("<i2").tobytes())


def main(voices, out):
    os.makedirs(out, exist_ok=True)
    made = 0
    for onnx in sorted(glob.glob(os.path.join(voices, "*.onnx"))):
        voice = os.path.basename(onnx)[:-5]
        for i, text in lines():
            path = os.path.join(out, f"{i}.{voice}.wav")
            r = subprocess.run([sys.executable, "-m", "piper", "-m", onnx, "-f", path], input=text.encode(),
                               capture_output=True)
            if r.returncode != 0 or not os.path.exists(path) or os.path.getsize(path) < 2000:
                print(f"piper failed for {voice}: {r.stderr.decode('utf-8', 'replace')[-300:]}")
                if os.path.exists(path):
                    os.remove(path)
                break
            made += 1
    if shutil.which("espeak-ng"):
        for i, text in lines():
            path = os.path.join(out, f"{i}.espeak-en-gb.wav")
            subprocess.run(["espeak-ng", "-v", "en-gb", "-s", "150", "-w", path, text], check=True, capture_output=True)
            made += 1
    rng = np.random.default_rng(7)
    write(os.path.join(out, "_silence.wav"), np.zeros(32000))
    write(os.path.join(out, "_noise.wav"), rng.normal(0, 2500, 48000).clip(-32000, 32000))
    print(f"made {made} spoken clips, 1 silent, 1 noise in {out}")
    if made == 0:
        sys.exit("no voices could speak: nothing to test with")


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2])
