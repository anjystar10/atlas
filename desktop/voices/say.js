// From written text to the words a person would say: "£3.50 at 7:05" becomes "three pounds fifty at seven oh five".
// The voices only know words, so every number, time, date, sum of money and symbol is spelled out here first.
// Plain logic, no files and no network. The phone follows the same rules (Kotlin); both are tested against the pairs of
// written and said text in tools/voice-say.json, so change that file with this one.
'use strict';
const { strongPauses } = require('./pauses');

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
const SIGNS = '$£€₦¥₹', CODES = 'USDT|USD|GBP|EUR|NGN|JPY|INR|CAD|AUD';
/** An amount as written, with commas gone and a point for decimals: 1.234,56, 1.234.567 and 1 234,56 (Europe), 12,50, 1,234.56. "1.234" alone is a decimal. */
function plainAmount(a) {
  a = a.replace(/ /g, '');
  if (/^\d{1,3}(\.\d{3})+,\d{1,2}$/.test(a) || /^[1-9]\d{0,2}(\.\d{3}){2,}$/.test(a)) return a.replace(/\./g, '').replace(',', '.');
  if (/^\d+,\d{1,2}$/.test(a)) return a.replace(',', '.');
  return a.replace(/,/g, '');
}
const amountWords = (a) => (a.split('.').length > 2 ? a.split('.').map(cardinal).join(' point ') : number(a));
function money(sign, amount, scale, unit) {
  const u = MONEY[unit.toUpperCase()]; const many = u[3] || u[0] + 's'; const before = sign === '-' ? 'minus ' : sign === '+' ? 'plus ' : '';
  if (scale) return `${before}${amountWords(amount)} ${SCALE[scale.toLowerCase()]} ${many}`;
  const [whole, frac = ''] = amount.split('.');
  if (frac.length > 2 || (frac && !u[1]) || amount.split('.').length > 2) return `${before}${amountWords(amount)} ${many}`;   // a price like $0.00042
  const cents = frac ? Number(frac.padEnd(2, '0')) : 0; const n = Number(whole || 0);
  const major = `${cardinal(whole || '0')} ${n === 1 ? u[0] : many}`, minor = cents ? `${cardinal(String(cents))} ${cents === 1 ? u[1] : u[2] || u[1] + 's'}` : '';
  if (!minor) return before + major;
  return before + (n === 0 ? minor : `${major} and ${minor}`);
}
const size = (a, sc) => Number(a) * ({ thousand: 1e3, million: 1e6, billion: 1e9, trillion: 1e12 }[sc ? SCALE[sc.toLowerCase()] : ''] || 1);
const scaleWord = (sc, next) => (sc && (!next || SCALE[sc.toLowerCase()] !== SCALE[next.toLowerCase()]) ? ' ' + SCALE[sc.toLowerCase()] : '');
/** Every sum of money in [t], said whole: single ones, ranges ("to") and subtractions ("minus"). */
function sayMoney(t) {
  t = t.replace(/\bUS\$/g, '$').replace(/\b(?:CA|C)\$/g, 'CAD ').replace(/\b(?:AU|A)\$/g, 'AUD ').replace(/\bN(?=\d{1,3}(?:,\d{3})+\b|\d{3,}\b|\d+(?:\.\d+)?[km]\b)/g, '₦');
  // the code after a sum with its sign says which money it is: $500USD, $20 CAD
  t = t.replace(/([$£€₦])\s?(\d[\d.,]*\d|\d)((?:\s?(?:thousand|million|billion|trillion|mn|bn|tn|[kmbt]))?)\s?(USD|CAD|AUD|GBP|EUR|NGN)\b/gi, (_m, _s, a, sc, code) => `${code.toUpperCase()} ${a}${sc}`);
  // a percentage taken off or added to a sum: $100-5%, $100 + 5%
  t = t.replace(/((?:[$£€₦¥₹]\s?\d[\d.,]*|\d[\d.,]*\s?[$£€₦¥₹])(?:\s?(?:thousand|million|billion|[kmb]))?)(\s?[-+]\s?|–)(?=\d[\d.,]*\s?(?:%|percent\b))/gi, (_m, a, sign) => `${a} ${sign.includes('+') ? 'plus' : 'minus'} `);
  const amt = '(\\d{1,3}(?: \\d{3})+(?:,\\d{1,2})?(?=\\s?[€₦£])|\\d[\\d.,]*\\d|\\d|\\.\\d+)', scale = '(?:\\s?(thousand|million|billion|trillion|mn|bn|tn|[kmbt])(?![A-Za-z]))?';
  const pre = `([+-]?)(?:([${SIGNS}])|\\b(${CODES}) ?)([+-]?)\\s?${amt}${scale}`, post = `([+-]?)${amt}${scale}\\s?(?:([${SIGNS}])(?!\\s?\\d)|(${CODES})\\b)`;   // 6 groups, 5 groups
  const one = `(?:${pre}|${post})`, none = Array(6);
  const read = (g) => (g[4] !== undefined ? { cur: g[1] || g[2], sign: g[0] || g[3], a: plainAmount(g[4]), sc: g[5] } : { cur: g[9] || g[10], sign: g[6], a: plainAmount(g[7]), sc: g[8] });
  const said = (m) => money(m.sign, m.a, m.sc, m.cur), worth = (m) => size(m.a, m.sc) * (m.sign === '-' ? -1 : 1);
  const every = (re, fn) => { t = t.replace(new RegExp(re, 'gi'), fn); }, not = '(?<![\\w.,])', dash = '(\\s?[-–]\\s?|—)';
  const plain = `([+-]?)${amt}${scale}`, end = `(?![\\d%:]|\\s?percent|[-–]\\d|[.,]\\d)`;   // a number with no money sign: 3 groups
  const bareSide = (g) => ({ cur: null, sign: g[0], a: plainAmount(g[1]), sc: g[2] });
  /**
   * Two amounts with a dash between them, at least one of them money. Before an "=" it's "minus". Close together it's "to".
   * With spaces it's "to" if it can be a range, else the end of a thought (left as a pause: "$64,000 – 3 left"), or, for a
   * hyphen between two sums that go down, "minus". "$60-62k" and "$1.5 – 2 million" share the second one's scale.
   */
  const pair = (x, d, y, whole, after) => {
    const shared = y.sc && !x.sc && Number(x.a) > 0 && Number(x.a) < Number(y.a); if (shared) x = { ...x, sc: y.sc };
    const both = x.cur && y.cur, a = worth(x), b = worth(y), spaced = /\s/.test(d), more = /^\s(?:more|left|extra|up|down|off|short|each|to go|remaining)\b/i.test(after); let word = ' to ';
    if (/^\s?=/.test(after)) word = ' minus ';
    else if (spaced && both) { if (b < a) { if (more) return whole; if (d.includes('-')) word = ' minus '; } }
    else if (spaced && !(b > a && b <= a * (x.cur ? 100 : 10)) && !(a < 0 && b > a)) return whole;
    if (both) return ` ${said(x)}${word}${said(y)}`;
    const cur = x.cur || y.cur, cents = (m) => /\.\d\d$/.test(m.a) && !x.sc && !y.sc && MONEY[cur.toUpperCase()][1];
    if (word === ' minus ' || cents(x) || cents(y)) return ` ${said({ ...x, cur })}${word}${said({ ...y, cur })}`;
    const sign = (m) => (m.sign === '-' ? 'minus ' : m.sign === '+' ? 'plus ' : '');
    return ` ${sign(x)}${amountWords(x.a)}${scaleWord(x.sc, y.sc)} to ${said({ ...y, cur })}`;
  };
  every(`${not}${one}${dash}(?:${one}|${plain}${end})`, (...m) => { const w = m.at(-1), at = m.at(-2), y = m.slice(13, 24).some((g) => g !== undefined) ? read(m.slice(13, 24)) : bareSide(m.slice(24, 27)); return pair(read(m.slice(1, 12)), m[12], y, m[0], w.slice(at + m[0].length)); });
  every(`${not}${plain}${dash}${one}`, (...m) => pair(bareSide(m.slice(1, 4)), m[4], read(m.slice(5, 16)), m[0], m.at(-1).slice(m.at(-2) + m[0].length)));
  every(`(?<=[A-Za-z)])-(?=[${SIGNS}])`, ', ');   // a hyphen that belongs to the word before it is no minus: "Rent-$500"
  every(pre, (...m) => ' ' + said(read(m.slice(1, 7))));
  every(`${not}${post}`, (...m) => ' ' + said(read([...none, ...m.slice(1, 6)])));
  return t.replace(/\b(dollars?|pounds?|euros?|naira|yen|rupees?) (?:\1|USD|GBP|EUR|NGN)\b/gi, '$1');   // "₦5,000 naira"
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
  mhz: 'megahertz', ghz: 'gigahertz', ft: 'foot', mi: 'mile', mph: 'mile per hour', 'km/h': 'kilometre per hour', kmh: 'kilometre per hour', mbps: 'megabit per second', bps: 'basis point' };
