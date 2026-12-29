"""What the tuning steps share: where things are, and when the graphics card may be used."""
import json, os, random, subprocess, sys, time
from pathlib import Path

import guard
import record                                               # tools/hearlab/record.py (guard puts it on the path)

HOME = Path.home()
CLIPS = HOME / "Documents" / "Atlas voice training"         # his recordings of train_lines.tsv
TEST_CLIPS = HOME / "Documents" / "Atlas voice test"        # his recordings of fifty.tsv: never trained on
GENERAL = HOME / "atlas-hear-lab" / "clips"                 # machine voices reading lines.tsv
BASE = Path(os.environ.get("ATLAS_HEAR_BASE") or HOME / "atlas-hear-lab" / "model")   # only ever read
RUNS = Path(os.environ.get("ATLAS_HEAR_RUNS") or HOME / "atlas-hear-tune" / "runs")
HINT = (guard.LAB / "hint.txt").read_text(encoding="utf-8").strip()
RATE = 16000
OTHERS_MIB = 700                                            # more than this in use on the card: somebody is working on it


def stop(text):
    raise SystemExit(text)


def private(folder):
    """His voice and what comes from it stay out of every git repository (this one is public)."""
    if record.inside_repo(folder):
        stop(f"{folder} is inside a git repository. His voice must not end up in one: choose another folder.")
    return Path(folder)


def write_json(path, data):
    tmp = Path(str(path) + ".part")
    tmp.write_text(json.dumps(data, indent=1, ensure_ascii=False), encoding="utf-8")
    os.replace(tmp, path)


def read_json(path):
    return json.loads(Path(path).read_text(encoding="utf-8"))


def read_jsonl(path):
    return [json.loads(r) for r in Path(path).read_text(encoding="utf-8").splitlines() if r.strip()]


def recording_now():
    """Is the recorder open? Nothing heavy may run then: the fan would be in every recording."""
    import psutil
    for p in psutil.process_iter(["cmdline"]):
        c = p.info["cmdline"] or []
        if "python" in " ".join(c[:1]).lower() and any(os.path.basename(x) == "record.py" for x in c[1:]):
            return True
    return False


def card_used():
    """MiB in use on the graphics card, by everybody."""
    r = subprocess.run(["nvidia-smi", "--query-gpu=memory.used", "--format=csv,noheader,nounits"], capture_output=True, text=True,
                       creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0))
    if r.returncode:
        stop("The graphics card doesn't answer (nvidia-smi failed).")
    return int(r.stdout.split()[0])


def card_free_or_stop():
    if not on_mains():
        stop("The laptop is on battery. Plug it in, then run this again.")
    if PAUSE.exists():
        stop(f"Paused: {PAUSE} is there. Delete it to let this run.")
    if recording_now():
        stop("The recorder is open. Close it (Ctrl+C in its window) and run this again: the fan would be in the recordings.")
    used = card_used()
    if used > OTHERS_MIB:
        stop(f"Something else is using the graphics card ({used} MiB). If that is Atlas Hearing, turn it off in Atlas, then "
             "run this again. Nothing was stopped or changed.")


PAUSE = RUNS.parent / "PAUSE"                               # while this file exists, nothing here uses the card


def full_speed(pid=None):
    """Windows slows a program without a window down to save power: measured on 2026-12-29, 7 s a step without that and more than
    three times as long with it. This asks it not to, for one program of ours only (default this one) and what it started. No
    Windows setting is changed. True if Windows agreed."""
    if os.name != "nt":
        return False
    import ctypes, psutil
    k = ctypes.WinDLL("kernel32"); k.OpenProcess.restype = ctypes.c_void_p; done = []
    try:
        me = psutil.Process(pid); all_of_us = [me] if pid is None else [me, *me.children(recursive=True)]
    except psutil.Error:
        return False
    for p in all_of_us:
        h = ctypes.c_void_p(k.OpenProcess(0x0200, False, p.pid))                # PROCESS_SET_INFORMATION
        if h.value:
            want = (ctypes.c_ulong * 3)(1, 1, 0)                                # version 1; execution speed: not slowed
            done.append(bool(k.SetProcessInformation(h, 4, want, 12))); k.CloseHandle(h)   # 4: ProcessPowerThrottling
    return bool(done) and all(done)


def gently():
    """The laptop stays usable: everything else goes first."""
    full_speed()
    import psutil, torch
    if os.name == "nt":
        psutil.Process().nice(psutil.BELOW_NORMAL_PRIORITY_CLASS)
    torch.set_num_threads(2)


def on_mains():
    """Is the laptop plugged in? True where that can't be told (a desktop, or not Windows)."""
    if os.name != "nt":
        return True
    import ctypes
    s = (ctypes.c_ubyte * 12)()                              # SYSTEM_POWER_STATUS: the first byte is 0 battery, 1 mains, 255 unknown
    return not ctypes.windll.kernel32.GetSystemPowerStatus(s) or s[0] != 0


_looked = [0.0]


def card_wanted(ours=0):
    """Why the card should be given up now, or None. Looks at most every 10 seconds. ours: bytes this program holds."""
    if time.monotonic() - _looked[0] < 10:
        return None
    _looked[0] = time.monotonic()
    if not on_mains():
        return "The laptop is on battery."
    if PAUSE.exists():
        return f"{PAUSE} is there."
    if recording_now():
        return "The recorder was opened."
    if atlas_wants_it():
        return "Atlas Hearing or Atlas Voice was started."
    if card_used() - ours / 2 ** 20 > OTHERS_MIB + 500:      # 500: what Windows and CUDA themselves take for this program
        return "Something else is using the graphics card."
    return None


def atlas_wants_it():
    import psutil
    for p in psutil.process_iter(["cmdline"]):
        if any(x.replace("\\", "/").endswith(("hear-server/server.py", "voice-server/server.py")) for x in p.info["cmdline"] or []):
            return True
    return False


def load_base(path=None):
    """The base model on the card, the way server.py loads it."""
    import torch
    from qwen_asr import Qwen3ASRModel
    import transformers
    transformers.logging.set_verbosity_error()
    if not torch.cuda.is_available():
        stop("The graphics card can't be used from this Python.")
    free, _ = torch.cuda.mem_get_info()
    total = torch.cuda.get_device_properties(0).total_memory
    # Windows would quietly go on in the laptop's own memory, many times slower: better a clear "out of memory"
    torch.cuda.set_per_process_memory_fraction(min(1.0, max(0.1, (free - 100 * 2 ** 20) / total)))
    return Qwen3ASRModel.from_pretrained(str(path or BASE), device_map="cuda:0", dtype=torch.bfloat16, max_inference_batch_size=1,
                                         max_new_tokens=256)


def read_audio(path):
    x, rate = guard.samples(path)
    if rate != RATE:
        import librosa
        x = librosa.resample(x, orig_sr=rate, target_sr=RATE)
    return x


def seeded(*key):
    return random.Random("|".join(map(str, key)))
