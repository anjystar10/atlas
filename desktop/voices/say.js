// From written text to the words a person would say: "£3.50 at 7:05" becomes "three pounds fifty at seven oh five".
// The voices only know words, so every number, time, date, sum of money and symbol is spelled out here first.
// Plain logic, no files and no network: tested in test/voices.test.mjs.
'use strict';

const ONES = ['zero', 'one', 'two', 'three', 'four', 'five', 'six', 'seven', 'eight', 'nine', 'ten', 'eleven', 'twelve', 'thirteen', 'fourteen',
  'fifteen', 'sixteen', 'seventeen', 'eighteen', 'nineteen'];
const TENS = ['', '', 'twenty', 'thirty', 'forty', 'fifty', 'sixty', 'seventy', 'eighty', 'ninety'];
const BIG = ['', ' thousand', ' million', ' billion', ' trillion', ' quadrillion'];

const below100 = (n) => (n < 20 ? ONES[n] : TENS[Math.floor(n / 10)] + (n % 10 ? '-' + ONES[n % 10] : ''));
const below1000 = (n) => (n < 100 ? below100(n) : ONES[Math.floor(n / 100)] + ' hundred' + (n % 100 ? ' and ' + below100(n % 100) : ''));
const digits = (s) => [...String(s)].filter((c) => c >= '0' && c <= '9').map((c) => ONES[+c]).join(' ');

/** 1204 → "one thousand two hundred and four" (British "and"). Takes a string of digits; very long ones are read digit by digit. */
function cardinal(v) {
  const s = String(v).replace(/^0+(?=\d)/, '');
  if (s.length > 18) return digits(s);
  const groups = []; for (let i = s.length; i > 0; i -= 3) groups.push(Number(s.slice(Math.max(0, i - 3), i)));
  if (groups.length === 1) return below1000(groups[0]);
  const parts = [];
  for (let i = groups.length - 1; i >= 0; i--) if (groups[i]) parts.push({ i, words: below1000(groups[i]) + BIG[i], n: groups[i] });
  return parts.map((p, k) => (k === 0 ? '' : p.i === 0 && p.n < 100 ? ' and ' : ' ') + p.words).join('') || 'zero';
}
const ORD = { one: 'first', two: 'second', three: 'third', five: 'fifth', eight: 'eighth', nine: 'ninth', twelve: 'twelfth' };
function ordinal(v) {
  return cardinal(v).replace(/[a-z]+$/, (w) => ORD[w] || (w.endsWith('y') ? w.slice(0, -1) + 'ieth' : w + 'th'));
}
/** 1999 → "nineteen ninety-nine", 2005 → "two thousand and five", 2026 → "twenty twenty-six". */
function year(v) {
  const n = Number(v), hi = Math.floor(n / 100), lo = n % 100;
  if (n >= 2000 && n < 2010) return cardinal(n);
  if (lo === 0) return hi % 10 === 0 ? cardinal(n) : below100(hi) + ' hundred';
  return below100(hi) + ' ' + (lo < 10 ? 'oh ' + ONES[lo] : below100(lo));
}
/** "1,204.50" → words; the part after the point is read digit by digit, as people do. */
function number(s) {
  const t = String(s).replace(/,/g, ''); const [whole, frac] = t.split('.');
  return (whole ? cardinal(whole) : 'zero') + (frac ? ' point ' + digits(frac) : '');
}

const MONEY = { '$': ['dollar', 'cent'], '£': ['pound', 'penny', 'pence'], '€': ['euro', 'cent'], '₦': ['naira', 'kobo', 'kobo', 'naira'], '¥': ['yen', '', '', 'yen'], '₹': ['rupee', 'paisa', 'paise'],
  USD: ['dollar', 'cent'], GBP: ['pound', 'penny', 'pence'], EUR: ['euro', 'cent'], NGN: ['naira', 'kobo', 'kobo', 'naira'], JPY: ['yen', '', '', 'yen'], INR: ['rupee', 'paisa', 'paise'],
  USDT: ['Tether', '', '', 'Tether'], CAD: ['Canadian dollar', 'cent'], AUD: ['Australian dollar', 'cent'] };