const PLURAL = { hertz: 'hertz', kilohertz: 'kilohertz', megahertz: 'megahertz', gigahertz: 'gigahertz', foot: 'feet', 'mile per hour': 'miles per hour', 'kilometre per hour': 'kilometres per hour', 'megabit per second': 'megabits per second' };
const unit = (u, one) => { const w = UNITS[u.toLowerCase()]; return one ? w : PLURAL[w] || w + 's'; };
const ABBR = [[/\bDr\.(?=\s)/g, 'Doctor'], [/\bMr\.?(?=\s)/g, 'Mister'], [/\bMrs\.?(?=\s)/g, 'Missus'], [/\bMs\.(?=\s)/g, 'Miz'], [/\bProf\.(?=\s)/g, 'Professor'], [/\be\.g\.,?/gi, 'for example,'], [/\bi\.e\.,?/gi, 'that is,'],
  [/\betc\.?(?=\s*$)/g, 'et cetera.'], [/\betc\./g, 'et cetera'], [/\bvs\.?(?=\s)/gi, 'versus'], [/\bapprox\.(?=\s)/gi, 'about'], [/\bNo\.\s?(?=\d)/g, 'number '], [/\ba\.m\.(?=\s*$)/gi, 'am.'], [/\bp\.m\.(?=\s*$)/gi, 'pm.'], [/\ba\.m\./gi, 'am'], [/\bp\.m\./gi, 'pm']];

