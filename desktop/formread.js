// What a press in the chat's browser would send from the page, for the request he says yes to (ONE-S2): every filled-in
// field of the form, or the message boxes outside one. Passwords, codes and card numbers never leave the page.
// The phone runs the same script (BotBrowser.FORM_JS); test/formread.test.mjs holds the two to each other.
'use strict';
const FORM_JS = `function(id,focused,typed){
 try{
  function at(x,n){ return (x&&x.getAttribute&&x.getAttribute(n))||''; }
  function one(s){ return String(s||'').replace(/\\s+/g,' ').trim(); }
  function labels(x){ var t=''; try{ if(x.labels) for(var i=0;i<x.labels.length;i++) t+=' '+(x.labels[i].innerText||x.labels[i].textContent||''); }catch(_){} return one(t); }
  function name(x){ return one(at(x,'aria-label')||labels(x)||at(x,'placeholder')||at(x,'title')||at(x,'name')).slice(0,80)||'Text'; }
  function rich(x){ return !!x.isContentEditable||at(x,'contenteditable')=='true'||at(x,'contenteditable')===''&&x.hasAttribute&&x.hasAttribute('contenteditable'); }
  function card(v){ var m=String(v).match(/\\d(?:[ -]?\\d){12,18}/g)||[]; for(var k=0;k<m.length;k++){ var d=m[k].replace(/\\D/g,''),s=0; for(var i=0;i<d.length;i++){ var n=+d[d.length-1-i]; if(i%2){ n*=2; if(n>9) n-=9; } s+=n; } if(s%10==0) return true; } return false; }
  function secret(x,v){ if((x.type||'').toLowerCase()=='password'||/^cc-|one-time-code|password/i.test(at(x,'autocomplete'))) return true;
   return /pass.?word|card.?num|cc-?(num|number|csc|exp)|\\bcvv|\\bcvc|\\bcsc\\b|security.?code|\\biban\\b|\\bpin\\b|\\botp\\b/i.test([at(x,'name'),x.id||'',at(x,'placeholder'),at(x,'aria-label'),labels(x)].join(' '))||card(v); }
  function value(x){ var ty=(x.type||'').toLowerCase(); if(ty=='checkbox'||ty=='radio') return x.checked?'ticked':'';
   if(x.tagName=='SELECT'){ var o=[]; for(var i=0;i<x.options.length;i++) if(x.options[i].selected) o.push(one(x.options[i].text)); return o.join(', '); }
   if(ty=='file'){ var f=[]; for(var j=0;x.files&&j<x.files.length;j++) f.push(x.files[j].name); return f.join(', '); }
   return rich(x)?(x.innerText||x.textContent||''):(x.value||''); }
  var e=focused?document.activeElement:(id?document.querySelector('[data-atlas-id="'+id+'"]'):null);
  if(!e||e.tagName=='IFRAME'||e.tagName=='FRAME') return JSON.stringify({ok:false});
  var form=e.form||(e.closest&&e.closest('form'))||null, all=document.querySelectorAll('input,textarea,select,[contenteditable]'), out=[], mine=false;
  for(var i=0;i<all.length;i++){ var x=all[i], its=x.form||(x.closest&&x.closest('form'))||null; if(its!==form) continue;
   if(x.tagName=='INPUT'&&/^(hidden|submit|button|image|reset)$/i.test(x.type||'')) continue;
   if(!/^(INPUT|TEXTAREA|SELECT)$/.test(x.tagName)&&(!rich(x)||(x.parentElement&&x.parentElement.isContentEditable))) continue;
   var me=typed!==null&&(x===e||(x.contains&&x.contains(e))), v=me?typed:value(x); if(me) mine=true; if(!String(v).trim()) continue;
   var s=secret(x,v); out.push({label:name(x),value:s?'':String(v),secret:s,typed:me}); }
  if(typed!==null&&!mine&&String(typed).trim()){ var t=secret(e,typed); out.push({label:name(e),value:t?'':String(typed),secret:t,typed:true}); }
  var a=e.tagName=='A'?e:(e.closest&&e.closest('a[href]')), href=a&&/^https?:/i.test(a.href||'')?a.href:'';
  return JSON.stringify({ok:true,href:href,fields:out});
 }catch(err){ return JSON.stringify({ok:false}); }
}`;
/** The script as a call. [id]: the element's number on the page; [focused]: the one the keyboard is in; [typed]: what Atlas would type there (null: nothing). */
const formCall = (id, focused, typed) => `(${FORM_JS})(${JSON.stringify(id == null ? null : String(id))},${!!focused},${typed == null ? 'null' : JSON.stringify(String(typed))})`;

/** Said when the page couldn't be read: its end tells approvalid.js that this isn't all of it, so a yes doesn't count. */
const UNREAD = "Atlas couldn't read what is filled in on this page.\n…(not all of it could be read)";
const PAY = 'Filled in, but not shown here, because this is a payment page and it could be a card number or a code:';
const SECRET = "(not shown: it looks like a password, a code or a card number)";
/** What [o] (the script's answer) adds to the request. [pay]: money may change hands here, so no value is shown, only which fields are filled in. */
function sentText(o, pay) {
  if (!o || o.ok !== true || !Array.isArray(o.fields)) return UNREAD;
  const parts = o.href ? [`Address: ${o.href}`] : [];
  if (o.fields.length) parts.push(pay ? [PAY, ...o.fields.map((f) => `- ${f.label}`)].join('\n') : o.fields.map((f) => `${f.label}: ${f.secret ? SECRET : f.value}`).join('\n'));
  return parts.join('\n');
}
module.exports = { FORM_JS, formCall, sentText, UNREAD };
