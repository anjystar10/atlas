// ---------------------------------------------------------------- small maths
const X=[0,1,2],TAU=Math.PI*2,add=(a,b)=>X.map(i=>a[i]+b[i]),sub=(a,b)=>X.map(i=>a[i]-b[i]),mul=(a,k)=>X.map(i=>a[i]*k),dot=(a,b)=>a[0]*b[0]+a[1]*b[1]+a[2]*b[2];
const cross=(a,b)=>[a[1]*b[2]-a[2]*b[1],a[2]*b[0]-a[0]*b[2],a[0]*b[1]-a[1]*b[0]],len=a=>Math.hypot(a[0],a[1],a[2]),norm=a=>mul(a,1/(len(a)||1)),mix=(a,b,t)=>a.map((x,i)=>x+(b[i]-x)*t),lerp=(a,b,t)=>a+(b-a)*t;
const clamp=(x,a=0,b=1)=>Math.min(b,Math.max(a,x)),smooth=(a,b,x)=>{x=clamp((x-a)/(b-a));return x*x*(3-2*x)};
const qA=(ax,a)=>{const s=Math.sin(a/2);return[ax[0]*s,ax[1]*s,ax[2]*s,Math.cos(a/2)]},qM=(a,b)=>[a[3]*b[0]+a[0]*b[3]+a[1]*b[2]-a[2]*b[1],a[3]*b[1]-a[0]*b[2]+a[1]*b[3]+a[2]*b[0],a[3]*b[2]+a[0]*b[1]-a[1]*b[0]+a[2]*b[3],a[3]*b[3]-a[0]*b[0]-a[1]*b[1]-a[2]*b[2]];
const qR=(q,v)=>{const u=[q[0],q[1],q[2]],c=add(cross(u,v),mul(v,q[3]));return add(v,mul(cross(u,c),2))},Q0=[0,0,0,1];
const dice=seed=>{let s=seed;const r=()=>(s=s*16807%2147483647)/2147483647;return{r,g:()=>(r()+r()+r()+r()-2)*.9}};
const bez=(p,t)=>{const u=1-t;return X.map(i=>u*u*u*p[0][i]+3*u*u*t*p[1][i]+3*u*t*t*p[2][i]+t*t*t*p[3][i])};
const arc=(a,b,up)=>[a,add(mix(a,b,.28),[0,up,0]),add(mix(a,b,.72),[0,up,0]),b];