/** The whole job: written text in, words and punctuation out. */
function toWords(text) {
  let t = ' ' + String(text || '').replace(/[½¼¾⅓⅔]/g, (c) => ' ' + c.normalize('NFKC')).normalize('NFKC').replace(/[\u2018\u2019\u02BC]/g, "'").replace(/[\u201C\u201D]/g, '"').replace(/\u2212/g, '-').replace(/\u2012/g, '–').replace(/\s+/g, ' ') + ' ';
  // (NFKC writes "½" as 1⁄2 and "…" as three dots)
  t = t.replace(/\.{3,}/g, '…').replace(/\u2044/g, '/');
  t = t.replace(/https?:\/\/(?:www\.)?([^\s/]+)\S*/gi, (_m, host) => ' ' + host.split('.').join(' dot ') + ' ');
  t = t.replace(/\b([\w.+-]+)@([\w-]+(?:\.[\w-]+)+)\b/g, (_m, a, b) => `${a.replace(/[._]/g, ' dot ')} at ${b.split('.').join(' dot ')}`);
  t = t.replace(/(\d) ?percent\b/gi, '$1%');   // (plainSpoken has already written some out)
  for (const [re, to] of ABBR) t = t.replace(re, to);

  // signs that carry the meaning, before anything drops them. ">" after the name of a menu is a path (Me > Voice); anywhere else it's a condition (Price > Target).
  t = t.replace(/<\/?(?:b|i|u|em|strong|br|p|span|div|a|code|li|ul|ol)(?:\s[^<>]*)?\/?>/gi, ' ').replace(/\s?(?:→|⇒|-+>|=>(?=\s))\s?/g, ' to ').replace(/\s?(?:←|<--+)\s?/g, ' from ');
  t = t.replace(/\s?(?:\+\/-|±)\s?/g, ' plus or minus ').replace(/\s?(?:<=|≤|⩽|≦)\s?/g, ' at most ').replace(/\s?(?:>=|≥|⩾|≧)\s?/g, ' at least ').replace(/\s?(?:!=|≠)\s?/g, ' not equal to ').replace(/\s?={2,3}\s?/g, ' equals ')
    .replace(/\s?(?:>>|≫)\s?/g, ' much more than ').replace(/\s?(?:<<|≪)\s?/g, ' much less than ').replace(/\s?<\s?/g, ' less than ').replace(/\b(?:Me|Settings|Menu|Start Menu|File|Edit|Tools|Preferences|Control Panel)(?:\s>\s[A-Z][\w']*(?:\s(?=[A-Z][\w']*\s>)[A-Z][\w']*)*)+/g, (m) => m.replace(/\s>\s/g, ', ')).replace(/\s?>\s?/g, ' more than ').replace(/\s?[≈≅∼]\s?/g, ' about ')
    .replace(/×/g, ' times ').replace(/÷/g, ' divided by ');
  t = t.replace(/(?<=[\w%)])\s?\/\s?([+-])(?=\s?[$£€₦¥₹]?\s?\.?\d)/g, (_m, s) => (s === '-' ? ', minus ' : ', plus '));   // +5%/-3%
  t = t.replace(/(?<=[\dkKmMbB%])\+(?=\s|[.,;:!?)]|$)/g, ' plus').replace(/\b([A-F])\+(?=\s|[.,;:!?)]|$)/g, '$1 plus');   // 18+, 5+ people, A+
  t = t.replace(/(?<=[\d%)])\+(?=[$£€₦¥₹]?\.?\d)/g, ' plus ').replace(/(?<=\d)\s?\*\s?(?=[$£€₦¥₹]?\.?\d)/g, ' times ');
  t = t.replace(/[αβγδλμπσΩω](?!\p{L})/gu, (c) => ({ α: 'alpha', β: 'beta', γ: 'gamma', δ: 'delta', λ: 'lambda', μ: 'mu', π: 'pi', σ: 'sigma', Ω: 'omega', ω: 'omega' })[c]);
  t = t.replace(/\b24\/7\b/g, 'twenty-four seven');
  // dates: 2026-12-24, 24/12/2026 (day first, unless only month-first makes sense), 24 Dec 2026, Dec 24
  t = t.replace(/\b(\d{4})-(\d\d)-(\d\d)(?:T(\d\d):(\d\d)(?::\d\d(?:\.\d+)?)?Z?)?\b/g, (m, y, mo, d, h, mi) => (+mo >= 1 && +mo <= 12 && +d >= 1 && +d <= 31 ? date(d, +mo, y) + (h ? ' at ' + clock(h, mi) : '') : m));
  t = t.replace(/\b(\d{1,2})([/.-])(\d{1,2})\2(\d{4})\b/g, (m, a, _s, b, y) => (+b >= 1 && +b <= 12 && +a >= 1 && +a <= 31 ? date(a, +b, y) : +a >= 1 && +a <= 12 && +b <= 31 ? date(b, +a, y) : m));
  t = t.replace(new RegExp(`\\b(\\d{1,2})(?:st|nd|rd|th)?\\s?[-–]\\s?(\\d{1,2})(?:st|nd|rd|th)? ${MON}\\b(?:,? (\\d{4})\\b)?`, 'g'), (m, a, b, mo, y) => (+a >= 1 && +b <= 31 && +a < +b ? `the ${ordinal(a)} to the ${ordinal(b)} of ${monthName(mo)}${y ? ' ' + year(y) : ''}` : m));
  t = t.replace(new RegExp(`\\b${MON}\\.? (\\d{1,2})(?:st|nd|rd|th)?\\s?[-–]\\s?(\\d{1,2})(?:st|nd|rd|th)?\\b(?![:.,]\\d)(?:,? (\\d{4})\\b)?`, 'g'), (m, mo, a, b, y) => (+a >= 1 && +b <= 31 && +a < +b ? `${monthName(mo)} the ${ordinal(a)} to the ${ordinal(b)}${y ? ', ' + year(y) : ''}` : m));
  t = t.replace(new RegExp(`\\b(?:the )?(\\d{1,2})(?:st|nd|rd|th)?(?: of)? ${MON}\\b(?:\\.(?=\\s+[a-z\\d]))?(?:,? (\\d{4})\\b)?`, 'g'), (m, d, mo, y) => (+d >= 1 && +d <= 31 ? date(d, MONTHS.indexOf(monthName(mo)) + 1, y) : m));
  t = t.replace(new RegExp(`\\b${MON}\\.? (\\d{1,2})(?:st|nd|rd|th)?\\b(?![:.,]\\d)(?:,? (\\d{4})\\b)?`, 'g'), (m, mo, d, y) => (+d >= 1 && +d <= 31 ? `${monthName(mo)} the ${ordinal(d)}${y ? ', ' + year(y) : ''}` : m));

  t = t.replace(/\b(1[1-9]|20)(\d0)s\b/g, (_m, a, b) => (b === '00' ? below100(+a) + ' hundreds' : below100(+a) + ' ' + (+b === 10 ? 'tens' : below100(+b).replace(/y$/, 'ies'))));
  t = sayMoney(t);   // before anything else can take its digits

  // phone numbers: one digit at a time, in the groups they were written in
  const phone = (m) => (m[0] === '+' ? 'plus ' : '') + m.replace(/^\+/, '').split(/[ ().-]+/).filter(Boolean).map(digits).join(', ');
  t = t.replace(/(?<![\w.,])(?:\+\d{1,3}(?:[ .-]?\(?\d{2,5}\)?){2,5}|(?:1[ -])?\(\d{3}\) ?\d{3}[ .-]\d{4}|(?:1-)?\d{3}-\d{3}-\d{4}|0\d{2,4}(?:[ -]\d{3,4}){2}|0\d{9,10})(?!\w*\d)/g, phone);
  t = t.replace(/\b(call|phone|ring|dial|text|number is|tel:?) (\d{3}-\d{4})\b/gi, (_m, w, n) => `${w} ${phone(n)}`);
  t = t.replace(/(?<=[a-z\d€$£₦%)] ?)\/ ?(day|week|month|mo|year|yr|hour|hr|person|share|coin|night|kg|lb|litre|mile|unit)\b/gi, (_m, w) => ` per ${{ mo: 'month', yr: 'year', hr: 'hour', kg: 'kilogram', lb: 'pound' }[w.toLowerCase()] || w}`);
  // times: 7:05, 19:30, 6pm, 7.30pm, 9:00-17:00, and lengths of time: 1:30:45, 2h 15m, 5m ago
  t = t.replace(/(?<![\w.,+] ?)[1-9]\d{0,2}(?:(?: \d{3})* 000\b|(?: \d{3})+(?= (?:naira|dollars|euros|pounds|yen|rupees)\b))(?! ?\d)/g, (m) => cardinal(m.replace(/ /g, '')));   // 1 000 000
  const some = (n, w) => `${cardinal(n)} ${w}${Number(n) === 1 ? '' : 's'}`;
  t = t.replace(/\b(\d{1,2})\.([0-5]\d)(?=\s?[ap]m\b)/gi, '$1:$2');
  t = t.replace(/\b(\d{1,2}):([0-5]\d):([0-5]\d)(?:\s?([ap]m)\b)?/gi, (m, h, mi, sec, half) => { const c = clock(h, mi, null); return c ? `${c}${+sec ? ` and ${some(sec, 'second')}` : ''}${half ? ` ${half[0].toLowerCase()} m` : ''}` : m; });
  t = t.replace(/\b(\d+)\s?h(?:rs?)?\s?(\d+)\s?m(?:ins?)?(?:\s?(\d+)\s?s(?:ecs?)?)?\b/gi, (_m, h, mi, sec) => `${some(h, 'hour')}${sec ? ',' : ' and'} ${some(mi, 'minute')}${sec ? ` and ${some(sec, 'second')}` : ''}`);
  t = t.replace(/\b(\d+)\s?m\s?(\d+)\s?s\b/g, (_m, mi, sec) => `${some(mi, 'minute')} and ${some(sec, 'second')}`);
  t = t.replace(/\b(\d+)([mhd]) (chart|candle|timer|timeframe|call|meeting|walk|drive)(s?)\b/g, (_m, n, u, w, z) => `${cardinal(n)} ${{ m: 'minute', h: 'hour', d: 'day' }[u]} ${w}${z}`);
  t = t.replace(/\b(\d+(?:\.\d+)?)m(?= (?:users|people|views|followers|downloads|shares|tokens|coins|customers|subscribers|streams|visitors|naira|dollars|euros|pounds)\b)/g, (_m, n) => `${number(n)} million`);
  t = t.replace(/\b(\d+)([md])(?= (?:ago|left|later|remaining|away|more|late|early)\b)/g, (_m, n, u) => some(n, u === 'm' ? 'minute' : 'day'));
  t = t.replace(/\b(in|every|within|after|for|last|next) (\d+)m\b(?! (?:deep|high|tall|long|wide|of|from))/gi, (_m, w, n) => `${w} ${some(n, 'minute')}`);
  t = t.replace(/(\d(?::\d\d)?(?:\s?[ap]m)?)\s?[-–]\s?(\d{1,2}(?::\d\d|\s?[ap]m))/gi, '$1 to $2');
  t = t.replace(/\b(\d{1,2}):(\d\d)(?::\d\d)?(?:\s?([ap]m)\b)?/gi, (m, h, mi, half) => clock(h, mi, half) || m);
  t = t.replace(/\b(\d{1,2})\s?([ap]m)\b/gi, (m, h, half) => (+h >= 1 && +h <= 12 ? clock(h, 0, half) : m));

  t = t.replace(/(?<![\w.,])(?:\d{1,3}(?:\.\d{3})+,\d{1,2}|[1-9]\d{0,2}(?:\.\d{3}){2,})\b/g, (m) => number(plainAmount(m)));   // 1.234,56 and 1.000.000
  // versions: 0.12.5
  t = t.replace(/\bv?(\d+(?:\.\d+){2,})\b/gi, (_m, v) => v.split('.').map((p) => cardinal(p)).join(' point '));
  t = t.replace(/(^|\s)(\d+)\/(\d+)(?=[\s,.;!?])/g, (m, sp, a, b) => { const f = { '1/2': 'a half', '1/4': 'a quarter', '3/4': 'three quarters', '1/3': 'a third', '2/3': 'two thirds' }[a + '/' + b]; return sp + (f || `${cardinal(a)} out of ${cardinal(b)}`); });
  t = t.replace(/\ba half an?\b/g, (m) => m.slice(2));
  t = t.replace(/(\d) (a half|a quarter|three quarters|a third|two thirds)\b/g, '$1 and $2');
  t = t.replace(/(?<![\w.])([+-]?)(\d[\d,]*(?:\.\d+)?)\s?°\s?([CF])?\b/g, (_m, s, n, u) => `${s === '-' ? 'minus ' : ''}${number(n)} degrees${u ? (u === 'C' ? ' Celsius' : ' Fahrenheit') : ''}`);
  // ranges: 5-10, 2024–2026; and what's taken away: 5% - 3% = 2%
  t = t.replace(/(\d\s?%?)\s?[–-]\s?(?=\d[\d,.]*\s?%?\s?=)/g, '$1 minus ');
  const SC = '(?:\\s?(k|thousand|million|billion|trillion|mn|bn|tn)(?![A-Za-z]))', times = (n, sc) => size(plainAmount(n), sc);
  t = t.replace(new RegExp(`(?<![\\w.-])(\\d[\\d,.]*)${SC}?(\\s?)[–-]\\s?(\\d(?:[\\d,.]*\\d)?)${SC}`, 'gi'), (m, a, sa, sp, b, sb) => { const both = sa || (Number(plainAmount(a)) < Number(plainAmount(b)) ? sb : ''); return sp && times(b, sb) <= times(a, both) ? m : `${a}${scaleWord(sa, sb)} to ${b} ${SCALE[sb.toLowerCase()]}`; });
  t = t.replace(new RegExp(`(\\d\\s?(${Object.keys(UNITS).map((u) => u.replace('/', '\\/')).join('|')}))\\s?[–-]\\s?(?=\\d[\\d,.]*\\s?\\2\\b)`, 'gi'), '$1 to ');
  t = t.replace(/(?<![\w.-])(\d[\d,.]*(?:\s?%)?)(\s?)[–-]\s?(\d[\d,.]*%?)(?!\w*[A-Za-z]-|-\d)/g, (m, a, sp, b) => { const n = (x) => parseFloat(x.replace(/,/g, '')); return sp && n(b) <= n(a) ? `${a} — ${b}` : `${a} to ${b}`; });   // ("Sold 5 – 3 left" is no range)
  t = t.replace(/(?<![\w.])([+-]?)(\d[\d,]*(?:\.\d+)?)\s?%/g, (_m, s, n) => `${s === '-' ? 'minus ' : s === '+' ? 'plus ' : ''}${number(n)} percent`);
  t = t.replace(/(?<![\w.])(-?)(\d[\d,]*(?:\.\d+)?)\s?(km\/h|kmh|kwh|khz|mhz|ghz|mbps|bps|mph|km|cm|mm|kg|mg|lbs?|ml|kb|mb|gb|tb|ms|secs?|mins?|hrs?|hz|kw|ft|mi)\b/gi, (_m, s, n, u) => `${s ? 'minus ' : ''}${number(n)} ${unit(u, n === '1')}`);
  t = t.replace(/(?<![\w.])(\d[\d,]*(?:\.\d+)?)(m|g|l|s|h|w)\b/g, (_m, n, u) => `${number(n)} ${unit(u, n === '1')}`);
  t = t.replace(/(?<![\w.])(\d[\d,]*(?:\.\d+)?)M\b/g, (_m, n) => `${number(n)} million`);
  t = t.replace(/(?<![\w.])(\d[\d,]*(?:\.\d+)?)\s?(k|bn|x)\b/gi, (_m, n, u) => `${number(n)} ${{ k: 'thousand', bn: 'billion', x: 'times' }[u.toLowerCase()]}`);
  t = t.replace(/\b(\d+)(st|nd|rd|th)\b/gi, (_m, n) => ordinal(n));
  // a year only where the words around it say so; "1500 people" stays a number
  t = t.replace(/\b(in|since|by|until|till|from|to|of|during|before|after|year|late|early|mid|summer|winter|spring|autumn|January|February|March|April|May|June|July|August|September|October|November|December),? (1[1-9]\d\d|20\d\d)\b(?![.,]?\d)(?! (?!and|to|or|the|it|is|was|with|at|on|by|for|when|but|we|you|I|a|as)[a-z]+s\b)/gi, (m, w, y) => m.slice(0, -4) + year(y));
  t = t.replace(/(?<![\w.,])(19\d\d|20\d\d)\b(?![.,]?\d)(?! (?!is|was|has|its|this|yes)[a-z]+s\b)/g, (_m, y) => year(y));
  t = t.replace(/(?<![\w:])(\d+):(\d)(?![\d:])/g, '$1 to $2');   // a ratio: 1:2
  t = t.replace(/#\s?(\d+)/g, 'number $1');
  // letters stuck to digits: GPT4, 3D, M5
  t = t.replace(/([A-Za-z])-?(\d)/g, '$1 $2').replace(/(\d)([A-Za-z])/g, '$1 $2');
  t = t.replace(/(^|[\s("])-(?=\d)/g, '$1minus ').replace(/(^|[\s("])\+(?=\d)/g, '$1plus ');
  t = t.replace(/(?<![\d.,])0\d+\b(?![.,]\d)/g, (m) => digits(m));   // a code: 007
  t = t.replace(/\d[\d,]*\.\d+|\d[\d,]*\d|\d/g, (m) => number(m));

  // symbols
  t = t.replace(/\s?&\s?/g, ' and ').replace(/~\s?/g, 'about ').replace(/\s?=\s?/g, ' equals ').replace(/\s\+\s?/g, ' plus ').replace(/%/g, ' percent').replace(/@/g, ' at ')
    .replace(/\band\/or\b/gi, 'and or').replace(/\s\/\s/g, ', ').replace(/([A-Z]{2,})\/([A-Z]{2,})\b/g, '$1 $2').replace(/([a-z])\/([a-z])/gi, '$1 or $2').replace(/\s[-–—]+\s|—|–/g, ' — ').replace(/[*_`#|<>\\^{}[\]=/]/g, ' ');
  t = t.replace(/[^\p{L}\p{M}\s'".,;:!?…—()-]/gu, ' ');   // emoji and anything else that has no sound
  return t.replace(/\s+([.,;:!?…])/g, '$1').replace(/([.,;:!?])\1+/g, '$1').replace(/\s+/g, ' ').trim();
}

/**
 * [text], still as written, in pieces to make and play one after another; each is turned into words on its own (toWords), or
 * handed as it is to another voice if this one can't go on. The first is a short clause, so the voice starts quickly. Each
 * one after is about two and a half times as long as the one before at most, so it's ready before that one has been said
 * (this PC makes speech about four times faster than it plays), up to [rest] spoken characters. A cut is only made where it
 * changes nothing: never inside a sum, a time, a date or "Dr. Bello".
 */
const bare = (t) => toWords(t).replace(/[^\p{L}\p{M}' -]/gu, '').replace(/\s+/g, ' ').trim();
function safeCut(text, n) {
  let a = text.slice(Math.max(0, n - 80), n), b = text.slice(n, n + 80);
  if (n > 80) a = a.slice(a.indexOf(' ') + 1); if (n + 80 < text.length) b = b.replace(/\s\S*$/, '');
  return `${bare(a)} ${bare(b)}`.trim() === bare(a + b);
}
/**
 * The most in one piece, in spoken characters (the model takes 508 sounds, about one a character; a whole question may come
 * nearer to that than anything else, since half of one has the wrong tune); and from here a first sentence is long: it may
 * be cut where a speaker would stop.
 */
const MOST = 300, MOST_ASKED = 400, LONG_SENTENCE = 100;
function* cut(text, first = 60, rest = 160) {
  // a piece ends where a sentence does; one longer than the voice can take in is cut where a speaker would stop (pauses.js)
  const out = [], push = (p) => { out.push(p); return p; }; let left = String(text || '').replace(/\s+/g, ' ').trim(), before = 0;
  while (left) {
    const limit = out.length ? Math.min(rest, Math.max(45, Math.round(before * 2.5))) : first, far = Math.max(110, limit * 1.3);
    const view = left.slice(0, 480), spoken = (n) => toWords(left.slice(0, n)).length;
    // places to breathe: after a sentence (also in scripts that put no space there), else after a clause
    const ends = [...view.matchAll(/[.!?…]["')\]]*\s|[。！？؟۔।]\s?/g)].filter((m) => !/(?:^|\s)(?:\p{L}|Dr|Mr|Mrs|Ms|Prof|St|vs|No|approx|e\.g|i\.e|a\.m|p\.m)\.$/iu.test(view.slice(0, m.index + 1))).map((m) => m.index + m[0].length);
    const upTo = ends.find((n) => n > 60) || view.length, strong = strongPauses(view.slice(0, upTo));
    const clauses = [...view.matchAll(/[,;:—–]\s|\s-\s|[、，；：،]\s?/g)].map((m) => m.index + m[0].length).filter((n) => n >= 18);
    const whole = left.length <= 480 ? spoken(left.length) : Infinity;
    if (whole <= limit && (out.length || whole < 30)) { yield push(left); break; }
    const can = (n, most) => n < left.length && spoken(n) <= most && safeCut(left, n), fits = (n) => can(n, limit);
    const stop = ends[0] ?? left.length;
    if (/[?？؟]/.test(left.slice(0, stop)) && spoken(stop) <= MOST_ASKED && spoken(stop) > (out.length ? limit : 0)) { yield push(left.slice(0, stop).trim()); before = spoken(stop); left = left.slice(stop).trim(); continue; }
    // the first: its first whole sentence, with the next one too when that is only an opener ("Sure.") and both are short:
    // this PC makes about 55 characters a second, so a long one after it would keep him waiting for a second or two
    let at = (out.length ? ends.findLast(fits) : ends.find((n) => n >= 6 && can(n, MOST))) ?? -1;
    if (!out.length && at > 0 && at < 25) at = ends.find((n) => n > at && fits(n)) ?? at;
    if (!out.length && (at < 0 ? whole > LONG_SENTENCE : at > LONG_SENTENCE && upTo === at)) at = strong.find((n) => can(n, MOST)) ?? at;
    if (at < 0 && whole <= Math.max(limit, MOST) && (!out.length || !strong.some(fits)) && !ends.some((n) => n < left.length)) { yield push(left); break; }
    if (at < 0) at = strong.findLast(fits) ?? ends.find((n) => can(n, MOST)) ?? strong.findLast((n) => can(n, MOST)) ?? -1;
    if (at < 0 && whole <= MOST) { yield push(left); break; }
    // nothing to breathe at: go on to the next place there is, a little further, before cutting between two words
    if (at < 0) at = [...ends, ...clauses].sort((a, b) => a - b).find((n) => can(n, far)) ?? -1;
    if (at < 0 && whole <= far) { yield push(left); break; }
    if (at < 0) { const gaps = [...view.matchAll(/\s/g)].map((m) => m.index + 1); at = gaps.findLast(fits) ?? gaps.find((n) => n > 40 && safeCut(left, n)) ?? Math.min(limit, left.length); }
    const piece = left.slice(0, at).trim(); before = toWords(piece).length; if (piece) yield push(piece); left = left.slice(at).trim();
  }
}
const pieces = (text, first, rest) => [...cut(text, first, rest)];
/** The same, letting other work in between two pieces: a long text full of sums takes seconds, and the app must stay awake. [stopped]: give up? */
async function piecesGently(text, stopped = () => false) {
  const out = []; for (const p of cut(text)) { out.push(p); await new Promise((r) => setImmediate(r)); if (stopped()) throw new Error('stopped'); }
  return out;
}

module.exports = { toWords, pieces, piecesGently, cardinal, ordinal, year, number };
