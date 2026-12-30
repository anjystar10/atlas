// Writing down his words while Atlas still waits to be sure he has finished (King Anjy, 2026-12-30). That wait isn't
// shortened: only what used to come after it now happens during it, on this laptop's own hearing and nowhere else. If he
// goes on, what was written is thrown away unseen: nothing is shown, sent to the AI or approved from it. Plain rules, no
// clock, no sound; tools/voice-stream.json holds the phone to them too.

/** The quiet before it starts, at the earliest; how often in one recording; how much more he must have said since the last. */
export const EARLY_MS = 600, EARLY_MOST = 4, EARLY_GROWN_MS = 700;
/**
 * After how much quiet to start: past his usual pauses (nine in ten are shorter than [p90], known after [n] of them), so
 * a halting sentence doesn't set it off at every breath, but in time to be of use before the wait ([endMs]) is over.
 */
export const earlyAfter = (p90, n, endMs) => Math.max(EARLY_MS, Math.min(n >= 8 ? p90 + 100 : EARLY_MS, endMs - 400));

/**
 * One recording's early hearings: start(ep), asked as sound comes in, says whether to begin one now; fits(ep) whether the last
 * still holds all he said. Each time he goes on after one, it waits a little past the pause that fooled it, up to [most] ms.
 */
export class Early {
  constructor(after, most = Infinity) { Object.assign(this, { after, most: Math.max(after, most), runs: 0, at: -1, busy: false, quiet: 0 }); }
  start({ quietMs, speechMs }) {
    if (quietMs < this.quiet && this.quiet >= this.after && this.runs) this.after = Math.min(this.most, this.quiet + 100);
    this.quiet = quietMs;
    if (this.busy || this.runs >= EARLY_MOST || quietMs < this.after || speechMs < 300 || (this.runs && speechMs - this.at < EARLY_GROWN_MS)) return false;
    this.runs++; this.at = speechMs; return true;
  }
  fits({ speechMs }) { return this.runs > 0 && this.at === speechMs; }
}
