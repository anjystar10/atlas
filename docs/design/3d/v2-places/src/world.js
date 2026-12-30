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
const C={memories:[.52,.26,1],reminders:[1,.24,.52],bots:[.05,.70,1],trading:[.04,.88,.54],devices:[.26,.44,1],apps:[1,.40,.20],mind:[.62,.74,1],model:[.50,.36,1],you:[.22,.78,1],workshop:[.10,.78,.98],world:[.16,.46,1],ice:[.66,.78,1]};
const C2={memories:[1,.42,.86],reminders:[1,.60,.38],bots:[.36,.34,1],trading:[.16,.78,1],devices:[.66,.86,1],apps:[1,.30,.62],model:[.22,.82,1],workshop:[.30,.95,.86],world:[.30,.90,.52],you:[.52,.50,1]};
const PLACE=[
 {id:'memories',n:'Memories',p:[-14.2,1.5,-5],R:4.1,turn:.42,d:13.2,h:2.9,ly:2.6},
 {id:'reminders',n:'Reminders',p:[14.2,1.5,-5],R:4.3,turn:.42,d:12.0,h:4.7,ly:1.35},
 {id:'bots',n:'Bots',p:[14.2,-3.0,4.2],R:4.5,turn:.36,tw:-.44,d:11.8,h:4.3,ly:1.15},
 {id:'trading',n:'Trading',p:[8.8,-4.9,8.4],R:4.3,turn:.40,d:11.4,h:4.2,ly:1.25},
 {id:'devices',n:'Devices',p:[-8.8,-4.9,8.4],R:4.1,turn:.44,d:11.0,h:2.9,ly:1.75},
 {id:'apps',n:'Apps',p:[-14.2,-3.0,4.2],R:4.1,turn:.42,d:11.2,h:3.0,ly:1.7},
 {id:'workshop',n:'Workshop',p:[-9.6,4.4,-16.5],R:4.0,turn:.55,d:12.4,h:3.4,ly:2.3,g:21},
 {id:'world',n:'World',p:[9.6,4.4,-16.5],R:4.0,turn:-.55,d:12.0,h:2.6,ly:2.7,g:23}];
PLACE.forEach((P,i)=>P.g??=i);const byG=g=>PLACE.find(P=>P.g===g);
const ASK={id:'ask',n:'Your question'},YOU=[0,-4.0,8.6],MODEL=[0,4.9,-8.6];
for(const P of PLACE){const o=norm([P.p[0],0,P.p[2]]),a=Math.atan2(o[0],o[2])+P.turn;P.dir=[Math.sin(a),0,Math.cos(a)];P.yaw=a;P.q=qA([0,1,0],a+(P.tw||0));P.w=v=>add(P.p,qR(P.q,v))}
const VIS_G=24,plats=Array.from({length:24},(_,g)=>{const P=byG(g);return P?[...P.p,P.R]:g===8?[...add(MODEL,[0,-2.7,0]),2.3]:g===9?[...YOU,2.3]:[0,0,0,0]});
const platC=Array.from({length:24},(_,g)=>{const P=byG(g);return P?C[P.id]:g===8?C.model:g===9?C.you:C.mind});

// ---------------------------------------------------------------- the living map: every part of Atlas is a mountain with a flat summit
const LAKE=-9.2,TOPS=[...PLACE.map(P=>[P.p[0],P.p[1],P.p[2],P.R,P.g]),[MODEL[0],MODEL[1]-2.7,MODEL[2],2.3,8],[YOU[0],YOU[1],YOU[2],2.3,9]],topC=g=>platC[g],topD=g=>g===8?C2.model:g===9?C2.you:C2[byG(g).id];
const rdg=(x,z)=>1-Math.abs(.55*Math.sin(.62*x+.33*z)+.3*Math.sin(1.37*z-.8*x+1)+.15*Math.sin(2.2*x+1.5*z+2)),rdf=(x,z)=>1-Math.abs(.6*Math.sin(1.9*x-1.1*z+.5)+.4*Math.sin(2.7*z+1.3*x+2.1));
/** Height, the part it belongs to most, how much, and the mix of all parts' shares. */
function landAt(x,z,mixIt){const rr=Math.hypot(x,z),far=smooth(18,36,rr);let h=LAKE-1.5+3.0*smooth(6.5,15,rr)*(.30+.70*rdg(x*.8,z*.8))+far*(2.2+6.4*rdg(x*.45+3,z*.45)*rdg(z*.3,x*.35))-2.2*smooth(8.5,5.5,rr),g=0,best=0,sum=0;const sh=mixIt?[]:null;
 for(const[a,y,b,R,i]of TOPS){const dx=x-a,dz=z-b,d=Math.hypot(dx,dz),sp=i===8||i===9?1.9:1.95,t=(d-R*1.08)/(R*sp);if(t>=1.5)continue;const an=Math.atan2(dz,dx),fl=.5+.5*Math.sin(an*6+i*1.7+Math.sin(an*3+i)*1.6),f2=1-Math.abs(Math.sin(an*11+i*2.3+Math.sin(an*5+i)*1.2)),ro=rdf(x*.7,z*.7);
  // steep under the summit, long easy feet, with ridges running down and terraces cut into them
  const tt=clamp(t),fall=(1-tt)**(1.9+1.1*fl),amp=Math.sin(Math.min(1,tt*1.25)*Math.PI)*Math.min(1.35,(y-LAKE)*.12),mh=t<=0?y-.10:lerp(LAKE-1.7,y-.10,fall)+(t>0?(1.15*f2*f2+.55*ro-.55)*amp:0);if(mh>h)h=mh;
  const inf=Math.max(0,1-Math.max(0,t)/1.35)**1.5;if(inf>best){best=inf;g=i}if(sh){sh.push([i,inf**2.2]);sum+=inf**2.2}}
 for(const[a,y,b,R]of TOPS){const d=Math.hypot(x-a,z-b),q=d-R*1.10;if(q<7)h=Math.min(h,q<=0?y-.10:y-.10+Math.max(0,q-.6)*.42)}
 return[h,g,best,sh,sum]}
