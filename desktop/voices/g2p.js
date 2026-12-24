// From English words to the sounds a voice model reads ("Atlas" → "ˈatləs").
// Kokoro learned from Misaki's dictionaries (hexgrad, Apache-2.0), so Atlas looks words up in the same ones. This file is
// a small port of misaki/en.py: the dictionary, the endings (-s, -ed, -ing), stress, and words said differently by use
// ("a record", "to record"). A word in no dictionary goes to a tiny spelling-to-sound network (Peter Reid, Apache-2.0),
// run here in plain JavaScript. espeak-ng, the usual tool, is GPL-3 and isn't used.
'use strict';

const VOWELS = 'AIOQWYaiuæɑɒɔəɛɜɪʊʌᵻ', CONSONANTS = 'bdfhjklmnpstvwzðŋɡɹɾʃʒʤʧθ', PRIMARY = 'ˈ', SECONDARY = 'ˌ';
const STOPS = ';:,.!?—…', SYMBOLS = { '%': 'percent', '&': 'and', '+': 'plus', '@': 'at' };
const has = (o, k) => Object.prototype.hasOwnProperty.call(o, k);
const cap = (w) => w[0].toUpperCase() + w.slice(1).toLowerCase();

/** Puts a stress mark just before the vowel it belongs to. */
function restress(ps) {
  let out = '', pending = '';
  for (const c of ps) { if (c === PRIMARY || c === SECONDARY) { pending += c; continue; } if (pending && VOWELS.includes(c)) { out += pending; pending = ''; } out += c; }
  return out;
}
const anyVowel = (ps) => [...ps].some((c) => VOWELS.includes(c));
function applyStress(ps, stress) {
  if (ps == null || stress == null) return ps;
  const p = ps.includes(PRIMARY), s = ps.includes(SECONDARY);
  if (stress < -1) return ps.replace(/[ˈˌ]/g, '');
  if (stress === -1 || ((stress === 0 || stress === -0.5) && p)) return ps.replace(/ˌ/g, '').replace(/ˈ/g, SECONDARY);
  if ([0, 0.5, 1].includes(stress) && !p && !s) return anyVowel(ps) ? restress(SECONDARY + ps) : ps;
  if (stress >= 1 && !p && s) return ps.replace(/ˌ/g, PRIMARY);
  if (stress > 1 && !p && !s) return anyVowel(ps) ? restress(PRIMARY + ps) : ps;
  return ps;
}