const SCALE = { k: 'thousand', m: 'million', mn: 'million', b: 'billion', bn: 'billion', t: 'trillion', tn: 'trillion', thousand: 'thousand', million: 'million', billion: 'billion', trillion: 'trillion' };
function money(sign, amount, scale, unit) {
  const u = MONEY[unit]; const many = u[3] || u[0] + 's'; const minus = sign ? 'minus ' : '';
  if (scale) return `${minus}${number(amount)} ${SCALE[scale.toLowerCase()]} ${many}`;
  const [whole, frac = ''] = amount.replace(/,/g, '').split('.');
  if (frac.length > 2 || (frac && !u[1])) return `${minus}${number(amount)} ${many}`;   // a price like $0.00042
  const cents = frac ? Number(frac.padEnd(2, '0')) : 0; const n = Number(whole || 0);
  const major = `${cardinal(whole || '0')} ${n === 1 ? u[0] : many}`, minor = cents ? `${cardinal(String(cents))} ${cents === 1 ? u[1] : u[2] || u[1] + 's'}` : '';
  if (!minor) return minus + major;
  return minus + (n === 0 ? minor : `${major} and ${minor}`);
}

const MONTHS = ['January', 'February', 'March', 'April', 'May', 'June', 'July', 'August', 'September', 'October', 'November', 'December'];
const MON = '(Jan(?:uary)?|Feb(?:ruary)?|Mar(?:ch)?|Apr(?:il)?|May|June?|July?|Aug(?:ust)?|Sept?(?:ember)?|Oct(?:ober)?|Nov(?:ember)?|Dec(?:ember)?)';
const monthName = (m) => MONTHS.find((x) => x.slice(0, 3).toLowerCase() === m.slice(0, 3).toLowerCase());
const date = (d, m, y) => `the ${ordinal(d)} of ${MONTHS[m - 1]}${y ? ' ' + year(y) : ''}`;

function clock(h, m, half) {
  const H = Number(h), M = Number(m || 0); const end = half ? ' ' + half[0].toLowerCase() + ' m' : '';
  if (H > 24 || M > 59) return null;
  if (M === 0) return half ? below100(H) + end : H === 0 || H === 24 ? 'midnight' : H > 12 ? below100(H) + ' hundred' : below100(H) + " o'clock";
  return (H === 0 ? 'zero' : below100(H)) + ' ' + (M < 10 ? 'oh ' + ONES[M] : below100(M)) + end;
}

const UNITS = { km: 'kilometre', m: 'metre', cm: 'centimetre', mm: 'millimetre', kg: 'kilogram', g: 'gram', mg: 'milligram', lb: 'pound', lbs: 'pound', ml: 'millilitre', l: 'litre', kb: 'kilobyte', mb: 'megabyte',
  gb: 'gigabyte', tb: 'terabyte', ms: 'millisecond', s: 'second', sec: 'second', secs: 'second', min: 'minute', mins: 'minute', h: 'hour', hr: 'hour', hrs: 'hour', w: 'watt', kw: 'kilowatt', kwh: 'kilowatt hour', hz: 'hertz', khz: 'kilohertz',
  mhz: 'megahertz', ghz: 'gigahertz', ft: 'foot', mi: 'mile', mph: 'mile per hour', 'km/h': 'kilometre per hour', kmh: 'kilometre per hour', mbps: 'megabit per second' };
const PLURAL = { hertz: 'hertz', kilohertz: 'kilohertz', megahertz: 'megahertz', gigahertz: 'gigahertz', foot: 'feet', 'mile per hour': 'miles per hour', 'kilometre per hour': 'kilometres per hour', 'megabit per second': 'megabits per second' };
const unit = (u, one) => { const w = UNITS[u.toLowerCase()]; return one ? w : PLURAL[w] || w + 's'; };
const ABBR = [[/\bDr\.(?=\s)/g, 'Doctor'], [/\bMr\.?(?=\s)/g, 'Mister'], [/\bMrs\.?(?=\s)/g, 'Missus'], [/\bMs\.(?=\s)/g, 'Miz'], [/\bProf\.(?=\s)/g, 'Professor'], [/\be\.g\.,?/gi, 'for example,'], [/\bi\.e\.,?/gi, 'that is,'],
  [/\betc\.?(?=\s*$)/g, 'et cetera.'], [/\betc\./g, 'et cetera'], [/\bvs\.?(?=\s)/gi, 'versus'], [/\bapprox\.(?=\s)/gi, 'about'], [/\bNo\.\s?(?=\d)/g, 'number '], [/\ba\.m\.(?=\s*$)/gi, 'am.'], [/\bp\.m\.(?=\s*$)/gi, 'pm.'], [/\ba\.m\./gi, 'am'], [/\bp\.m\./gi, 'pm']];