const LAND=(()=>{const n=220,S=48,v=[],ix=[],B=[.28,.30,.86],B2=[.46,.36,.98];const at=(i,j)=>{const f=u=>{const q=u*2-1;return S*(q*.66+q*q*q*.34)};return[f(i/n),f(j/n)]};
 for(let j=0;j<=n;j++)for(let i=0;i<=n;i++){const[x,z]=at(i,j),q=landAt(x,z,1),e=.16,hx=landAt(x+e,z)[0]-landAt(x-e,z)[0],hz=landAt(x,z+e)[0]-landAt(x,z-e)[0],wet=q[0]<=LAKE,N=wet?[0,1,0]:norm([-hx/(2*e),1,-hz/(2*e)]);let c=[0,0,0],c2=[0,0,0];for(const[g,w]of q[3]){c=add(c,mul(topC(g),w));c2=add(c2,mul(topD(g),w))}const k=q[4]>0?clamp(q[2]*1.5):0;c=q[4]>0?mix(B,mul(c,1/q[4]),k):B;c2=q[4]>0?mix(B2,mul(c2,1/q[4]),k):B2;v.push(x,Math.max(q[0],LAKE),z,...N,...c,...c2,q[1],q[2])}
 for(let j=0;j<n;j++)for(let i=0;i<n;i++){const a=j*(n+1)+i;ix.push(a,a+n+1,a+1,a+1,a+n+1,a+n+2)}return{v:new Float32Array(v),ix:new Uint32Array(ix)}})();
// ---------------------------------------------------------------- meshes: position, normal, distance from the face's edge
const MESH=(()=>{const box=[],hex=[],gem=[],ring=[],ball=[],rbox=[],cyl=[],quad=[];
 const face=(o,ps,flat=1)=>{const c=mul(ps.reduce(add),1/ps.length),n=norm(cross(sub(ps[1],ps[0]),sub(ps[2],ps[0])));ps.forEach((p,i)=>{const q=ps[(i+1)%ps.length];o.push(...c,...n,1,...p,...n,0,...q,...n,0)})};
 for(const[a,s]of[[0,1],[0,-1],[1,1],[1,-1],[2,1],[2,-1]]){const b=(a+1)%3,c=(a+2)%3,v=(u,w)=>{const p=[0,0,0];p[a]=s;p[b]=u*s;p[c]=w;return p};face(box,[v(-1,-1),v(1,-1),v(1,1),v(-1,1)])}
 const pr=(o,y0,r0,y1,r1)=>{for(let i=0;i<6;i++){const a=i/6*TAU,b=(i+1)/6*TAU,P=(t,y,r)=>[Math.cos(t)*r,y,Math.sin(t)*r];if(r1<.01)face(o,[P(b,y0,r0),P(a,y0,r0),[0,y1,0]]);else if(r0<.01)face(o,[[0,y0,0],P(a,y1,r1),P(b,y1,r1)]);else face(o,[P(b,y0,r0),P(a,y0,r0),P(a,y1,r1),P(b,y1,r1)])}};
 pr(hex,-1,1,1,1);face(hex,[0,1,2,3,4,5].map(i=>[Math.cos(-i/6*TAU),1,Math.sin(-i/6*TAU)]));face(hex,[0,1,2,3,4,5].map(i=>[Math.cos(i/6*TAU),-1,Math.sin(i/6*TAU)]));
 pr(gem,-1,0,-.5,1);pr(gem,-.5,1,.45,1);pr(gem,.45,1,1,0);
 const grid=(o,nu,nv,f)=>{for(let i=0;i<nu;i++)for(let j=0;j<nv;j++){const v=(a,b)=>o.push(...f(a/nu,b/nv),1);v(i,j);v(i+1,j);v(i+1,j+1);v(i,j);v(i+1,j+1);v(i,j+1)}};
 grid(ring,56,7,(u,v)=>{const a=u*TAU,b=v*TAU;return[Math.cos(a),0,Math.sin(a),Math.cos(a)*Math.cos(b),Math.sin(b),Math.sin(a)*Math.cos(b)]});
 grid(ball,30,18,(u,v)=>{const a=u*TAU,b=(v-.5)*Math.PI,p=[Math.cos(a)*Math.cos(b),Math.sin(b),Math.sin(a)*Math.cos(b)];return[...p,...p]});
 grid(cyl,24,1,(u,v)=>{const a=u*TAU;return[Math.cos(a),v*2-1,Math.sin(a),Math.cos(a),0,Math.sin(a)]});for(const y of[1,-1])grid(cyl,24,1,(u,v)=>[Math.cos(u*TAU)*v,y,Math.sin(u*TAU)*v,0,y,0]);
 const U=[[-1,-1],[-.55,-1],[-.25,-1],[0,-1],[0,1],[.25,1],[.55,1],[1,1]];
 for(const[a,s]of[[0,1],[0,-1],[1,1],[1,-1],[2,1],[2,-1]]){const b=(a+1)%3,c=(a+2)%3,v=(i,j)=>{const n=[0,0,0],p=[0,0,0];n[a]=s;n[b]=U[i][0];n[c]=U[j][0];p[a]=s;p[b]=U[i][1];p[c]=U[j][1];rbox.push(...p,...norm(n),1)};for(let i=0;i<7;i++)for(let j=0;j<7;j++){v(i,j);v(i+1,j);v(i+1,j+1);v(i,j);v(i+1,j+1);v(i,j+1)}}
 quad.push(-1,-1,0,0,0,1,0,1,-1,0,0,0,1,0,1,1,0,0,0,1,0,-1,-1,0,0,0,1,0,1,1,0,0,0,1,0,-1,1,0,0,0,1,0);
 return[box,ring,hex,gem,ball,rbox,cyl,quad].map(a=>new Float32Array(a))})();
const BOX=0,RING=1,HEX=2,GEM=3,BALL=4,RBOX=5,CYL=6,QUAD=7,GLASS=0,LIGHT=1,SCREEN=2,METAL=3,DARK=4,BARS=5,TOWER=6,PAINT=7;