// ---- which use of a word is meant, from its neighbours (misaki asks a language model; this covers the everyday cases)
const setOf = (s) => new Set(s.split(' '));
const BEFORE_VERB = setOf("to will would can could should shall may might must cannot can't won't don't doesn't didn't wouldn't shouldn't couldn't i you we they who please let's i'll you'll we'll they'll he'll she'll it'll i'd you'd we'd they'd and then never always also just not");
const BEFORE_NOUN = setOf("a an the my your his her its our their this that these those each every some any no another one two three four five six seven eight nine ten of in for with from by on at new old last next first second third per");
const AFTER_IMPERATIVE = setOf("a an the my your his her its our their this that these those it them me us him all any some");
const HAD_READ = setOf("have has had was were is are been be already i've you've we've they've he's she's it's having get got");
function useOf(words, i) {
  const w = words[i].toLowerCase(), prev = i > 0 && !words.stop[i - 1] ? words[i - 1].toLowerCase() : null, next = i + 1 < words.length && !words.stop[i] ? words[i + 1].toLowerCase() : null;
  const back = []; for (let k = i - 1; k >= 0 && back.length < 3 && !words.stop[k]; k--) back.push(words[k].toLowerCase());
  if (w === 'read' || w === 'reread') return back.some((b) => HAD_READ.has(b)) || /^(yesterday|he|she|it)$/.test(prev || '') ? 'VBD' : 'VB';
  if (w === 'used') return next === 'to' && !/^(is|are|was|were|be|been|being|get|getting)$/.test(prev || '') ? 'VBD' : 'VBN';
  if (w === 'wound') return next === 'up' || next === 'down' ? 'VBD' : 'NN';
  if (w === 'that') return next && /^(one|day|time|way|is|was|will|would|sounds|means|'s)$/.test(next) || !next ? 'DT' : 'IN';
  if (w === 'live' || w === 'lives') return (prev && /^(i|you|we|they|who|to|still|he|she|people)$/.test(prev)) || (next && /^(in|with|at|here|there|near|together|alone)$/.test(next) && !/^(is|are|was|were|be|go|goes|went|going|now|a|the)$/.test(prev || '')) ? 'VB' : 'NN';
  if (w === 'close') return next === 'to' && !BEFORE_VERB.has(prev) ? 'JJ' : prev && /^(very|so|too|how|pretty|really|quite|is|are|was|were|stay)$/.test(prev) ? 'JJ' : 'VB';
  if (w === 'minute') return prev === 'a' && next && !/^(ago|and|to|or|of|before|after)$/.test(next) && /^(amount|detail|change|difference)/.test(next) ? 'JJ' : 'NN';
  if (prev && BEFORE_NOUN.has(prev) && !(prev === 'one' && next && AFTER_IMPERATIVE.has(next))) return 'NN';
  if (prev && BEFORE_VERB.has(prev)) return 'VB';
  if (!prev && next && AFTER_IMPERATIVE.has(next)) return 'VB';
  if (next && AFTER_IMPERATIVE.has(next)) return 'VB';
  return 'NN?';
}
const parentTag = (t) => (!t ? t : t.startsWith('VB') ? 'VERB' : t === 'NN' || t === 'NNP' ? 'NOUN' : t === 'JJ' ? 'ADJ' : t === 'RB' ? 'ADV' : t);

// ---- the spelling-to-sound network: BART with one small layer each side, greedy
function readTensors(buf) {
  const n = Number(buf.readBigUInt64LE(0)), head = JSON.parse(buf.toString('utf8', 8, 8 + n)), out = {};
  for (const [k, v] of Object.entries(head)) {
    if (k === '__metadata__') continue;
    const at = 8 + n + v.data_offsets[0], bytes = buf.subarray(at, 8 + n + v.data_offsets[1]);
    out[k] = new Float32Array(new Uint8Array(bytes).buffer);
  }
  return out;
}
function network(buf, letters, sounds) {
  const T = readTensors(buf), D = 128;
  const linear = (x, W, b, rows, cols) => { const o = new Float32Array(rows); for (let r = 0; r < rows; r++) { let a = b ? b[r] : 0; for (let c = 0; c < cols; c++) a += W[r * cols + c] * x[c]; o[r] = a; } return o; };
  const lin = (name, x, rows = D, cols = D) => linear(x, T[name + '.weight'], T[name + '.bias'], rows, cols);
  const norm = (name, x) => { const w = T[name + '.weight'], b = T[name + '.bias']; let m = 0; for (const v of x) m += v; m /= D; let s = 0; for (const v of x) s += (v - m) ** 2; s = Math.sqrt(s / D + 1e-5); return x.map((v, i) => ((v - m) / s) * w[i] + b[i]); };
  const erf = (x) => { const t = 1 / (1 + 0.3275911 * Math.abs(x)); const y = 1 - (((((1.061405429 * t - 1.453152027) * t) + 1.421413741) * t - 0.284496736) * t + 0.254829592) * t * Math.exp(-x * x); return x >= 0 ? y : -y; };
  const gelu = (v) => 0.5 * v * (1 + erf(v / Math.SQRT2));
  const add = (a, b) => a.map((v, i) => v + b[i]);
  const attend = (name, q, keys, vals) => {
    const Q = lin(name + '.q_proj', q); const sc = keys.map((k) => { let a = 0; for (let i = 0; i < D; i++) a += Q[i] * k[i]; return a / Math.sqrt(D); });
    const top = Math.max(...sc); let z = 0; const w = sc.map((s) => { const e = Math.exp(s - top); z += e; return e; });
    const o = new Float32Array(D); vals.forEach((v, j) => { const p = w[j] / z; for (let i = 0; i < D; i++) o[i] += p * v[i]; });
    return lin(name + '.out_proj', o);
  };
  const feed = (p, x) => { const h = lin(p + '.fc1', x, 1024, D).map(gelu); return norm(p + '.final_layer_norm', add(x, lin(p + '.fc2', h, D, 1024))); };
  const embed = (side, id, pos) => { const x = new Float32Array(D), E = T['model.shared.weight'], P = T[`model.${side}.embed_positions.weight`]; for (let i = 0; i < D; i++) x[i] = E[id * D + i] + P[(pos + 2) * D + i]; return norm(`model.${side}.layernorm_embedding`, x); };
  const kv = (name, xs) => [xs.map((x) => lin(name + '.k_proj', x)), xs.map((x) => lin(name + '.v_proj', x))];
  return (word) => {
    const ids = [1, ...[...word].slice(0, 60).map((c) => { const i = letters.indexOf(c); return i < 4 ? 3 : i; }), 2];
    const E = 'model.encoder.layers.0', X = 'model.decoder.layers.0';
    let xs = ids.map((id, i) => embed('encoder', id, i));
    const [ek, ev] = kv(E + '.self_attn', xs);
    xs = xs.map((x) => feed(E, norm(E + '.self_attn_layer_norm', add(x, attend(E + '.self_attn', x, ek, ev)))));
    const [ck, cv] = kv(X + '.encoder_attn', xs);
    const sk = [], sv = []; let id = 1, out = '';
    for (let pos = 0; pos < 62; pos++) {
      let x = embed('decoder', id, pos);
      sk.push(lin(X + '.self_attn.k_proj', x)); sv.push(lin(X + '.self_attn.v_proj', x));
      x = norm(X + '.self_attn_layer_norm', add(x, attend(X + '.self_attn', x, sk, sv)));
      x = feed(X, norm(X + '.encoder_attn_layer_norm', add(x, attend(X + '.encoder_attn', x, ck, cv))));
      const W = T['model.shared.weight'], B = T.final_logits_bias; let best = 0, bs = -Infinity;
      for (let t = 0; t < 63; t++) { let a = B[t]; for (let i = 0; i < D; i++) a += W[t * D + i] * x[i]; if (a > bs) { bs = a; best = t; } }
      if (best === 2) break;
      id = best; if (id > 3) out += sounds[id];
    }
    return out;
  };
}
const LETTERS = { gb: "____AIQWYabdfhijklmnpstuvwz'-.BCDEFGHJKLMNOPRSTUVXZcegoqrxy", us: "____AIOWYbdfhijklmnpstuvwz'-.BCDEFGHJKLMNPQRSTUVXZacegoqrxy" };
const SOUNDS = { gb: '____AIQWYabdfhijklmnpstuvwzðŋɑɒɔəɛɜɡɪɹʃʊʌʒʤʧˈˌːθᵊ', us: '____AIOWYbdfhijklmnpstuvwzæðŋɑɔəɛɜɡɪɹɾʃʊʌʒʔʤʧˈˌθᵊᵻ' };

// letters that aren't English ones: those with an English neighbour (Hausa's ɓ, Danish ø), and other alphabets
const SPECIAL = { ø: 'o', œ: 'oe', æ: 'ae', ß: 'ss', ł: 'l', đ: 'd', ð: 'th', þ: 'th', ı: 'i', ŋ: 'ng', ɓ: 'b', ɗ: 'd', ƙ: 'k', ƴ: 'y', ɛ: 'e', ɔ: 'o' };
const FOREIGN = /[^\p{Script=Latin}\p{Script=Inherited}'.-]/u;

// ---- "how it's said": AN-jee, /ˈanʤi/, or simply a word that sounds the same (Angie)
const SAID = [['tch', 'ʧ'], ['igh', 'I'], ['eye', 'I'], ['eer', 'ɪə', 'ɪɹ'], ['air', 'ɛː', 'ɛɹ'], ['ear', 'ɪə', 'ɪɹ'], ['ee', 'iː', 'i'], ['ea', 'iː', 'i'], ['oo', 'uː', 'u'], ['ay', 'A'], ['ai', 'A'], ['ei', 'A'], ['oh', 'Q', 'O'], ['oa', 'Q', 'O'], ['ow', 'W'], ['ou', 'W'], ['oy', 'Y'], ['oi', 'Y'], ['aw', 'ɔː', 'ɔ'], ['ah', 'ɑː', 'ɑ'],
  ['uh', 'ʌ'], ['eh', 'ɛ'], ['ih', 'ɪ'], ['ar', 'ɑː', 'ɑɹ'], ['or', 'ɔː', 'ɔɹ'], ['er', 'ɜː', 'ɜɹ'], ['ur', 'ɜː', 'ɜɹ'], ['ir', 'ɜː', 'ɜɹ'], ['sh', 'ʃ'], ['ch', 'ʧ'], ['th', 'θ'], ['zh', 'ʒ'], ['ph', 'f'], ['ng', 'ŋ'], ['ck', 'k'], ['kh', 'k'], ['gh', 'ɡ'], ['qu', 'kw'],
  ['a', 'a', 'æ'], ['e', 'ɛ'], ['i', 'ɪ'], ['o', 'ɒ', 'ɑ'], ['u', 'ʊ'], ['y', 'j'], ['j', 'ʤ'], ['g', 'ɡ'], ['r', 'ɹ'], ['c', 'k'], ['x', 'ks'], ['q', 'k']];
function respell(text, british) {
  const parts = text.trim().split(/[-\s]+/).filter(Boolean); const loud = parts.map((p) => p.length > 1 && p === p.toUpperCase() && p !== p.toLowerCase());
  const main = loud.includes(true) ? loud.indexOf(true) : 0;
  return parts.map((p, k) => {
    let s = p.toLowerCase(), o = '';
    while (s) {
      const r = SAID.find(([l]) => s.startsWith(l));
      if (r) { o += british ? r[1] : r[2] || r[1]; s = s.slice(r[0].length); } else { if (/[a-z]/.test(s[0])) o += s[0]; s = s.slice(1); }
    }
    o = o.replace(/([bdfklmnpstvz])\1/g, '$1');
    if (british && o.endsWith('iː') && k !== main) o = o.slice(0, -1);   // the end of "happy"
    return k === main && anyVowel(o) ? restress(PRIMARY + o) : o;
  }).join('');
}

// words of Atlas's world that no dictionary has and the network gets wrong
const COMMON = { wifi: '/wˈIfI/', ethereum: 'ih-THEER-ee-um', kubernetes: 'koo-ber-NET-eez', supabase: 'SOO-puh-bayss', solana: 'soh-LAH-nuh', chatgpt: 'chat-jee-pee-TEE', openai: 'OH-pun-ay-eye' };

/** { gold, silver, oov (Buffer) }: one accent's dictionaries. british: which one. */
function create({ gold, silver, oov, british }) {
  const key = british ? 'gb' : 'us', net = oov ? network(oov, LETTERS[key], SOUNDS[key]) : null, guessed = new Map();
  // a dictionary entry counts for "word" and "Word" alike
  const get = (d, w) => { if (has(d, w)) return d[w]; if (w.length < 2) return undefined; if (w === w.toLowerCase()) { const c = cap(w); return has(d, c) ? d[c] : undefined; } if (w === cap(w)) { const l = w.toLowerCase(); return has(d, l) ? d[l] : undefined; } return undefined; };
  const inDict = (w) => get(gold, w) !== undefined || get(silver, w) !== undefined;
  const plain = (w) => /^[A-Za-z']+$/.test(w);

  function spell(word) {
    const ps = [...word].filter((c) => /[a-z]/i.test(c)).map((c) => gold[c.toUpperCase()]); if (!ps.length || ps.some((p) => typeof p !== 'string')) return null;
    const s = applyStress(ps.join(''), 0), i = s.lastIndexOf(SECONDARY); return i < 0 ? s : s.slice(0, i) + PRIMARY + s.slice(i + 1);
  }
  const known = (w) => inDict(w) || has(SYMBOLS, w) || (/^[A-Za-z]+$/.test(w) && (w.length === 1 || (w === w.toUpperCase() && get(gold, w.toLowerCase()) !== undefined) || w.slice(1) === w.slice(1).toUpperCase()));
  function lookup(word, tag, stress, ctx) {
    let proper = false;
    if (word === word.toUpperCase() && get(gold, word) === undefined) { word = word.toLowerCase(); proper = tag === 'NNP'; }
    let ps = get(gold, word); if (ps === undefined && !proper) ps = get(silver, word);
    if (ps && typeof ps === 'object') {
      let t = tag; if (ctx && ctx.vowel === null && has(ps, 'None')) t = 'None'; else if (!has(ps, t || '')) t = parentTag(t);
      ps = has(ps, t || '') ? ps[t] : ps.DEFAULT;
    }
    if (ps == null || (proper && !ps.includes(PRIMARY))) { const s = spell(word); if (s) return s; }
    return applyStress(ps == null ? null : ps, stress);
  }
  const TAU = 'AIOWYiuæɑəɛɪɹʊʌ', end = (s) => s[s.length - 1];
  const addS = (s) => (!s ? null : 'ptkfθ'.includes(end(s)) ? s + 's' : 'szʃʒʧʤ'.includes(end(s)) ? s + (british ? 'ɪ' : 'ᵻ') + 'z' : s + 'z');
  const addEd = (s) => (!s ? null : 'pkfθʃsʧ'.includes(end(s)) ? s + 't' : end(s) === 'd' ? s + (british ? 'ɪ' : 'ᵻ') + 'd' : end(s) !== 't' ? s + 'd' : british || s.length < 2 ? s + 'ɪd' : TAU.includes(s[s.length - 2]) ? s.slice(0, -1) + 'ɾᵻd' : s + 'ᵻd');
  const addIng = (s) => { if (!s) return null; if (british) { if ('əː'.includes(end(s))) return s + 'ɹɪŋ'; } else if (s.length > 1 && end(s) === 't' && TAU.includes(s[s.length - 2])) return s.slice(0, -1) + 'ɾɪŋ'; return s + 'ɪŋ'; };
  function endings(w, tag, stress, ctx) {
    let stem = null;
    if (w.length > 2 && w.endsWith('s')) {
      if (!w.endsWith('ss') && known(w.slice(0, -1))) stem = w.slice(0, -1);
      else if ((w.endsWith("'s") || (w.length > 4 && w.endsWith('es') && !w.endsWith('ies'))) && known(w.slice(0, -2))) stem = w.slice(0, -2);
      else if (w.length > 4 && w.endsWith('ies') && known(w.slice(0, -3) + 'y')) stem = w.slice(0, -3) + 'y';
      if (stem) return addS(lookup(stem, tag, stress, ctx));
    }
    if (w.length > 3 && w.endsWith('d')) {
      if (!w.endsWith('dd') && known(w.slice(0, -1))) stem = w.slice(0, -1);
      else if (w.length > 4 && w.endsWith('ed') && !w.endsWith('eed') && known(w.slice(0, -2))) stem = w.slice(0, -2);
      if (stem) return addEd(lookup(stem, 'VBD', stress, ctx));
    }
    if (w.length > 4 && w.endsWith('ing')) {
      if (w.length > 5 && known(w.slice(0, -3))) stem = w.slice(0, -3); else if (known(w.slice(0, -3) + 'e')) stem = w.slice(0, -3) + 'e';
      else if (w.length > 5 && /([bcdgklmnprstvxz])\1ing$|cking$/.test(w) && known(w.slice(0, -4))) stem = w.slice(0, -4);
      if (stem) return addIng(lookup(stem, 'VB', stress == null ? 0.5 : stress, ctx));
    }
    return null;
  }
  function special(w, tag, stress, ctx) {
    const v = ctx.vowel, l = w.toLowerCase();
    if (has(SYMBOLS, w)) return lookup(SYMBOLS[w], null, null, ctx);
    if (/^[A-Za-z](\.[A-Za-z])+\.?$/.test(w)) return spell(w);
    if (w === 'a' || (w === 'A' && tag !== 'NNP')) return tag === 'LETTER' ? 'ˈA' : 'ɐ';
    if (w === 'I') return SECONDARY + 'I';
    if (l === 'am' && tag !== 'NNP') return v === null || w !== 'am' || stress > 0 ? gold.am : 'ɐm';
    if (l === 'an' && tag !== 'NNP') return 'ɐn';
    if (l === 'to' && tag !== 'NNP') return v === null || v === undefined ? gold.to : v ? 'tʊ' : 'tə';
    if (l === 'in' && tag !== 'NNP') return (v === null || v === undefined ? PRIMARY : '') + 'ɪn';
    if (l === 'the' && tag !== 'NNP') return v ? 'ði' : 'ðə';
    if (l === 'used') return typeof gold.used === 'object' ? (tag === 'VBD' ? gold.used.VBD : gold.used.DEFAULT) : gold.used;
    return null;
  }
  /** The sounds of one word, or null when no dictionary has it. */
  function word(w, tag, ctx) {
    const stress = w === w.toLowerCase() ? null : w === w.toUpperCase() ? 2 : 0.5;
    const s = special(w, tag, stress, ctx); if (s != null) return s;
    let x = w; const l = w.toLowerCase();
    if (w.length > 1 && plain(w) && w !== l && (tag !== 'NNP' || w.length > 7) && !inDict(w) && (w === w.toUpperCase() || w.slice(1) === l.slice(1)) && (inDict(l) || endings(l, tag, stress, ctx))) x = l;
    if (known(x)) return lookup(x, tag, stress, ctx);
    if (x.endsWith("s'") && known(x.slice(0, -2) + "'s")) return lookup(x.slice(0, -2) + "'s", tag, stress, ctx);
    if (x.endsWith("'") && known(x.slice(0, -1))) return lookup(x.slice(0, -1), tag, stress, ctx);
    return endings(x, tag, stress, ctx);
  }
  /** A word no dictionary has: joined words apart (YouTube), capitals as letters, else the network's best guess. */
  function guess(w, ctx) {
    const bits = w.match(/[A-Z]+(?![a-z])|[A-Z]?[a-z']+/g) || [w];
    if (bits.length > 1 && bits.every((b) => b.length > 1)) { const ps = bits.map((b) => word(b, b === b.toUpperCase() ? 'NNP' : 'NN', ctx) || guess(b, ctx)); if (ps.every(Boolean)) return ps[0] + ps.slice(1).map((p) => applyStress(p, -0.5)).join(''); }
    const poss = /^(.+)'s$/.exec(w); if (poss) return addS(guess(poss[1], ctx));
    const ascii = [...w].map((c) => SPECIAL[c.toLowerCase()] || c).join('').normalize('NFD').replace(/\p{M}/gu, '').replace(/[^A-Za-z'.-]/g, '');   // café, Ọlá
    if (!ascii) return '';
    if (ascii !== w) { const p = word(ascii, 'NN', ctx); if (p) return p; }
    if (!guessed.has(ascii)) { if (guessed.size > 500) guessed.clear(); let p = net ? net(ascii) : spell(ascii) || ''; if (p && !p.includes(PRIMARY)) p = p.includes(SECONDARY) ? p.replace(SECONDARY, PRIMARY) : anyVowel(p) ? restress(PRIMARY + p) : p; guessed.set(ascii, p); }
    return guessed.get(ascii);
  }

  /** How a name on his list is said, as sounds: /…/ as given, a word that sounds the same, or syllables (AN-jee). */
  function saidAs(how) {
    const t = String(how || '').trim(); if (!t) return null;
    const ipa = /^\/(.+)\/$/.exec(t); if (ipa) return ipa[1].replace(/dʒ/g, 'ʤ').replace(/tʃ/g, 'ʧ').replace(/eɪ/g, 'A').replace(/aɪ/g, 'I').replace(/aʊ/g, 'W').replace(/ɔɪ/g, 'Y').replace(/[oə]ʊ/g, british ? 'Q' : 'O').replace(/g/g, 'ɡ').replace(/r/g, 'ɹ').replace(/æ/g, british ? 'a' : 'æ');
    if (!/-/.test(t) && !/[A-Z]{2}/.test(t)) return t.split(/\s+/).map((w) => word(w, 'NN', { vowel: null }) || guess(w, { vowel: null })).join(' ') || null;
    return respell(t, british) || null;
  }

  /** [text] in plain words (say.js) → sounds. names: { "anjy": "AN-jee" }. Words it has no sounds for (another alphabet) go in [lost]. */
  function phonemes(text, names = {}, lost = []) {
    const said = new Map(Object.entries({ ...COMMON, ...names }).map(([n, how]) => [n.toLowerCase(), saidAs(how)]).filter(([, p]) => p));
    let t = String(text);
    const toks = t.match(/[\p{L}\p{M}]+(?:\.[\p{L}](?![\p{L}]))+\.?|[\p{L}\p{M}]+(?:['-][\p{L}\p{M}]+)*'?|[^\s\p{L}\p{M}]|\s+/gu) || [];
    // each word with its neighbours, for the words whose sound depends on their use
    const words = [], at = []; words.stop = [];
    toks.forEach((k, i) => { if (/^[\p{L}]/u.test(k)) { words.push(k); words.stop.push(false); at[i] = words.length - 1; } else if (STOPS.includes(k) && words.length) words.stop[words.length - 1] = true; });
    const shouting = words.length > 2 && words.filter((w) => w.length > 1).every((w) => w === w.toUpperCase());
    const out = new Array(toks.length); let ctx = { vowel: null };
    for (let i = toks.length - 1; i >= 0; i--) {
      const k = toks[i]; let ps;
      if (/^\s+$/.test(k)) { out[i] = ' '; continue; }
      if (at[i] === undefined) { out[i] = STOPS.includes(k) || '()"'.includes(k) ? k : k === '-' ? ' ' : ''; if (STOPS.includes(k)) ctx = { vowel: null }; continue; }
      const poss = /^(.+)'s?$/.exec(k), bare = k.toLowerCase();
      const allCaps = k.length > 1 && k === k.toUpperCase() && !shouting;
      const letter = k.length === 1 && at[i] > 0 && /^(letter|plan|option|vitamin|grade|part)$/i.test(words[at[i] - 1]);
      const half = /^[ap]$/i.test(k) && toks[i + 1] === ' ' && toks[i + 2] === 'm';   // "a m", "p m"
      const tag = letter || half ? 'LETTER' : allCaps ? 'NNP' : useOf(words, at[i]);
      if (said.has(bare)) ps = said.get(bare);
      else if (poss && said.has(poss[1].toLowerCase())) ps = addS(said.get(poss[1].toLowerCase()));
      else if (half) ps = applyStress(gold[k.toUpperCase()], 0);
      else if (letter) ps = gold[k.toUpperCase()];
      else ps = word(shouting ? k.toLowerCase() : k, tag, ctx);
      if (ps == null && k.includes('-')) { const bits = k.split('-').filter(Boolean); ps = bits.map((b, n) => { const p = said.get(b.toLowerCase()) || word(b, b.length > 1 && b === b.toUpperCase() ? 'NNP' : 'NN', n < bits.length - 1 ? { vowel: undefined } : ctx) || guess(b, ctx); return n && bits.length === 2 ? applyStress(p, -0.5) : p; }).join(' '); }
      if (ps == null) ps = FOREIGN.test(k) ? '' : guess(k, ctx);
      if (!ps && /[\p{L}]/u.test(k)) lost.push(k);
      out[i] = ps;
      const first = [...ps].find((c) => VOWELS.includes(c) || CONSONANTS.includes(c)); if (first) ctx = { vowel: VOWELS.includes(first) };
    }
    return out.join('').replace(/ɾ/g, 'T').replace(/ʔ/g, 't').replace(/\s+/g, ' ').trim();
  }
  return { phonemes, saidAs, guess: (w) => guess(w, { vowel: null }) };
}

module.exports = { create, respell, applyStress, useOf };
