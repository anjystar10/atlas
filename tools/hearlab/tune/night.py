"""Runs the long steps one after the other, unattended: waits while the card is wanted by something else, then carries on.

  python night.py NAME -- crowd           listen and prepare
  python night.py NAME -- train --epochs 3
  python night.py NAME -- merge
Give several, separated by "then":  python night.py NAME -- crowd then train --epochs 3 then merge then judge

To pause it by hand, make an empty file called PAUSE in the folder above runs; delete the file and it goes on.
"""
import subprocess, sys, time

import common, guard


def free():
    return not common.PAUSE.exists() and not common.recording_now() and not common.atlas_wants_it() and common.card_used() <= common.OTHERS_MIB


def stay_awake():
    """Asks Windows not to fall asleep while this program runs. No setting is changed, and it ends with the program. Closing
    the lid or unplugging can still put the laptop to sleep; the steps carry on afterwards."""
    if sys.platform == "win32":
        import ctypes
        ctypes.windll.kernel32.SetThreadExecutionState(0x80000000 | 0x00000001)


def main():
    stay_awake()
    name, dash, rest = sys.argv[1], sys.argv[2], sys.argv[3:]
    if dash != "--" or not rest:
        common.stop(__doc__)
    steps = [s.split("\x00") for s in "\x00".join(rest).split("\x00then\x00")]
    for step, *more in steps:
        while True:
            calm = 0
            while calm < 3:                                  # free for half a minute, not just between two programs
                calm = calm + 1 if free() else 0
                time.sleep(10)
            print(f"\n== {step}, {time.strftime('%H:%M')} ==", flush=True)
            r = subprocess.run([sys.executable, "-W", "ignore", str(guard.HERE / f"{step}.py"), name, *more],
                               stdin=subprocess.DEVNULL, stdout=sys.stdout, stderr=sys.stderr,   # or a hidden window swallows them
                               creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0))
            if r.returncode == 0:
                break
            if r.returncode != 4 and free():                  # not free: somebody took the card while it was starting
                common.stop(f"{step} stopped with an error ({r.returncode}).")


if __name__ == "__main__":
    main()