// ---------------------------------------------------------------- things: one row per instance, one draw per mesh
const F=19,fixed=MESH.map(()=>[]),moving=MESH.map(()=>[]);
let into=fixed;
/** [mesh] at [p] sized [s]; o: q turn, c colour, k look, g part of Atlas, l light, a extra, spin. */
function put(mesh,p,s,o={}){const q=o.q||Q0,c=o.c||C.ice;if(typeof s==='number')s=[s,s,s];into[mesh].push(p[0],p[1],p[2],s[0],s[1],s[2],q[0],q[1],q[2],q[3],c[0],c[1],c[2],o.k||0,o.g||0,o.l??.5,o.a||0,o.spin||0,0)}
const on=(g,base={})=>{const P=PLACE[g];return(mesh,p,s,o={})=>put(mesh,P.w(p),s,{g:P.g,c:C[P.id],...base,...o,q:qM(P.q,o.q||Q0)})};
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
// ---- light between the Mind and every part: a few threads through the air, and rivers over the land
for(let i0=0;i0<PLACE.length;i0++){const P=PLACE[i0],i=P.g,{g,r}=dice(300+i),end=P.w([0,.12,-P.R*.72]),d=norm(end);
 for(let k=0;k<4;k++){const s=mul(norm(X.map(j=>d[j]+g()*.42)),2.6),e=add(end,[g()*.5,g()*.12,g()*.5]),c=[s,X.map(j=>s[j]*1.9+g()*2.2),add(mix(s,e,.7),[g()*1.6,1.6+g()*1.2,g()*1.6]),e];path(t=>bez(c,t),26,mix(C[P.id],C.ice,.22+r()*.2),i,.022+r()*.022,k<1?.30:.13)}
 const o=norm([P.p[0],0,P.p[2]]),sd=[o[2],0,-o[0]],D=Math.hypot(P.p[0],P.p[2]);for(let k=0;k<4;k++){const ph=r()*6,am=.5+r()*.9,off=(k-1.5)*.42;path(t=>{const u=lerp(1.0,D-P.R*.96,t),b=(Math.sin(t*7+ph)*am+off*(1+t))*Math.sin(Math.min(1,t*1.15)*Math.PI*.92),x=o[0]*u+sd[0]*b,z=o[2]*u+sd[2]*b;return[x,Math.max(landAt(x,z)[0],LAKE)+.07,z]},70,mix(C[P.id],k%2?C2[P.id]:C.ice,.35),i,.030+r()*.03,k<2?.46:.24)}}

// ---- Memories: every crystal is one memory, oldest at the bottom, newest at the top
const memAt=i=>{const t=i/(MEM.length-1),a=i*.445+1.2,r=lerp(3.05,.95,t**.9);return[Math.cos(a)*r,.72+t*4.5,Math.sin(a)*r]};
{const o=on(0),P=PLACE[0],{r}=dice(5);MEM.forEach((_,i)=>{const p=memAt(i),fresh=i>=MEM.length-40,s=.185+.05*r(),out=tilt(p[2]*.10,-p[0]*.10);o(GEM,p,[s,s*(2.5+r()*.9),s],{l:fresh?.55+.35*(i/MEM.length):.06,c:mix(C.memories,i%3===1?[.30,.45,1]:C2.memories,i%3?.5:.12),q:out,spin:.10+r()*.08});if(i%2)o(GEM,add(p,[Math.cos(i*2.4)*.24,-.24,Math.sin(i*2.4)*.24]),[s*.52,s*1.35,s*.52],{l:fresh?.35:.05,c:mix(C.memories,C2.memories,r()*.6),q:qM(out,tilt(.35,-.25)),spin:.10})});
 const f=t=>{const k=t*(MEM.length-1),i=Math.min(MEM.length-2,k|0);return P.w(add(mix(memAt(i),memAt(i+1),k-i),[0,-.62,0]))};path(f,130,mix(C.memories,C2.memories,.35),0,.028,.42);
 for(const[i,j]of LINKS){const a=memAt(i),b=memAt(j),m=mix(a,b,.5),c=[a,[m[0]*.35,lerp(a[1],m[1],.6),m[2]*.35],[m[0]*.35,lerp(b[1],m[1],.6),m[2]*.35],b].map(P.w);path(t=>bez(c,t),14,mix(C2.memories,C.ice,.45),0,.010,.18)}
 // the core: one tall crystal in a stepped metal foot, with a crown of shards growing out of the stone
 o(HEX,[0,.07,0],[1.25,.07,1.25],{k:DARK,l:.5});o(HEX,[0,.20,0],[.95,.07,.95],{k:METAL,l:.2});o(HEX,[0,.33,0],[.70,.07,.70],{k:DARK,l:.7});o(RING,[0,.42,0],[.62,.03,1],{k:LIGHT,l:.9});o(GEM,[0,2.55,0],[.34,2.15,.34],{l:.95,c:mix(C.memories,[1,1,1],.18),spin:.12});o(GEM,[0,2.55,0],[.14,2.0,.14],{k:LIGHT,l:.55,c:mix(C2.memories,[1,1,1],.4)});
 for(let i=0;i<22;i++){const a=i/22*TAU+r()*.2,q=1.02+r()*.36,h=.24+r()*.55;o(GEM,[Math.cos(a)*q,.16+h*.42,Math.sin(a)*q],[.09+r()*.07,h,.09+r()*.07],{l:.28+r()*.4,c:mix(C.memories,i%2?C2.memories:[.28,.40,1],.55),q:tilt(Math.sin(a)*.55,-Math.cos(a)*.55)})}
 for(let i=0;i<30;i++){const a=r()*TAU,q=3.05+r()*.65,h=.10+r()*.22;o(GEM,[Math.cos(a)*q,h*.35,Math.sin(a)*q],[.06+r()*.05,h,.06+r()*.05],{l:.12+r()*.22,c:mix(C.memories,C2.memories,r()),q:tilt(Math.sin(a)*.5+r()*.3,-Math.cos(a)*.5)})}
 o(QUAD,[0,.13,0],[2.6,2.6,1],{k:2,l:.45,q:RX})}

// ---- Reminders: rings of time, today closest
const RAD=[1.15,2.05,2.95,3.8],RQ=[tilt(.16,-.10),tilt(.07,.09),tilt(-.05,-.05),tilt(.03,.03)],RY=2.45,RH=[2.45,1.75,1.1,.5];
const remAt=m=>{const a=(m.h/24)*TAU-Math.PI*1.5,R=RAD[m.ring];return add(qR(RQ[m.ring],[Math.cos(a)*R,0,Math.sin(a)*R]),[0,RH[m.ring],0])};
{const o=on(1),P=PLACE[1],RM=[1,.62,.70];RAD.forEach((R,i)=>{const RY=RH[i],q=RQ[i];o(RING,[0,RY,0],[R,i?.058:.075,1],{k:METAL,l:.1,q,c:RM});o(RING,add([0,RY,0],qR(q,[0,.055,0])),[R,i?.016:.024,1],{k:LIGHT,l:[1.15,.70,.48,.34][i],q,c:mix(C.reminders,C2.reminders,i*.28)});o(RING,[0,RY,0],[R+.20,.018,1],{k:DARK,l:.5,q});
  const n=[24,24,28,36][i];for(let k=0;k<n;k++){const a=k/n*TAU,big=k%(i===2?4:6)===0;o(BOX,add(qR(q,[Math.cos(a)*(R+.11),.01,Math.sin(a)*(R+.11)]),[0,RY,0]),[big?.085:.045,big?.022:.012,big?.022:.012],{k:big?LIGHT:METAL,l:big?.8:.2,c:big?mix(C.reminders,C2.reminders,.5):RM,q:qM(q,qA([0,1,0],-a))})}
  for(const a of[.6,2.7,4.8]){const x=Math.cos(a+i)*R,z=Math.sin(a+i)*R;o(CYL,[x,RY/2,z],[.030,RY/2-.02,.030],{k:METAL,l:.1,c:RM});o(HEX,[x,.05,z],[.11,.05,.11],{k:DARK,l:.4});o(BALL,[x,RY,z],.075,{k:METAL,l:.1,c:RM})}});
 for(const[y,r0,h]of[[.08,.78,.08],[.24,.58,.08],[.40,.40,.08]])o(CYL,[0,y,0],[r0,h,r0],{k:y===.24?METAL:DARK,l:.5,c:y===.24?RM:C.reminders});o(CYL,[0,RY/2+.1,0],[.10,RY/2-.32,.10],{k:METAL,l:.1,c:RM});for(let k=0;k<5;k++)o(RING,[0,.62+k*.30,0],[.13,.022,1],{k:LIGHT,l:.6,c:mix(C.reminders,C2.reminders,k/5)});
 o(BALL,[0,RY,0],.25,{k:LIGHT,l:1.2,c:[1,.70,.58]});o(BALL,[0,RY,0],.34,{l:.55,c:C2.reminders});o(RING,[0,RY,0],[.50,.028,1],{k:METAL,l:.2,c:RM,q:tilt(.9,.2),spin:.5});o(RING,[0,RY,0],[.63,.022,1],{k:METAL,l:.2,c:RM,q:tilt(-.5,.8),spin:-.35});o(QUAD,[0,.03,0],[2.9,2.9,1],{k:2,l:.26,q:RX,c:mix(C.reminders,C2.reminders,.4)})}