// ---------------------------------------------------------------- the made-up sample, shaped like what Atlas really keeps
const MEM=`Ada prefers email to calls|The passport expires in March|Wi-Fi at the studio is on the blue card|Ada's birthday is 4 May|Prefers window seats on flights|Allergic to peanuts|The studio opens at nine|Invoices go out on the last Friday|Northside Dental pays by bank transfer|Likes answers short and plain|The passport is in the top drawer|Mum lives in Leeds|Gym days are Monday and Thursday|The laptop budget is $1,000|Flights from Leeds are cheaper on Tuesday|Coffee without sugar|Tunde is the accountant|Tunde handles the tax invoices|The studio landlord is Mr Cole|Trains to Leeds leave from platform four|Mum's birthday is 12 June|Prefers dark mode everywhere|The gym closes early on Sunday|Northside Dental needs a new website|Website care costs $300 a month|Ada works with Northside Dental|Favourite colour is indigo|No meetings before ten|The accountant wants receipts by the 5th|Reading list is in Notes|Mum likes jazz records|The laptop must last a full day|Two trades a day at most|Birthday gifts are ordered a week early|The website deadline is 15 January|Prefers the metric system|Studio rent is due on the 1st|Receipts live in the Finance folder|Ada is in Lisbon until January|Jazz nights are on Fridays|The new laptop is for travel|Prefers trains to flights for short trips|Lisbon trip is in February|Travel plans go in the shared calendar`.split('|');
const STOP=new Set('prefers likes with from until needs must that this are the for new last lives leave open opens closes days week month everywhere early full plain short works order ordered handles wants costs order deadline system nights platform shared folder'.split(' '));
const words=s=>new Set(s.toLowerCase().replace(/'s|[^a-z ]/g,'').split(' ').filter(w=>w.length>3&&!STOP.has(w)).map(w=>w.replace(/s$/,'')));
const LINKS=[];{const W=MEM.map(words);for(let i=0;i<MEM.length;i++)for(let j=i+1;j<MEM.length;j++){const w=[...W[i]].find(x=>W[j].has(x));if(w)LINKS.push([i,j,w])}}
const REM=[{t:'Call mum',w:'Today, 6:00 PM',ring:0,h:18,alarm:1},{t:'Take the bins out',w:'Today, 9:30 PM',ring:0,h:21.5},{t:'Electricity bill',w:'Tomorrow, 9:00 AM',ring:1,h:9,alarm:1},{t:'Reply to Tunde',w:'Tomorrow, 2:00 PM',ring:1,h:14},{t:'Order Mum’s records',w:'Sunday, 11:00 AM',ring:2,h:11},{t:'Studio rent',w:'1 January, 8:00 AM',ring:3,h:8,alarm:1},{t:'Send receipts',w:'5 January, 10:00 AM',ring:3,h:15}],RINGS=['Today','Tomorrow','This week','Later'];
const BOT=[{n:'Inbox bot',plan:['Read new mail','Write the reply','Send it'],gate:2},{n:'Research bot',plan:['List laptops under $1,000','Read the reviews','Compare battery life','Check the prices','Check the sources','Write it up']},{n:'Price watcher',plan:['Check two prices'],loop:1}];
const ACC={n:'Practice account',mode:'PAPER',equity:4994,lost:6,max:{loss:40,order:200,trades:5,open:3},trades:2,pos:[{s:'BTC',usd:140},{s:'ETH',usd:90}]};
const APP=[{n:'Calendar',trust:1},{n:'Email',trust:2},{n:'Notes',trust:0},{n:'Files',trust:1},{n:'Music',trust:0},{n:'Website',trust:2}],TRUST=['Runs without asking','Asks, except to read','Asks before every tool'];
const TOOL=['Search the web','Read a page','Your memories','Your reminders','This PC','Connected apps'];

// ---------------------------------------------------------------- where everything stands
const C={memories:[.60,.42,1],reminders:[1,.38,.66],bots:[.18,.80,1],trading:[.22,.95,.62],devices:[.36,.52,1],apps:[1,.50,.34],mind:[.62,.74,1],model:[.62,.50,1],you:[.40,.78,1],ice:[.66,.78,1]};
const PLACE=[
 {id:'memories',n:'Memories',p:[-14.2,1.5,-5],R:4.1,turn:.42,d:13.2,h:2.9,ly:2.6},
 {id:'reminders',n:'Reminders',p:[14.2,1.5,-5],R:4.3,turn:.42,d:12.0,h:4.7,ly:1.35},
 {id:'bots',n:'Bots',p:[14.2,-3.0,4.2],R:4.5,turn:.36,tw:-.44,d:11.8,h:4.3,ly:1.15},
 {id:'trading',n:'Trading',p:[8.8,-4.9,8.4],R:4.3,turn:.40,d:11.4,h:4.2,ly:1.25},
 {id:'devices',n:'Devices',p:[-8.8,-4.9,8.4],R:4.1,turn:.44,d:11.0,h:2.9,ly:1.75},
 {id:'apps',n:'Apps',p:[-14.2,-3.0,4.2],R:4.1,turn:.42,d:11.2,h:3.0,ly:1.7}];
const ASK={id:'ask',n:'Your question'},YOU=[0,-4.0,8.6],MODEL=[0,4.9,-8.6];
for(const P of PLACE){const o=norm([P.p[0],0,P.p[2]]),a=Math.atan2(o[0],o[2])+P.turn;P.dir=[Math.sin(a),0,Math.cos(a)];P.yaw=a;P.q=qA([0,1,0],a+(P.tw||0));P.w=v=>add(P.p,qR(P.q,v))}
const VIS_G=24,plats=[...PLACE.map(P=>[...P.p,P.R]),[0,0,0,0],[0,0,0,0],[...add(MODEL,[0,-2.7,0]),2.3],[...YOU,2.3]];
const platC=[...PLACE.map(P=>C[P.id]),C.mind,C.mind,C.model,C.you];

// ---------------------------------------------------------------- meshes: position, normal, distance from the face's edge
const MESH=(()=>{const box=[],hex=[],gem=[],ring=[],ball=[],rbox=[],cyl=[],quad=[];
 const face=(o,ps,flat=1)=>{const c=mul(ps.reduce(add),1/ps.length),n=norm(cross(sub(ps[1],ps[0]),sub(ps[2],ps[0])));ps.forEach((p,i)=>{const q=ps[(i+1)%ps.length];o.push(...c,...n,1,...p,...n,0,...q,...n,0)})};
 for(const[a,s]of[[0,1],[0,-1],[1,1],[1,-1],[2,1],[2,-1]]){const b=(a+1)%3,c=(a+2)%3,v=(u,w)=>{const p=[0,0,0];p[a]=s;p[b]=u*s;p[c]=w;return p};face(box,[v(-1,-1),v(1,-1),v(1,1),v(-1,1)])}
 const pr=(o,y0,r0,y1,r1)=>{for(let i=0;i<6;i++){const a=i/6*TAU,b=(i+1)/6*TAU,P=(t,y,r)=>[Math.cos(t)*r,y,Math.sin(t)*r];if(r1<.01)face(o,[P(b,y0,r0),P(a,y0,r0),[0,y1,0]]);else if(r0<.01)face(o,[[0,y0,0],P(a,y1,r1),P(b,y1,r1)]);else face(o,[P(b,y0,r0),P(a,y0,r0),P(a,y1,r1),P(b,y1,r1)])}};
 pr(hex,-1,1,1,1);face(hex,[0,1,2,3,4,5].map(i=>[Math.cos(-i/6*TAU),1,Math.sin(-i/6*TAU)]));face(hex,[0,1,2,3,4,5].map(i=>[Math.cos(i/6*TAU),-1,Math.sin(i/6*TAU)]));
 pr(gem,-1,0,-.5,1);pr(gem,-.5,1,.45,1);pr(gem,.45,1,1,0);
 const grid=(o,nu,nv,f)=>{for(let i=0;i<nu;i++)for(let j=0;j<nv;j++){const v=(a,b)=>o.push(...f(a/nu,b/nv),1);v(i,j);v(i+1,j);v(i+1,j+1);v(i,j);v(i+1,j+1);v(i,j+1)}};
 grid(ring,56,7,(u,v)=>{const a=u*TAU,b=v*TAU;return[Math.cos(a),0,Math.sin(a),Math.cos(a)*Math.cos(b),Math.sin(b),Math.sin(a)*Math.cos(b)]});
 grid(ball,18,10,(u,v)=>{const a=u*TAU,b=(v-.5)*Math.PI,p=[Math.cos(a)*Math.cos(b),Math.sin(b),Math.sin(a)*Math.cos(b)];return[...p,...p]});
 grid(cyl,24,1,(u,v)=>{const a=u*TAU;return[Math.cos(a),v*2-1,Math.sin(a),Math.cos(a),0,Math.sin(a)]});for(const y of[1,-1])grid(cyl,24,1,(u,v)=>[Math.cos(u*TAU)*v,y,Math.sin(u*TAU)*v,0,y,0]);
 const U=[[-1,-1],[-.55,-1],[-.25,-1],[0,-1],[0,1],[.25,1],[.55,1],[1,1]];
 for(const[a,s]of[[0,1],[0,-1],[1,1],[1,-1],[2,1],[2,-1]]){const b=(a+1)%3,c=(a+2)%3,v=(i,j)=>{const n=[0,0,0],p=[0,0,0];n[a]=s;n[b]=U[i][0];n[c]=U[j][0];p[a]=s;p[b]=U[i][1];p[c]=U[j][1];rbox.push(...p,...norm(n),1)};for(let i=0;i<7;i++)for(let j=0;j<7;j++){v(i,j);v(i+1,j);v(i+1,j+1);v(i,j);v(i+1,j+1);v(i,j+1)}}
 quad.push(-1,-1,0,0,0,1,0,1,-1,0,0,0,1,0,1,1,0,0,0,1,0,-1,-1,0,0,0,1,0,1,1,0,0,0,1,0,-1,1,0,0,0,1,0);
 return[box,ring,hex,gem,ball,rbox,cyl,quad].map(a=>new Float32Array(a))})();
const BOX=0,RING=1,HEX=2,GEM=3,BALL=4,RBOX=5,CYL=6,QUAD=7,GLASS=0,LIGHT=1,SCREEN=2,METAL=3,DARK=4,BARS=5;

// ---------------------------------------------------------------- things: one row per instance, one draw per mesh
const F=19,fixed=MESH.map(()=>[]),moving=MESH.map(()=>[]);
let into=fixed;
/** [mesh] at [p] sized [s]; o: q turn, c colour, k look, g part of Atlas, l light, a extra, spin. */
function put(mesh,p,s,o={}){const q=o.q||Q0,c=o.c||C.ice;if(typeof s==='number')s=[s,s,s];into[mesh].push(p[0],p[1],p[2],s[0],s[1],s[2],q[0],q[1],q[2],q[3],c[0],c[1],c[2],o.k||0,o.g||0,o.l??.5,o.a||0,o.spin||0,0)}
const on=(g,base={})=>{const P=PLACE[g];return(mesh,p,s,o={})=>put(mesh,P.w(p),s,{g,c:C[P.id],...base,...o,q:qM(P.q,o.q||Q0)})};
const pts=[],seg=[],R1=dice(7);
const pt=(p,c,s,g,k)=>pts.push(...p,...c,s,g,R1.r(),k),sg=(a,b,c,t0,t1,ph,g,w,l)=>seg.push(...a,...b,...c,t0,t1,ph,g,w,l);
const path=(f,n,c,g,w,l,ph=R1.r())=>{let a=f(0);for(let i=1;i<=n;i++){const b=f(i/n);sg(a,b,c,(i-1)/n,i/n,ph,g,w,l);a=b}};
const RX=qA([1,0,0],Math.PI/2),RZ=qA([0,0,1],Math.PI/2),tilt=(a,b=0)=>qM(qA([1,0,0],a),qA([0,0,1],b));

// ---- the Mind, exactly as approved: star, shell, loose threads
{const{r,g}=dice(7),W=[.95,.97,1],dirs=[];
 for(const s of[1,-1]){dirs.push([[s,0,0],.92],[[0,s,0],.92],[[0,0,s],.8]);for(const a of[1,-1])dirs.push([norm([s,a,0]),.62],[norm([s,0,a]),.5],[norm([0,s,a]),.5])}
 for(let i=0;i<1700;i++){const[d,l]=dirs[i%dirs.length],t=r()**1.7,w=.15*(1-t)**1.6+.006;pt(X.map(k=>d[k]*t*l+g()*w),mix(W,[.45,.5,1],t*.9),1.5+r()*1.8,6,0)}
 const n=460,sh=[],gap=p=>.5+.5*Math.sin(p[0]*3.1+1)*Math.sin(p[1]*2.7+p[2]*1.9);for(let i=0;i<n;i++){const y=1-2*(i+.5)/n,q=Math.sqrt(1-y*y),a=i*2.39996;sh.push([Math.cos(a)*q,y,Math.sin(a)*q])}
 for(let i=0;i<n;i++){const p=sh[i];pt(p,mix(C.ice,[.55,.4,1],r()),(gap(p)<.42?1.1:2)+r()*1.6,7,1);if(gap(p)<.42)continue;const near=sh.map((q,j)=>[len(sub(p,q)),j]).sort((a,b)=>a[0]-b[0]).slice(1,4);for(const[,j]of near)if(j>i&&gap(sh[j])>.3)sg(p,sh[j],[.42,.55,1],0,1,r(),7,.0085,.34)}
 for(let i=0;i<110;i++){const d=norm([g(),g(),g()*.8]),q=norm([g(),g(),g()]),l=.6+r()*1.15,bend=(r()-.5)*.9,c=mix(C.ice,[.5,.42,1],r()),f=t=>X.map(k=>d[k]*(1+l*t)+q[k]*bend*t*t+q[(k+1)%3]*.09*Math.sin(t*7+i));path(f,12,c,6,.011+r()*.006,.20);pt(f(1),W,1.4+r()**3*3.4,6,2);
  for(let b=0,m=r()*3|0;b<m;b++){const at=.35+r()*.5,o=f(at),way=norm(X.map(k=>d[k]*.9+g()*.9)),far=.18+r()*.5,cu=(r()-.5)*.5,w=t=>X.map(k=>o[k]+way[k]*far*t+q[k]*cu*t*t);path(w,5,c,6,.008,.17);pt(w(1),mix(C.ice,W,r()),1+r()*1.6,6,2)}}}
// ---- dust: passes by when he flies, so distance can be felt
{const{r,g}=dice(99);for(let i=0;i<620;i++){const p=[g()*42,g()*17,g()*38],b=.18+r()**3*.9;sg(p,p,mix(C.ice,[.6,.42,1],r()),0,1,r(),19,.012+r()*.02,b)}}
// ---- the threads from the Mind to every part
for(let i=0;i<6;i++){const P=PLACE[i],{g,r}=dice(300+i),end=P.w([0,.12,-P.R*.72]),d=norm(end);
 for(let k=0;k<9;k++){const s=mul(norm(X.map(j=>d[j]+g()*.42)),2.6),e=add(end,[g()*.5,g()*.12,g()*.5]),c=[s,X.map(j=>s[j]*1.9+g()*2.2),add(mix(s,e,.7),[g()*1.6,1.6+g()*1.2,g()*1.6]),e];path(t=>bez(c,t),26,mix(C[P.id],C.ice,.22+r()*.2),i,.022+r()*.022,k<2?.34:.16)}}

// ---- Memories: every crystal is one memory, oldest at the bottom, newest at the top
const memAt=i=>{const t=i/(MEM.length-1),a=i*.445+1.2,r=lerp(3.05,.95,t**.9);return[Math.cos(a)*r,.72+t*4.5,Math.sin(a)*r]};
{const o=on(0),P=PLACE[0],{r}=dice(5);MEM.forEach((_,i)=>{const p=memAt(i),fresh=i>=MEM.length-40,s=.15+.03*r();o(GEM,p,[s,s*2.7,s],{l:fresh?.62+.3*(i/MEM.length):.07,c:mix(C.memories,[.45,.55,1],r()*.55),q:tilt(p[2]*.07,-p[0]*.07),spin:.12+r()*.1})});
 const f=t=>{const k=t*(MEM.length-1),i=Math.min(MEM.length-2,k|0);return P.w(add(mix(memAt(i),memAt(i+1),k-i),[0,-.46,0]))};path(f,130,C.memories,0,.022,.34);
 for(const[i,j]of LINKS){const a=memAt(i),b=memAt(j),m=mix(a,b,.5),c=[a,[m[0]*.35,lerp(a[1],m[1],.6),m[2]*.35],[m[0]*.35,lerp(b[1],m[1],.6),m[2]*.35],b].map(P.w);path(t=>bez(c,t),14,mix(C.memories,C.ice,.45),0,.010,.22)}
 o(CYL,[0,.05,0],[.9,.05,.9],{k:METAL,l:0});o(RING,[0,.12,0],[.82,.022,1],{k:LIGHT,l:.8});o(QUAD,[0,.13,0],[2.2,2.2,1],{k:2,l:.35,q:RX});o(CYL,[0,2.9,0],[.022,2.8,.022],{k:LIGHT,l:.5})}

// ---- Reminders: rings of time, today closest
const RAD=[1.15,2.05,2.95,3.8],RQ=[tilt(.16,-.10),tilt(.07,.09),tilt(-.05,-.05),tilt(.03,.03)],RY=2.45,RH=[2.45,1.75,1.1,.5];
const remAt=m=>{const a=(m.h/24)*TAU-Math.PI*1.5,R=RAD[m.ring];return add(qR(RQ[m.ring],[Math.cos(a)*R,0,Math.sin(a)*R]),[0,RH[m.ring],0])};
{const o=on(1),P=PLACE[1];RAD.forEach((R,i)=>{const RY=RH[i];o(RING,[0,RY,0],[R,i?.016:.028,1],{k:LIGHT,l:[.95,.55,.38,.26][i],q:RQ[i]});o(RING,[0,RY,0],[R+.13,.007,1],{k:LIGHT,l:.20,q:RQ[i]});
  const n=[24,24,28,36][i];for(let k=0;k<n;k++){const a=k/n*TAU,big=k%(i===2?4:6)===0;o(BOX,add(qR(RQ[i],[Math.cos(a)*(R+.065),0,Math.sin(a)*(R+.065)]),[0,RY,0]),[big?.075:.04,.010,.010],{k:LIGHT,l:big?.75:.30,q:qM(RQ[i],qA([0,1,0],-a))})}
  for(const a of[.6,2.7,4.8])o(CYL,[Math.cos(a+i)*R,RY/2,Math.sin(a+i)*R],[.012,RY/2-.02,.012],{k:METAL,l:.1})});
 o(BALL,[0,RY,0],.2,{k:LIGHT,l:1.1,c:[1,.72,.86]});o(RING,[0,RY,0],[.42,.012,1],{k:LIGHT,l:.7,q:tilt(.9,.2),spin:.5});o(RING,[0,RY,0],[.52,.010,1],{k:LIGHT,l:.5,q:tilt(-.5,.8),spin:-.35});o(QUAD,[0,.03,0],[2.6,2.6,1],{k:2,l:.22,q:RX});o(HEX,[0,RY/2-.14,0],[.09,RY/2-.14,.09],{k:DARK,l:.5})}

// ---- Bots: a machine per bot. One ring per step of its plan; the last one can be a gate that only he opens
const LANE=[{y:.62,z:2.0},{y:1.12,z:.05},{y:1.62,z:-2.3}],gateX=(b,i)=>b===0?[-1.15,.45,2.35][i]:-1.55+i*.83,loopC=[1.15,1.62,-2.25],loopR=1.25;
{const o=on(2),P=PLACE[2];LANE.forEach((L,b)=>{const x=-2.75;o(HEX,[x,L.y/2-.06,L.z],[.62,L.y/2-.06,.62],{k:DARK,l:.25});o(RING,[x,L.y-.08,L.z],[.5,.02,1],{k:LIGHT,l:.9});o(CYL,[x,L.y-.09,L.z],[.46,.02,.46],{k:METAL,l:0});
  if(BOT[b].loop){o(RING,loopC,[loopR,.030,1],{k:LIGHT,l:.55});o(RING,loopC,[loopR+.12,.012,1],{k:LIGHT,l:.3});for(let k=0;k<3;k++){const a=k/3*TAU+.5;o(CYL,[loopC[0]+Math.cos(a)*loopR,L.y/2,loopC[2]+Math.sin(a)*loopR],[.03,L.y/2,.03],{k:METAL,l:.1})}
   o(CYL,[-1.35,L.y,L.z],[.02,.9,.02],{k:LIGHT,l:.35,q:RZ})}
  else{const e=b?gateX(b,5)+.45:3.0;for(const z of[-.10,.10])o(CYL,[(x+.55+e)/2,L.y-.17,L.z+z],[.016,(e-x-.55)/2,.016],{k:LIGHT,l:.28,q:RZ});o(BOX,[(x+.55+e)/2,L.y-.24,L.z],[(e-x-.55)/2,.03,.2],{k:DARK,l:.12});
   const n=BOT[b].plan.length;for(let i=0;i<n;i++){const gx=gateX(b,i);o(BOX,[gx,(L.y-.5)/2,L.z],[.035,Math.max(.03,(L.y-.5)/2),.09],{k:METAL,l:.1})}}})}

// ---- Trading: positions are towers inside walls that are his own limits
const USD=1/62,PLOT=[-.95,.65,2.25],PORTAL=-3.05,WALLH=2.5;
{const o=on(3),L=ACC.max;PLOT.forEach((x,i)=>{o(RING,[x,.025,.25],[.62,.012,1],{k:LIGHT,l:i<ACC.pos.length?.6:.25});o(HEX,[x,.05,.25],[.56,.045,.56],{k:DARK,l:i<ACC.pos.length?.3:.06});
  const p=ACC.pos[i];if(p)for(let k=0;k<p.usd/10;k++){const h=10*USD;o(BOX,[x,.13+h*(k+.5),.25],[.33-(k%5===4?.02:0),h*.40,.33-(k%5===4?.02:0)],{l:.35+.4*k/(p.usd/10),c:mix(C.trading,[.3,.8,1],k*.03)})}});
 // the most one order may be: a doorway exactly that tall
 const H=L.order*USD;for(const z of[-.72,.72])o(BOX,[PORTAL,H/2,.25+z],[.05,H/2,.05],{k:DARK,l:.6});o(BOX,[PORTAL,H+.05,.25],[.05,.05,.77],{k:DARK,l:1.1});o(BOX,[PORTAL,.02,.25],[.05,.02,.77],{k:DARK,l:.4});
 // today's loss: a wall that fills; at the top edge trading stops
 o(QUAD,[.55,WALLH/2+.05,-2.35],[2.75,WALLH/2,1],{k:0,l:.85,a:ACC.lost/L.loss,c:mix(C.trading,C.ice,.35)});o(BOX,[.55,.05,-2.35],[2.8,.05,.05],{k:DARK,l:.4});for(const x of[-2.2,3.3])o(BOX,[x,WALLH/2+.05,-2.35],[.04,WALLH/2,.04],{k:DARK,l:.5});
 // trades today: one lamp each
 for(let i=0;i<L.trades;i++){const x=-1.3+i*.72;o(CYL,[x,.16,2.75],[.045,.16,.045],{k:METAL,l:.1});o(BALL,[x,.42,2.75],.12,{k:i<ACC.trades?LIGHT:GLASS,l:i<ACC.trades?1.1:.06})}o(QUAD,[2.35,.55,2.75],[.42,.5,1],{k:0,l:.8,c:mix(C.trading,C.ice,.35),q:qA([0,1,0],Math.PI/2)});
 o(BOX,[-.05,.03,2.75],[1.9,.015,.02],{k:LIGHT,l:.35})}

// ---- Devices: this PC, his phone, and the encrypted line between them
const LAP=[-1.95,0,.1],PHO=[2.15,0,.5],RELAY=[.25,3.35,-1.1],Ql=qA([0,1,0],.30),Qp=qA([0,1,0],-.34),devLine=[add(LAP,[0,2.15,-.5]),[-1.6,3.6,-1],[-.7,3.5,-1.1],RELAY],devLine2=[RELAY,[1.1,3.4,-1.1],[2.2,3.3,-.5],add(PHO,[0,2.55,0])];
{const o=on(4),P=PLACE[4];const L=(v)=>add(LAP,qR(Ql,v)),Ph=v=>add(PHO,qR(Qp,v));
 o(RBOX,L([0,.13,.55]),[1.42,.055,.92],{k:METAL,l:.2,a:.05,q:Ql,c:[.45,.5,1]});for(let i=0;i<4;i++)for(let j=0;j<11;j++)o(RBOX,L([-1.12+j*.224,.195,.16+i*.19]),[.092,.012,.075],{k:METAL,l:.2,a:.010,q:Ql,c:[.6,.66,1]});o(RBOX,L([0,.19,1.13]),[.42,.006,.23],{k:METAL,l:.1,a:.005,q:Ql,c:[.6,.66,1]});
 const qs=qM(Ql,qA([1,0,0],-.24));o(RBOX,L([0,1.13,-.60]),[1.42,.96,.04],{k:METAL,l:.2,a:.035,q:qs,c:[.45,.5,1]});o(RBOX,L([0,1.135,-.553]),[1.34,.88,.012],{k:SCREEN,l:1,a:.010,q:qs,c:C.memories});
 const qp=qM(Qp,qA([1,0,0],-.12));o(RBOX,Ph([0,1.32,0]),[.62,1.24,.07],{k:METAL,l:.2,a:.065,q:qp,c:[.45,.5,1]});o(RBOX,Ph([0,1.32,.062]),[.565,1.185,.012],{k:SCREEN,l:1,a:.010,q:qp,c:C.memories});o(CYL,Ph([0,.06,0]),[.55,.05,.4],{k:METAL,l:0});o(RING,Ph([0,.1,0]),[.6,.014,1],{k:LIGHT,l:.6});
 // the relay in his own Supabase project: a closed vault
 o(RING,RELAY,[.52,.020,1],{k:LIGHT,l:.8,q:RX});o(RING,RELAY,[.62,.012,1],{k:LIGHT,l:.45,q:tilt(1.2,.5),spin:.35});o(GEM,RELAY,[.26,.40,.26],{l:.7,spin:.4});o(CYL,[RELAY[0],RELAY[1]/2-.3,RELAY[2]],[.018,RELAY[1]/2-.3,.018],{k:METAL,l:.1});
 for(const c of[devLine,devLine2])for(const w of[0,.05])path(t=>P.w(add(bez(c,t),[0,w,w])),26,C.ice,20,.022,.55,c===devLine?0:.5)}

// ---- Apps: a switchboard. A port per service; the rings around it are how much he trusts it
const appA=i=>lerp(-1.12,1.12,i/(APP.length-1)),appAt=i=>[Math.sin(appA(i))*2.95,1.45+(i%2)*1.15,-Math.cos(appA(i))*2.95+1.0],HUB=[0,1.0,1.15],appQ=i=>qM(qA([0,1,0],-appA(i)),RX);
{const o=on(5),P=PLACE[5];o(HEX,[0,.45,1.15],[.34,.45,.34],{k:DARK,l:.4});o(RING,[0,.95,1.15],[.34,.02,1],{k:LIGHT,l:.8});o(BALL,HUB,.16,{k:LIGHT,l:1});
 APP.forEach((a,i)=>{const p=appAt(i),q=appQ(i);o(HEX,p,[.52,.13,.52],{k:DARK,l:.55,q});o(CYL,add(p,qR(qA([0,1,0],-appA(i)),[0,0,-.02])),[.24,.16,.24],{k:METAL,l:0,q});for(let k=0;k<=a.trust;k++)o(RING,add(p,qR(qA([0,1,0],-appA(i)),[0,0,.14])),[.30+k*.075,.013,1],{k:LIGHT,l:.75,q});
  o(CYL,[p[0],p[1]/2-.22,p[2]],[.03,Math.max(.1,p[1]/2-.24),.03],{k:METAL,l:.1});const c=[HUB,[p[0]*.25,p[1]+.5,.4],[p[0]*.8,p[1]+.35,p[2]+1.1],add(p,qR(qA([0,1,0],-appA(i)),[0,0,.16]))].map(P.w);path(t=>bez(c,t),18,C.apps,5,.026,.42)});
 for(const y of[1.45,2.6]){const n=26;path(t=>{const a=lerp(-1.3,1.3,t);return P.w([Math.sin(a)*3.02,y,-Math.cos(a)*3.02+1.0])},n,C.apps,5,.014,.16)}}

// ---- the AI model: layers the question passes through, with the tools it can call around it
const toolA=i=>i/TOOL.length*TAU+.35,toolAt=i=>add(MODEL,[Math.cos(toolA(i))*3.9,Math.sin(toolA(i)*2)*.35,Math.sin(toolA(i))*3.9]);
{for(let i=0;i<9;i++){const y=(i-4)*.46,r=1.62*Math.sqrt(1-((i-4)/5.2)**2);put(HEX,add(MODEL,[0,y,0]),[r,.055,r],{g:8,c:mix([.36,.45,1],C.model,i/8),k:DARK,l:.55,spin:(i%2?1:-1)*.10});put(RING,add(MODEL,[0,y,0]),[r*.42,.014,1],{g:8,c:C.model,k:LIGHT,l:.6})}
 put(CYL,MODEL,[.05,2.5,.05],{g:8,c:C.ice,k:LIGHT,l:.8});put(RING,MODEL,[3.9,.012,1],{g:8,c:C.model,k:LIGHT,l:.30});
 TOOL.forEach((_,i)=>{put(HEX,toolAt(i),[.40,.10,.40],{g:8,c:C.model,k:DARK,l:.45})})}
// ---- him: his voice as a ring of light
for(let i=0;i<72;i++){const a=i/72*TAU;put(BOX,add(YOU,[Math.cos(a)*1.45,.04,Math.sin(a)*1.45]),[.028,.42,.028],{g:9,c:C.you,k:BARS,l:.85,a,q:qA([0,1,0],-a)})}put(BALL,add(YOU,[0,.34,0]),.17,{g:9,c:[.75,.92,1],k:LIGHT,l:.9});put(RING,add(YOU,[0,.03,0]),[1.45,.012,1],{g:9,c:C.you,k:LIGHT,l:.5});put(QUAD,add(YOU,[0,.03,0]),[2.2,2.2,1],{g:9,c:C.you,k:2,l:.35,q:RX});
// ---- the question's way: him, the Mind, the model, its tools, and back
const ROUTE={up:arc(add(YOU,[0,.34,0]),[0,0,0],1.6),out:arc([0,0,0],add(MODEL,[0,0,0]),3.4),home:arc(add(MODEL,[0,0,0]),[0,0,0],-1.6),down:arc([0,0,0],add(YOU,[0,.34,0]),-1.4)};
[['up',10],['out',11],['home',12],['down',13]].forEach(([k,g])=>{for(let i=0;i<2;i++)path(t=>add(bez(ROUTE[k],t),mul([Math.sin(t*9+i*3),Math.cos(t*9+i*3),0],.06*Math.sin(t*Math.PI))),40,k==='up'||k==='out'?C.you:C.model,g,.034,i?.22:.5,0)});
TOOL.forEach((_,i)=>path(t=>add(mix(MODEL,toolAt(i),t),[0,Math.sin(t*Math.PI)*.35,0]),14,C.model,14+Math.min(i,4),.028,.30,0));
into=moving;
