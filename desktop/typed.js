// What Atlas itself typed on a website, by field, so that a request in the chat can say it in full before he says yes
// (ONE-S2, S6 to S8). Nothing that is already on the page is ever read for this: only the name of the field Atlas types
// into, and whether that's a field for a password, a card or a code. The phone's half: BrowserRules.Typed.
'use strict';
const FIELD_JS = `function(id,n){
 var e=document.querySelector('[data-atlas-id="'+id+'"]'); if(!e) return 'null';
 function at(k){ return e.getAttribute(k)||''; }
 if(!at('data-atlas-typed')) e.setAttribute('data-atlas-typed',n);
 var l=e.labels&&e.labels[0]?(e.labels[0].innerText||e.labels[0].textContent||''):'';
 l=(at('aria-label')||l||at('placeholder')||at('title')||at('name')).replace(/\\s+/g,' ').trim().slice(0,80);
 var kind=e.tagName=='INPUT'&&(e.type=='password'||/^cc-|one-time-code|password/i.test(at('autocomplete'))||/pass|pwd|card|cvv|cvc|cvn|csc|iban|code|\\bpin\\b|otp|secret|token/i.test([at('name'),e.id,at('placeholder'),l].join(' ')));
 return JSON.stringify({key:at('data-atlas-typed'),label:l||'Text',secret:kind});
}`;
/** [id]: the field's number on the page; [n]: a mark for it, if it has none yet, so that typing there again replaces what was typed before. */
const fieldCall = (id, n) => `(${FIELD_JS})(${JSON.stringify(String(id))},${JSON.stringify(String(n))})`;

const MANY = 60;
const HIDDEN = '(hidden: this is a field for a password, a card or a code)';
const PAY = 'Typed by Atlas, but hidden, because this is a payment page and it could be a card number or a code:';
const REST = "Anything else already on this page isn't shown here. If you're not sure, say no and do it yourself.";
/** Its end tells approvalid.js that this isn't all of it, so a yes doesn't count. */
const LOST = "Atlas typed something on this site that it has no full record of.\n…(not all of it could be read)";

class Typed {
  constructor() { this.rows = []; this.n = 0; this.lost = new Set(); }
  /** [f]: { key, label, secret } from the script. Kept per site until the window closes: a form can go over several pages. */
  put(host, f, text) {
    this.rows = [...this.rows.filter((r) => r.host !== host || r.key !== f.key), { ...f, host, text: String(text) }];
    if (this.rows.length > MANY) this.lost.add(this.rows.shift().host);
  }
  /** What the request says. [next]: { f, text } for what the action itself types. [pay]: money may change hands here, so only the fields' names. */
  sent({ host, page, link = '', next = null, pay = false }) {
    const t = new Typed(); t.rows = this.rows; if (next) t.put(host, next.f, next.text);
    const rows = t.rows.filter((r) => r.host === host && r.text.trim()), out = [`Page: ${page}`];
    if (/^https?:/i.test(link)) out.push(`Link: ${link}`);
    if (rows.length && pay) out.push(PAY, ...rows.map((r) => `- ${r.label}`)); else out.push(...rows.map((r) => `${r.label}: ${r.secret ? HIDDEN : r.text}`));
    out.push(REST); if (this.lost.has(host) || t.lost.has(host)) out.push(LOST);
    return out.join('\n');
  }
}
module.exports = { FIELD_JS, fieldCall, Typed, LOST };