// ---- Bots: a machine per bot. One ring per step of its plan; the last one can be a gate that only he opens
const LANE=[{y:.62,z:2.0},{y:1.12,z:.05},{y:1.62,z:-2.3}],gateX=(b,i)=>b===0?[-1.15,.45,2.35][i]:-1.55+i*.83,loopC=[1.15,1.62,-2.25],loopR=1.25;
const HEAD=b=>[-2.75,LANE[b].y+.62,LANE[b].z],FACE=(()=>{const P=PLACE[2],v=qR([-P.q[0],-P.q[1],-P.q[2],P.q[3]],P.dir);return Math.atan2(v[0],v[2])})(),fq=qA([0,1,0],FACE);
{const o=on(2),P=PLACE[2],ST=[.62,.74,.92];LANE.forEach((L,b)=>{const x=-2.75;
  // its post: stepped foot, ribbed column, shoulders
  o(RBOX,[x,.07,L.z],[.78,.07,.78],{k:DARK,l:.5,a:.05});o(CYL,[x,L.y/2,L.z],[.46,L.y/2-.02,.46],{k:DARK,l:.15});for(let k=0,n=Math.max(1,Math.round(L.y/.26));k<n;k++)o(RING,[x,.22+k*.26,L.z],[.47,.030,1],{k:METAL,l:.1,c:ST});o(CYL,[x,L.y-.06,L.z],[.58,.055,.58],{k:METAL,l:.1,c:ST});o(RING,[x,L.y+.005,L.z],[.52,.022,1],{k:LIGHT,l:.9});
  // the robot: rounded head, dark visor, ears, antenna
  const H=HEAD(b),f=v=>add(H,qR(fq,v));o(CYL,[x,L.y+.14,L.z],[.16,.14,.16],{k:METAL,l:.1,c:ST});o(RBOX,H,[.44,.34,.38],{k:METAL,l:.1,a:.17,q:fq,c:[.80,.88,1]});o(RBOX,f([0,.0,.345]),[.345,.205,.06],{k:DARK,l:.05,a:.055,q:fq,c:[.05,.08,.2]});for(const s of[-1,1]){o(CYL,f([s*.47,0,0]),[.13,.055,.13],{k:DARK,l:.6,q:qM(fq,RZ)});o(CYL,f([s*.53,0,0]),[.075,.012,.075],{k:LIGHT,l:.9,q:qM(fq,RZ)})}o(CYL,f([0,.46,0]),[.018,.13,.018],{k:METAL,l:.1,c:ST});
  if(BOT[b].loop){o(RING,loopC,[loopR,.085,1],{k:METAL,l:.1,c:ST});o(RING,add(loopC,[0,.075,0]),[loopR,.024,1],{k:LIGHT,l:.75});o(RING,loopC,[loopR+.20,.020,1],{k:DARK,l:.6});for(let k=0;k<3;k++){const a=k/3*TAU+.5,px=loopC[0]+Math.cos(a)*loopR,pz=loopC[2]+Math.sin(a)*loopR;o(CYL,[px,L.y/2,pz],[.055,L.y/2,.055],{k:METAL,l:.1,c:ST});o(HEX,[px,.06,pz],[.16,.06,.16],{k:DARK,l:.4})}
   o(CYL,[-1.28,L.y-.04,L.z],[.045,.95,.045],{k:METAL,l:.1,c:ST,q:RZ});o(CYL,[-1.28,L.y+.03,L.z],[.014,.95,.014],{k:LIGHT,l:.6,q:RZ})}
  else{const e=b?gateX(b,5)+.45:3.0,mx=(x+.55+e)/2,hw=(e-x-.55)/2;o(RBOX,[mx,L.y-.27,L.z],[hw,.085,.30],{k:METAL,l:.1,a:.05,c:ST});o(BOX,[mx,L.y-.175,L.z],[hw-.05,.012,.13],{k:LIGHT,l:.42});for(const z of[-.24,.24])o(BOX,[mx,L.y-.15,L.z+z],[hw-.03,.035,.022],{k:DARK,l:.7});
   const n=BOT[b].plan.length;for(let i=0;i<n;i++){const gx=gateX(b,i);o(RBOX,[gx,(L.y-.35)/2,L.z],[.07,Math.max(.05,(L.y-.35)/2),.16],{k:DARK,l:.25,a:.02});o(RBOX,[gx,.05,L.z],[.18,.05,.30],{k:METAL,l:.1,a:.02,c:ST})}}})}