/** The whole job: written text in, words and punctuation out. */
function toWords(text) {
  let t = ' ' + String(text || '').replace(/[½¼¾⅓⅔]/g, (c) => ' ' + c.normalize('NFKC')).normalize('NFKC').replace(/[\u2018\u2019\u02BC]/g, "'").replace(/[\u201C\u201D]/g, '"').replace(/\u2212/g, '-').replace(/\s+/g, ' ') + ' ';
  // (NFKC writes "½" as 1⁄2 and "…" as three dots)
  t = t.replace(/\.{3,}/g, '…').replace(/\u2044/g, '/');
  t = t.replace(/https?:\/\/(?:www\.)?([^\s/]+)\S*/gi, (_m, host) => ' ' + host.split('.').join(' dot ') + ' ');
  t = t.replace(/\b([\w.+-]+)@([\w-]+(?:\.[\w-]+)+)\b/g, (_m, a, b) => `${a.replace(/[._]/g, ' dot ')} at ${b.split('.').join(' dot ')}`);
  for (const [re, to] of ABBR) t = t.replace(re, to);

  // dates: 2026-12-24, 24/12/2026 (day first, unless only month-first makes sense), 24 Dec 2026, Dec 24
  t = t.replace(/\b(\d{4})-(\d\d)-(\d\d)(?:T(\d\d):(\d\d)(?::\d\d(?:\.\d+)?)?Z?)?\b/g, (m, y, mo, d, h, mi) => (+mo >= 1 && +mo <= 12 && +d >= 1 && +d <= 31 ? date(d, +mo, y) + (h ? ' at ' + clock(h, mi) : '') : m));
  t = t.replace(/\b(\d{1,2})\/(\d{1,2})\/(\d{4})\b/g, (m, a, b, y) => (+b >= 1 && +b <= 12 && +a <= 31 ? date(a, +b, y) : +a >= 1 && +a <= 12 && +b <= 31 ? date(b, +a, y) : m));
  t = t.replace(new RegExp(`\\b(?:the )?(\\d{1,2})(?:st|nd|rd|th)?(?: of)? ${MON}\\b(?:\\.(?=\\s+[a-z\\d]))?(?:,? (\\d{4})\\b)?`, 'g'), (m, d, mo, y) => (+d >= 1 && +d <= 31 ? date(d, MONTHS.indexOf(monthName(mo)) + 1, y) : m));
  t = t.replace(new RegExp(`\\b${MON}\\.? (\\d{1,2})(?:st|nd|rd|th)?\\b(?![:.,]\\d)(?:,? (\\d{4})\\b)?`, 'g'), (m, mo, d, y) => (+d >= 1 && +d <= 31 ? `${monthName(mo)} the ${ordinal(d)}${y ? ', ' + year(y) : ''}` : m));

  t = t.replace(/\b(1[1-9]|20)(\d0)s\b/g, (_m, a, b) => (b === '00' ? below100(+a) + ' hundreds' : below100(+a) + ' ' + (+b === 10 ? 'tens' : below100(+b).replace(/y$/, 'ies'))));
  // money, before anything else can take its digits
  const amt = '(\\d[\\d,]*(?:\\.\\d+)?|\\.\\d+)', scale = '(?:\\s?(k|mn?|bn?|tn?|thousand|million|billion|trillion)\\b)?';
  t = t.replace(new RegExp(`(-?)([$£€₦¥₹])(-?)\\s?${amt}${scale}`, 'gi'), (_m, s1, c, s2, a, sc) => ' ' + money(s1 || s2, a.replace(/,$/, ''), sc, c) + (a.endsWith(',') ? ',' : ''));
  t = t.replace(new RegExp(`\\b(USDT|USD|GBP|EUR|NGN|JPY|INR|CAD|AUD)\\s?(-?)${amt}${scale}`, 'g'), (_m, c, s, a, sc) => money(s, a.replace(/,$/, ''), sc, c) + (a.endsWith(',') ? ',' : ''));
  t = t.replace(new RegExp(`(?<![\\w.])(-?)${amt}${scale}\\s?(USDT|USD|GBP|EUR|NGN|JPY|INR|CAD|AUD)\\b`, 'g'), (_m, s, a, sc, c) => money(s, a, sc, c));

  // times: 7:05, 19:30, 6pm, 9:00-17:00
  t = t.replace(/(\d(?::\d\d)?(?:\s?[ap]m)?)\s?[-–]\s?(\d{1,2}(?::\d\d|\s?[ap]m))/gi, '$1 to $2');
  t = t.replace(/\b(\d{1,2}):(\d\d)(?::\d\d)?(?:\s?([ap]m)\b)?/gi, (m, h, mi, half) => clock(h, mi, half) || m);
  t = t.replace(/\b(\d{1,2})\s?([ap]m)\b/gi, (m, h, half) => (+h >= 1 && +h <= 12 ? clock(h, 0, half) : m));

  // phone numbers and other long strings of digits: one digit at a time, in the groups they were written in
  t = t.replace(/(?<![\w.,])(\+\d{1,3}(?:[ -]?\(?\d{2,5}\)?){2,5}|0\d{2,4}(?:[ -]\d{3,4}){2}|0\d{9,10})(?![\w.]*\d)/g, (m) => (m[0] === '+' ? 'plus ' : '') + m.replace(/^\+/, '').split(/[ ()-]+/).filter(Boolean).map(digits).join(', '));
  // versions: 0.12.5
  t = t.replace(/\bv?(\d+(?:\.\d+){2,})\b/gi, (_m, v) => v.split('.').map((p) => cardinal(p)).join(' point '));
  t = t.replace(/(^|\s)(\d+)\/(\d+)(?=[\s,.;!?])/g, (m, sp, a, b) => { const f = { '1/2': 'a half', '1/4': 'a quarter', '3/4': 'three quarters', '1/3': 'a third', '2/3': 'two thirds' }[a + '/' + b]; return sp + (f || `${cardinal(a)} out of ${cardinal(b)}`); });
  t = t.replace(/\ba half an?\b/g, (m) => m.slice(2));
  t = t.replace(/(\d) (a half|a quarter|three quarters|a third|two thirds)\b/g, '$1 and $2');
  t = t.replace(/(?<![\w.])([+-]?)(\d[\d,]*(?:\.\d+)?)\s?°\s?([CF])?\b/g, (_m, s, n, u) => `${s === '-' ? 'minus ' : ''}${number(n)} degrees${u ? (u === 'C' ? ' Celsius' : ' Fahrenheit') : ''}`);
  // ranges: 5-10, 2024–2026
  t = t.replace(/(?<![\w.-])(\d[\d,.]*)\s?[–-]\s?(\d[\d,.]*%?)(?![\w-])/g, '$1 to $2');
  t = t.replace(/(?<![\w.])([+-]?)(\d[\d,]*(?:\.\d+)?)\s?%/g, (_m, s, n) => `${s === '-' ? 'minus ' : s === '+' ? 'plus ' : ''}${number(n)} percent`);
  t = t.replace(/(?<![\w.])(-?)(\d[\d,]*(?:\.\d+)?)\s?(km\/h|kmh|kwh|khz|mhz|ghz|mbps|mph|km|cm|mm|kg|mg|lbs?|ml|kb|mb|gb|tb|ms|secs?|mins?|hrs?|hz|kw|ft|mi)\b/gi, (_m, s, n, u) => `${s ? 'minus ' : ''}${number(n)} ${unit(u, n === '1')}`);
  t = t.replace(/(?<![\w.])(\d[\d,]*(?:\.\d+)?)(m|g|l|s|h|w)\b/g, (_m, n, u) => `${number(n)} ${unit(u, n === '1')}`);
  t = t.replace(/(?<![\w.])(\d[\d,]*(?:\.\d+)?)\s?(k|bn|x)\b/gi, (_m, n, u) => `${number(n)} ${{ k: 'thousand', bn: 'billion', x: 'times' }[u.toLowerCase()]}`);
  t = t.replace(/\b(\d+)(st|nd|rd|th)\b/gi, (_m, n) => ordinal(n));
  // a year only where the words around it say so; "1500 people" stays a number
  t = t.replace(/\b(in|since|by|until|till|from|to|of|during|before|after|year|late|early|mid|summer|winter|spring|autumn|January|February|March|April|May|June|July|August|September|October|November|December),? (1[1-9]\d\d|20\d\d)\b(?![.,]?\d)(?! (?!and|to|or|the|it|is|was|with|at|on|by|for|when|but|we|you|I|a|as)[a-z]+s\b)/gi, (m, w, y) => m.slice(0, -4) + year(y));
  t = t.replace(/(?<![\w.,])(19\d\d|20\d\d)\b(?![.,]?\d)(?! (?!is|was|has|its|this|yes)[a-z]+s\b)/g, (_m, y) => year(y));
  t = t.replace(/#\s?(\d+)/g, 'number $1');
  // letters stuck to digits: GPT4, 3D, M5
  t = t.replace(/([A-Za-z])-?(\d)/g, '$1 $2').replace(/(\d)([A-Za-z])/g, '$1 $2');
  t = t.replace(/(^|[\s("])-(?=\d)/g, '$1minus ').replace(/(^|[\s("])\+(?=\d)/g, '$1plus ');
  t = t.replace(/(?<![\d.,])0\d+\b(?![.,]\d)/g, (m) => digits(m));   // a code: 007
  t = t.replace(/\d[\d,]*\.\d+|\d[\d,]*\d|\d/g, (m) => number(m));

  // symbols
  t = t.replace(/\s?&\s?/g, ' and ').replace(/\s?(?:→|->|=>)\s?/g, ' to ').replace(/~\s?/g, 'about ').replace(/\s=\s/g, ' equals ').replace(/\s\+\s?/g, ' plus ').replace(/%/g, ' percent').replace(/@/g, ' at ')
    .replace(/\band\/or\b/gi, 'and or').replace(/([a-z])\/([a-z])/gi, '$1 or $2').replace(/\s[-–—]+\s|—|–/g, ' — ').replace(/[*_`#|<>\\^{}[\]=/]/g, ' ');
  t = t.replace(/[^\p{L}\p{M}\s'".,;:!?…—()-]/gu, ' ');   // emoji and anything else that has no sound
  return t.replace(/\s+([.,;:!?…])/g, '$1').replace(/([.,;:!?])\1+/g, '$1').replace(/\s+/g, ' ').trim();
}

/**
 * Pieces to make and play one after another. The first is a short clause, so the voice starts quickly. Each one after is
 * about two and a half times as long as the one before at most, so it's ready before that one has been said (this PC makes
 * speech about four times faster than it plays); later ones are whole sentences up to [rest] characters.
 */
function pieces(text, first = 60, rest = 190) {
  const out = []; let left = String(text || '').trim();
  while (left) {
    const limit = out.length ? Math.min(rest, Math.max(45, Math.round(out[out.length - 1].length * 2.5))) : first;
    if (left.length <= limit && (out.length || left.length < 30)) { out.push(left); break; }
    const w = left.slice(0, limit + 1); let cut = -1;
    // the first piece is the first sentence, or its first clause; later ones are as many whole sentences as fit, else clauses
    const ends = (str) => [...str.matchAll(/[.!?…]["')]*\s/g)].filter((m) => !/(?:^|\s)(?:\p{L}|Dr|Mr|Mrs|Ms|Prof|St|vs|No|approx|e\.g|i\.e|a\.m|p\.m)\.$/iu.test(str.slice(0, m.index + 1))).map((m) => m.index + m[0].length);
    const clauses = (str) => [...str.matchAll(/[,;:—–]\s/g)].map((m) => m.index + m[0].length).filter((n) => n >= 18);
    const s = ends(w), c = clauses(w);
    if (!out.length) cut = s.find((n) => n >= 6) ?? c[0] ?? -1; else cut = s.at(-1) ?? c.at(-1) ?? -1;
    if (cut < 0 && left.length <= limit) { out.push(left); break; }
    // nothing to breathe at: go on to the next place there is, a little further, before cutting between two words
    if (cut < 0) { const far = left.slice(0, Math.max(110, Math.round(limit * 1.3))) + ' '; cut = [...ends(far), ...clauses(far)].sort((a, b) => a - b)[0] ?? -1; if (cut > left.length) cut = left.length; }
    if (cut < 0) { const sp = w.lastIndexOf(' '); cut = sp > 0 ? sp + 1 : limit; }
    out.push(left.slice(0, cut).trim()); left = left.slice(cut).trim();
  }
  return out;
}

module.exports = { toWords, pieces, cardinal, ordinal, year, number };
