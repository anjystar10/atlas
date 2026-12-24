// The pieces waiting to be said, one after another. Making a piece blocks this process, and messages are read one per turn
// of its loop, so it takes a short breath between two pieces: a stop that came meanwhile is then obeyed before the next one.
'use strict';
function createLine(make, post, { soon = setImmediate, breath = (fn) => setTimeout(fn, 15) } = {}) {
  let queue = [], busy = false;
  function next() {
    if (busy || !queue.length) return; busy = true; const m = queue.shift();
    try { post(make(m)); } catch (e) { post({ failed: m.id, error: e.message }); }
    breath(() => { busy = false; next(); });
  }
  return { add(m) { queue.push(m); soon(next); }, /** Drops every piece asked for in [run] or before it. */ stop(run) { queue = queue.filter((m) => m.run > run); }, get length() { return queue.length; } };
}
module.exports = { createLine };