// ---- Trading: positions are towers inside walls that are his own limits
const USD=1/62,PLOT=[-.95,.65,2.25],PORTAL=-3.05,WALLH=2.5;
{const o=on(3),L=ACC.max,ST=[.66,.82,.80];PLOT.forEach((x,i)=>{const p=ACC.pos[i],z=.25;o(RBOX,[x,.05,z],[.74,.05,.74],{k:DARK,l:p?.6:.15,a:.04});o(RBOX,[x,.13,z],[.62,.04,.62],{k:METAL,l:.1,a:.03,c:ST});
  if(p){const H=p.usd*USD,c=i?mix(C.trading,C2.trading,.75):C.trading;const tier=[[.0,.52,.46],[.52,.80,.37],[.80,1,.27]];for(const[a,b,w]of tier){const h=H*(b-a);o(BOX,[x,.17+H*a+h/2,z],[w,h/2,w],{k:TOWER,l:.75+.35*a,c,a:Math.max(2,Math.round(p.usd*(b-a)/9))});o(RBOX,[x,.17+H*b,z],[w+.035,.028,w+.035],{k:METAL,l:.1,a:.012,c:ST});for(const s of[-1,1])for(const t of[-1,1])o(BOX,[x+s*w,.17+H*a+h/2,z+t*w],[.018,h/2,.018],{k:METAL,l:.1,c:ST})}
   o(CYL,[x,.17+H+.20,z],[.018,.20,.018],{k:METAL,l:.1,c:ST});o(BALL,[x,.17+H+.42,z],.035,{k:LIGHT,l:1.3,c:mix(c,[1,1,1],.4)});
   // the street round it
   for(let k=0;k<7;k++){const a=k/7*TAU+i,q=1.02+(k%3)*.10,h=.10+((k*37+i*11)%10)*.026;o(BOX,[x+Math.cos(a)*q*.92,h,z+Math.sin(a)*q*.92],[.095,h,.095],{k:TOWER,l:.42,c:mix(c,C.ice,.3),a:3})}}
  else{o(RING,[x,.19,z],[.42,.014,1],{k:LIGHT,l:.35});for(const s of[-1,1])for(const t of[-1,1])o(BOX,[x+s*.36,.42,z+t*.36],[.014,.25,.014],{k:METAL,l:.1,c:ST})}});
 // the most one order may be: a doorway exactly that tall, built like a real gate
 const H=L.order*USD;for(const z of[-.82,.82]){o(RBOX,[PORTAL,H/2,.25+z],[.15,H/2,.15],{k:METAL,l:.1,a:.04,c:ST});o(BOX,[PORTAL,H/2,.25+z*.80],[.10,H/2-.05,.012],{k:LIGHT,l:.7});o(RBOX,[PORTAL,.08,.25+z],[.24,.08,.24],{k:DARK,l:.5,a:.03})}o(RBOX,[PORTAL,H+.14,.25],[.17,.14,1.02],{k:DARK,l:.8,a:.05});o(BOX,[PORTAL,H+.005,.25],[.11,.012,.66],{k:LIGHT,l:1.2});
 // today's loss: a glass wall that fills; at the top edge trading stops
 o(QUAD,[.55,WALLH/2+.05,-2.35],[2.75,WALLH/2,1],{k:0,l:.85,a:ACC.lost/L.loss,c:mix(C2.trading,C.ice,.2)});o(RBOX,[.55,.07,-2.35],[2.95,.07,.16],{k:METAL,l:.1,a:.03,c:ST});for(const x of[-2.25,3.35])o(RBOX,[x,WALLH/2+.08,-2.35],[.075,WALLH/2+.08,.10],{k:METAL,l:.1,a:.03,c:ST});o(RBOX,[.55,WALLH+.12,-2.35],[2.88,.045,.09],{k:DARK,l:.8,a:.02});
 // trades today: one lamp each
 for(let i=0;i<L.trades;i++){const x=-1.3+i*.72,lit=i<ACC.trades;o(CYL,[x,.05,2.75],[.17,.05,.17],{k:DARK,l:.4});o(CYL,[x,.20,2.75],[.05,.14,.05],{k:METAL,l:.1,c:ST});o(BALL,[x,.46,2.75],.155,{k:GLASS,l:lit?.9:.05,c:lit?C.trading:[.3,.4,.5]});if(lit)o(BALL,[x,.46,2.75],.085,{k:LIGHT,l:1.5,c:mix(C.trading,[1,1,1],.35)})}
 o(RBOX,[.14,.025,2.75],[1.95,.025,.26],{k:METAL,l:.1,a:.02,c:ST})}

// ---- Devices: this PC, his phone, and the encrypted line between them
const LAP=[-1.95,0,.1],PHO=[2.15,0,.5],RELAY=[.25,3.35,-1.1],Ql=qA([0,1,0],.30),Qp=qA([0,1,0],-.34),devLine=[add(LAP,[0,2.15,-.5]),[-1.6,3.6,-1],[-.7,3.5,-1.1],RELAY],devLine2=[RELAY,[1.1,3.4,-1.1],[2.2,3.3,-.5],add(PHO,[0,2.55,0])];
{const o=on(4),P=PLACE[4];for(const[p,w,d]of[[LAP,1.75,1.25],[PHO,.85,.75]]){o(RBOX,add(p,[0,.03,.15]),[w,.03,d],{k:DARK,l:.6,a:.025,q:p===LAP?Ql:Qp})}const L=(v)=>add(LAP,qR(Ql,v)),Ph=v=>add(PHO,qR(Qp,v));
 o(RBOX,L([0,.13,.55]),[1.42,.055,.92],{k:METAL,l:.2,a:.05,q:Ql,c:[.70,.76,.95]});for(let i=0;i<4;i++)for(let j=0;j<11;j++)o(RBOX,L([-1.12+j*.224,.195,.16+i*.19]),[.092,.014,.075],{k:DARK,l:.35,a:.010,q:Ql,c:[.5,.6,1]});o(RBOX,L([0,.19,1.13]),[.42,.006,.23],{k:METAL,l:.1,a:.005,q:Ql,c:[.6,.66,1]});
 const qs=qM(Ql,qA([1,0,0],-.24));o(RBOX,L([0,1.13,-.60]),[1.42,.96,.04],{k:METAL,l:.2,a:.035,q:qs,c:[.70,.76,.95]});o(RBOX,L([0,1.135,-.553]),[1.34,.88,.012],{k:SCREEN,l:1,a:.010,q:qs,c:C.memories});
 const qp=qM(Qp,qA([1,0,0],-.12));o(RBOX,Ph([0,1.32,0]),[.62,1.24,.07],{k:METAL,l:.2,a:.065,q:qp,c:[.70,.76,.95]});o(RBOX,Ph([0,1.32,.062]),[.565,1.185,.012],{k:SCREEN,l:1,a:.010,q:qp,c:C.memories});o(CYL,Ph([0,.06,0]),[.55,.05,.4],{k:METAL,l:0});o(RING,Ph([0,.1,0]),[.6,.014,1],{k:LIGHT,l:.6});
 // the relay in his own Supabase project: a closed vault
 o(RING,RELAY,[.62,.060,1],{k:METAL,l:.1,q:RX,c:[.72,.8,1]});o(RING,RELAY,[.53,.018,1],{k:LIGHT,l:1,q:RX});o(RING,RELAY,[.80,.030,1],{k:METAL,l:.2,q:tilt(1.2,.5),spin:.35,c:[.72,.8,1]});o(GEM,RELAY,[.32,.48,.32],{l:.9,spin:.4,c:mix(C.devices,C2.devices,.4)});o(GEM,RELAY,[.13,.26,.13],{k:LIGHT,l:.9,c:C2.devices,spin:-.4});o(CYL,[RELAY[0],RELAY[1]/2-.36,RELAY[2]],[.045,RELAY[1]/2-.36,.045],{k:METAL,l:.1,c:[.72,.8,1]});o(HEX,[RELAY[0],.08,RELAY[2]],[.42,.08,.42],{k:DARK,l:.5});
 for(const c of[devLine,devLine2])for(const w of[0,.05])path(t=>P.w(add(bez(c,t),[0,w,w])),26,C.ice,20,.022,.55,c===devLine?0:.5)}

