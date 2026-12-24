// The pieces waiting to be said, one after another. Between two pieces it lets messages in, so a stop that came
// meanwhile is obeyed before the next piece is started.
'use strict';
function createLine(make, post, later = setImmediate) {
  let queue = [], busy = false;
  function next() {
    if (busy || !queue.length) return; busy = true; const m = queue.shift();
    try { post(make(m)); } catch (e) { post({ failed: m.id, error: e.message }); }
    busy = false; later(next);
  }
  return { add(m) { queue.push(m); later(next); }, /** Drops every piece asked for in [run] or before it. */ stop(run) { queue = queue.filter((m) => m.run > run); }, get length() { return queue.length; } };
}
module.exports = { createLine };
