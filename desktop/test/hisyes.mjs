// aware.js for the tests where he himself types and has every reply in front of him. In the app both are facts to be shown, and count as no when nobody says so:
// what they take is tested with the real ones (realhand.test.mjs, yes.test.mjs, seen.e2e.js). A request here is all in its sentence unless the test says otherwise.
export const his = (aware) => new Proxy({}, { get: (_t, k) => (k === 'heard' ? (text, o = {}) => aware.heard(text, { hand: true, ...o })
  : k === 'finishReply' ? (text, raw = text, last = () => true, reached = () => true, ...more) => aware.finishReply(text, raw, last, reached, ...more)
  : k === 'addAsk' ? (what, run, detail = '') => aware.addAsk(what, run, detail) : aware[k]), has: (_t, k) => k in aware });