// ---- Apps: a switchboard. A port per service; the rings around it are how much he trusts it
const appA=i=>lerp(-1.12,1.12,i/(APP.length-1)),appAt=i=>[Math.sin(appA(i))*2.95,1.35+(i%2)*1.45,-Math.cos(appA(i))*2.95+1.0],HUB=[0,1.0,1.15],appQ=i=>qM(qA([0,1,0],-appA(i)),RX);
const TILE=[[1,.30,.34],[.28,.58,1],[1,.62,.22],[.30,.82,.95],[1,.28,.62],[.58,.40,1]];
{const o=on(5),P=PLACE[5],ST=[.92,.80,.78],W=[1,.97,.94];o(HEX,[0,.10,1.15],[.62,.10,.62],{k:DARK,l:.5});o(HEX,[0,.45,1.15],[.36,.30,.36],{k:METAL,l:.1,c:ST});o(CYL,[0,.80,1.15],[.42,.06,.42],{k:DARK,l:.6});o(RING,[0,.88,1.15],[.36,.03,1],{k:LIGHT,l:.9});o(BALL,HUB,.17,{k:LIGHT,l:1.1,c:[1,.62,.42]});o(BALL,HUB,.25,{l:.5,c:C2.apps});
 APP.forEach((a,i)=>{const p=appAt(i),q=qA([0,1,0],-appA(i)),f=v=>add(p,qR(q,v)),c=TILE[i];o(RBOX,p,[.60,.60,.11],{k:GLASS,l:.62,a:.10,q,c});o(RBOX,f([0,0,-.09]),[.66,.66,.06],{k:METAL,l:.1,a:.055,q,c:ST});const w=(m,v,s,x={})=>o(m,f([v[0],v[1],.135+(v[2]||0)]),s,{k:LIGHT,l:.95,c:W,...x,q:x.q?qM(q,x.q):q});
  if(i===0){w(BOX,[0,.24],[.34,.055,.02]);for(let r=0;r<3;r++)for(let k=0;k<4;k++)w(BOX,[-.255+k*.17,.07-r*.155],[.052,.048,.018],{l:r===1&&k===2?1.6:.75})}
  if(i===1){for(const y of[-.22,.22])w(BOX,[0,y],[.36,.022,.018]);for(const x of[-.34,.34])w(BOX,[x,0],[.022,.24,.018]);for(const s of[-1,1])w(BOX,[s*.17,.085],[.215,.022,.018],{q:qA([0,0,1],s*.62)})}
  if(i===2)for(let k=0;k<4;k++)w(BOX,[k===3?-.12:0,.24-k*.16],[k===3?.18:.30,.032,.018]);
  if(i===3){w(RBOX,[0,-.05],[.36,.24,.025],{a:.03});w(RBOX,[-.18,.22],[.17,.05,.022],{a:.02});w(BOX,[0,.10,.03],[.36,.012,.008],{k:DARK,l:0,c:[.1,.3,.4]})}
  if(i===4){for(const x of[-.17,.21]){w(BALL,[x,-.22],[.115,.085,.03]);w(BOX,[x+.095,.03],[.022,.25,.018])}w(BOX,[.115,.27],[.21,.045,.018],{q:qA([0,0,1],.10)})}
  if(i===5){w(RING,[0,0],[.32,.026,1],{q:RX});w(BOX,[0,0],[.32,.018,.014]);w(BOX,[0,0],[.018,.32,.014]);w(RING,[0,0],[.16,.018,1],{q:RX,l:.6})}
  for(let k=0;k<=a.trust;k++)o(BALL,f([-.16*a.trust/2+k*.16,-.76,.02]),.045,{k:LIGHT,l:1,c:C2.apps});
  o(CYL,[p[0],p[1]/2-.36,p[2]],[.055,Math.max(.1,p[1]/2-.30),.055],{k:METAL,l:.1,c:ST});o(HEX,[p[0],.05,p[2]],[.24,.05,.24],{k:DARK,l:.4});const cc=[HUB,[p[0]*.25,p[1]+.4,.4],[p[0]*.8,p[1]+.25,p[2]+1.1],f([0,-.1,.14])].map(P.w);path(t=>bez(cc,t),18,c,5,.030,.40)})}

// ---- the AI model: layers the question passes through, with the tools it can call around it
const toolA=i=>i/TOOL.length*TAU+.35,toolAt=i=>add(MODEL,[Math.cos(toolA(i))*3.9,Math.sin(toolA(i)*2)*.35,Math.sin(toolA(i))*3.9]);
{const G8={g:8},ST=[.74,.76,1];for(let i=0;i<9;i++){const y=(i-4)*.46,r=1.5*Math.sqrt(1-((i-4)/5.6)**2),q=qA([0,1,0],i*.0+Math.PI/4*(i%2?0:0)),c=mix(C2.model,C.model,i/8);put(RBOX,add(MODEL,[0,y,0]),[r,.080,r],{...G8,c:ST,k:i%2?DARK:METAL,l:.5,a:.05,q});put(RBOX,add(MODEL,[0,y+.115,0]),[r*.90,.034,r*.90],{...G8,c,l:.9,a:.025,q});for(const s of[-1,1]){put(BOX,add(MODEL,[s*r,y,0]),[.012,.022,r*.72],{...G8,c,k:LIGHT,l:1});put(BOX,add(MODEL,[0,y,s*r]),[r*.72,.022,.012],{...G8,c,k:LIGHT,l:1})}}
 for(const x of[-1,1])for(const z of[-1,1]){put(CYL,add(MODEL,[x*1.02,0,z*1.02]),[.06,2.25,.06],{...G8,c:ST,k:METAL,l:.1})}put(CYL,MODEL,[.09,2.55,.09],{...G8,c:C.ice,k:LIGHT,l:.9});put(GEM,add(MODEL,[0,2.75,0]),[.22,.34,.22],{...G8,c:C2.model,l:1,spin:.6});
 put(RBOX,add(MODEL,[0,-2.55,0]),[1.55,.10,1.55],{...G8,c:C.model,k:DARK,l:.7,a:.05});put(RING,MODEL,[3.9,.045,1],{...G8,c:ST,k:METAL,l:.2});put(RING,add(MODEL,[0,.05,0]),[3.9,.014,1],{...G8,c:C2.model,k:LIGHT,l:.7});
 TOOL.forEach((_,i)=>{const p=toolAt(i),q=qA([0,1,0],-toolA(i)+Math.PI/2);put(RBOX,p,[.44,.13,.36],{...G8,c:ST,k:DARK,l:.6,a:.06,q});put(RBOX,add(p,[0,.13,0]),[.34,.035,.26],{...G8,c:mix(C2.model,C.model,i/5),l:.8,a:.025,q})})}
// ---- him: his voice as a ring of light
for(let i=0;i<72;i++){const a=i/72*TAU;put(BOX,add(YOU,[Math.cos(a)*1.45,.04,Math.sin(a)*1.45]),[.028,.42,.028],{g:9,c:C.you,k:BARS,l:.85,a,q:qA([0,1,0],-a)})}put(BALL,add(YOU,[0,.34,0]),.17,{g:9,c:[.75,.92,1],k:LIGHT,l:.9});put(RING,add(YOU,[0,.03,0]),[1.45,.012,1],{g:9,c:C.you,k:LIGHT,l:.5});put(QUAD,add(YOU,[0,.03,0]),[2.2,2.2,1],{g:9,c:C.you,k:2,l:.35,q:RX});
// ---- the question's way: him, the Mind, the model, its tools, and back
const ROUTE={up:arc(add(YOU,[0,.34,0]),[0,0,0],1.6),out:arc([0,0,0],add(MODEL,[0,0,0]),3.4),home:arc(add(MODEL,[0,0,0]),[0,0,0],-1.6),down:arc([0,0,0],add(YOU,[0,.34,0]),-1.4)};
[['up',10],['out',11],['home',12],['down',13]].forEach(([k,g])=>{for(let i=0;i<2;i++)path(t=>add(bez(ROUTE[k],t),mul([Math.sin(t*9+i*3),Math.cos(t*9+i*3),0],.06*Math.sin(t*Math.PI))),40,k==='up'||k==='out'?C.you:C.model,g,.034,i?.22:.5,0)});
TOOL.forEach((_,i)=>path(t=>add(mix(MODEL,toolAt(i),t),[0,Math.sin(t*Math.PI)*.35,0]),14,C.model,14+Math.min(i,4),.028,.30,0));
// ---- the Workshop: ask for something out loud and Atlas builds it here, in 3D, to turn and take apart
const MAKE=[{n:'Solar system',w:'Built from your question'},{n:'A volcano',w:'Change the pressure and it answers'},{n:'A folding phone',w:'Designed by talking, step by step'}],SUN=[0,2.55,0],PLANET=[['Mercury',.62,.055,[.74,.70,.66],4.1],['Venus',.90,.090,[1,.80,.52],3.0],['Earth',1.22,.100,[.26,.62,1],2.2],['Mars',1.55,.075,[1,.40,.24],1.7],['Jupiter',2.12,.235,[1,.70,.48],1.0],['Saturn',2.72,.190,[.98,.84,.58],.72]];
{const o=on(6),ST=[.70,.86,.90];for(const[y,r,k]of[[.06,2.35,DARK],[.17,2.12,METAL],[.28,1.92,DARK]])o(CYL,[0,y,0],[r,.055,r],{k,l:.5,c:k===METAL?ST:C.workshop});o(RING,[0,.35,0],[1.78,.045,1],{k:LIGHT,l:.95});o(RING,[0,.35,0],[1.25,.018,1],{k:LIGHT,l:.5,c:C2.workshop});o(QUAD,[0,.37,0],[2.0,2.0,1],{k:2,l:.55,q:RX});
 for(let i=0;i<6;i++){const a=i/6*TAU+.4,x=Math.cos(a),z=Math.sin(a),q=qA([0,1,0],-a);o(RBOX,[x*2.22,.42,z*2.22],[.12,.36,.20],{k:METAL,l:.1,a:.04,q,c:ST});o(RBOX,[x*2.08,.78,z*2.08],[.22,.05,.16],{k:DARK,l:.6,a:.03,q:qM(q,qA([0,0,1],.35))});o(BALL,[x*1.92,.86,z*1.92],.055,{k:LIGHT,l:1.3,c:C2.workshop});path(t=>P6([lerp(x*1.92,x*.35,t),lerp(.86,1.55+.5*Math.sin(t*3),t),lerp(z*1.92,z*.35,t)]),8,mix(C.workshop,C2.workshop,.5),21,.030,.16)}
 // his table: two panels that show what can be changed
 for(const s of[-1,1]){const q=qA([0,1,0],PLACE[6].yaw*0+s*.5);o(RBOX,[s*2.95,.55,1.15],[.10,.50,.10],{k:METAL,l:.1,a:.03,c:ST});o(RBOX,[s*2.95,1.15,1.15],[.52,.34,.035],{k:METAL,l:.1,a:.03,c:ST,q:qM(q,qA([1,0,0],-.35))});o(RBOX,add([s*2.95,1.15,1.15],qR(qM(q,qA([1,0,0],-.35)),[0,0,.036])),[.48,.30,.008],{k:SCREEN,l:.9,a:.006,c:C.workshop,q:qM(q,qA([1,0,0],-.35))})}}
function P6(v){return PLACE[6].w(v)}
// ---- the World: a globe of light with the places Atlas knows from what he told it
const SHAPE=[[[72,-160],[70,-140],[69,-115],[68,-95],[62,-93],[58,-94],[55,-82],[52,-80],[59,-78],[62,-74],[58,-66],[52,-56],[47,-60],[45,-65],[41,-71],[35,-76],[30,-81],[25,-81],[30,-85],[29,-94],[22,-98],[18,-95],[21,-88],[16,-88],[9,-83],[8,-78],[12,-87],[16,-96],[20,-105],[25,-110],[31,-115],[37,-122],[47,-124],[55,-131],[60,-146],[56,-160],[62,-166],[67,-164]],
 [[12,-72],[10,-62],[5,-52],[-1,-49],[-5,-36],[-12,-38],[-23,-42],[-29,-49],[-35,-54],[-39,-62],[-46,-67],[-54,-68],[-52,-74],[-40,-74],[-28,-71],[-18,-71],[-12,-77],[-4,-81],[2,-79],[8,-77]],
 [[36,-6],[37,10],[33,12],[31,20],[32,31],[27,34],[20,37],[12,43],[11,51],[2,46],[-6,39],[-15,40],[-24,35],[-30,31],[-34,26],[-34,18],[-22,14],[-12,13],[-1,9],[4,9],[6,1],[5,-8],[12,-17],[21,-17],[29,-11]],
 [[36,-9],[43,-9],[44,-1],[48,-4],[51,3],[54,9],[57,10],[55,20],[60,28],[60,22],[66,24],[63,18],[56,14],[59,6],[64,11],[70,20],[71,28],[67,41],[69,55],[73,70],[77,100],[73,115],[73,140],[70,160],[69,178],[62,178],[60,164],[52,157],[60,160],[59,150],[54,137],[47,139],[43,132],[38,128],[35,127],[40,122],[37,118],[31,122],[23,117],[21,109],[12,109],[9,105],[13,100],[2,103],[8,98],[16,97],[22,91],[16,82],[8,78],[15,74],[22,70],[25,62],[27,57],[24,54],[30,48],[23,59],[17,55],[13,45],[21,39],[29,34],[31,34],[37,36],[36,30],[38,26],[41,29],[41,36],[44,38],[46,33],[45,29],[40,24],[37,22],[42,19],[45,13],[38,16],[42,12],[44,9],[42,3],[37,-1]],
 [[-12,131],[-12,136],[-17,140],[-11,142],[-19,147],[-27,153],[-37,150],[-39,146],[-35,138],[-32,133],[-34,123],[-35,117],[-26,113],[-21,115],[-17,122]],
 [[83,-35],[80,-18],[71,-22],[65,-40],[60,-44],[66,-53],[76,-68],[80,-65]],[[58,-5],[57,-2],[52,1],[50,-4],[54,-3]],[[55,-8],[54,-6],[52,-7],[52,-10]],[[45,142],[41,141],[35,140],[34,132],[36,136],[41,140]],[[-13,49],[-17,50],[-25,47],[-24,44],[-16,45]],[[5,96],[0,104],[-6,106],[-3,102]],[[6,117],[1,118],[-4,115],[1,109]],[[-1,132],[-3,141],[-8,146],[-8,140]],[[-35,173],[-41,176],[-46,169],[-42,172]],[[18,121],[14,124],[7,126],[10,123]]];
const inside=(la,lo,P)=>{let c=false;for(let i=0,j=P.length-1;i<P.length;j=i++){const[a,b]=P[i],[d,e]=P[j];if((b>lo)!==(e>lo)&&la<(d-a)*(lo-b)/(e-b)+a)c=!c}return c},GR=2.35,GC=[0,3.05,0],GY=(()=>{const P=PLACE[7],v=qR([-P.q[0],-P.q[1],-P.q[2],P.q[3]],P.dir);return Math.atan2(v[0],v[2])})()+.10;
/** A place on the globe, turned so that Europe faces him; [up]: how far above the surface. */
const geo=(la,lo,up=0)=>{const a=la*Math.PI/180,b=lo*Math.PI/180+GY-.05,r=GR+up,c=Math.cos(a),v=[Math.sin(b)*c*r,Math.sin(a)*r,Math.cos(b)*c*r],q=qA([Math.cos(GY),0,-Math.sin(GY)],.50);return add(GC,qR(q,v))};
const CITY=[{n:'You',w:'Home, 14 degrees and rain',la:51.5,lo:-.1},{n:'Mum, in Leeds',w:'You call on Sundays',la:53.8,lo:-1.5},{n:'Ada, in Lisbon',w:'There until January',la:38.7,lo:-9.1},{n:'Your trip in February',w:'London to Lisbon, 4 days',la:45.5,lo:-6.5}];
{const o=on(7),P=PLACE[7],ST=[.74,.82,.94],{r}=dice(41);o(BALL,GC,GR-.03,{k:PAINT,l:.0,a:0,c:[.030,.075,.26]});
 for(let la=-80;la<=84;la+=2.6){const n=Math.max(4,Math.round(360*Math.cos(la*Math.PI/180)/2.6));for(let k=0;k<n;k++){const lo=-180+k/n*360+(la*7%3);if(!SHAPE.some(S=>inside(la,lo,S)))continue;const hot=Math.abs(la)<24?1:0;pt(P.w(geo(la,lo,.012)),mix(mix(C2.world,[.55,1,.80],r()*.6),[.98,.92,.62],hot*.22),2.3+r()*1.1,23,3)}}
 for(const la of[-60,-30,0,30,60])path(t=>P.w(geo(la,t*360-180,.004)),60,mix(C.world,C.ice,.3),23,.010,la?.12:.22,-9);for(let lo=-180;lo<180;lo+=30)path(t=>P.w(geo(t*170-85,lo,.004)),30,mix(C.world,C.ice,.3),23,.008,.10,-9);
 // its stand: a tilted cradle on a stepped foot
 for(const[y,q,k]of[[.07,1.35,DARK],[.20,1.08,METAL],[.33,.82,DARK]])o(CYL,[0,y,0],[q,.065,q],{k,l:.55,c:k===METAL?ST:C.world});o(CYL,[0,.52,0],[.20,.16,.20],{k:METAL,l:.1,c:ST});o(RING,[0,.42,0],[.74,.028,1],{k:LIGHT,l:.9,c:C2.world});
 const m=qM(qA([0,1,0],GY),qM(qA([0,0,1],.40),RX));o(RING,GC,[GR+.22,.070,1],{k:METAL,l:.1,q:m,c:ST});o(RING,GC,[GR+.145,.016,1],{k:LIGHT,l:.8,q:m,c:C.world});o(RING,GC,[GR+.52,.030,1],{k:METAL,l:.1,q:tilt(.10,.12),c:ST});for(let k=0;k<24;k++){const a=k/24*TAU,v=qR(tilt(.10,.12),[Math.cos(a)*(GR+.52),0,Math.sin(a)*(GR+.52)]);o(BOX,add(GC,v),[k%6?.02:.045,k%6?.045:.085,k%6?.02:.045],{k:k%6?DARK:LIGHT,l:.8,c:C.ice})}
 const fly=(a,b,h,c,w)=>path(t=>{const la=lerp(a.la,b.la,t),lo=lerp(a.lo,b.lo,t);return P.w(geo(la,lo,.03+Math.sin(t*Math.PI)*h))},22,c,23,w,.8);fly(CITY[0],CITY[2],.42,[1,.95,.80],.040);fly(CITY[0],CITY[1],.14,C2.world,.030)}
into=moving;
