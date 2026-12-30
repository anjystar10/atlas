// ---------------------------------------------------------------- the brain: two halves full of folds, a small back part, a stem
const unb=s=>{const b=atob(s),u=new Uint8Array(b.length);for(let i=0;i<b.length;i++)u[i]=b.charCodeAt(i);return u};
const MIND=[.15,.35,0],FOLD=.34,YOU=[2.45,-6.35,0];
// where each kind lives, on both halves: seed point (z is how far out to the side) and pull
const SEED=[[-4.3,.9,1.2,1.0],[.6,2.7,2.3,.96],[2.2,-.55,3.2,1.0],[-1.3,-2.3,2.9,.98],[4.7,.0,1.2,1.0],[-2.0,3.2,1.2,1.0],[-1.9,.35,3.1,1.12],[3.0,2.5,1.9,.97]];
const lobeAt=(x,y,z)=>{z=Math.abs(z);const u=.28*Math.sin(x*2.1+y*1.3)+.2*Math.sin(z*2.7-y*2.3+1);let a=0,b=0,da=9e9,db=9e9;for(let i=0;i<8;i++){const s=SEED[i],d=Math.hypot(x+u*.5-s[0],y+u*.4-s[1],(z-s[2])*.85)*s[3];if(d<da){db=da;b=a;da=d;a=i}else if(d<db){db=d;b=i}}return[a,b,clamp(.5-(db-da)/.30,0,.5)]};
const SHELL=(()=>{const parts=[],mk=(raw,c,f,flip,amp,lobe)=>{const{d,ix}=ico(f),n=d.length/3,r=new Uint16Array(unb(raw[0]).buffer),h=unb(raw[1]),P=new Float32Array(n*3),N=new Float32Array(n*3),I=new Uint16Array(ix);
  for(let i=0;i<n;i++){const t=r[i]/65535*8+(h[i]/255-.8)*amp;P[i*3]=c[0]+d[i*3]*t;P[i*3+1]=c[1]+d[i*3+1]*t;P[i*3+2]=(c[2]+d[i*3+2]*t)*flip}
  if(flip<0)for(let i=0;i<I.length;i+=3){const q=I[i+1];I[i+1]=I[i+2];I[i+2]=q}
  for(let i=0;i<I.length;i+=3){const a=I[i]*3,b=I[i+1]*3,e=I[i+2]*3,ux=P[b]-P[a],uy=P[b+1]-P[a+1],uz=P[b+2]-P[a+2],vx=P[e]-P[a],vy=P[e+1]-P[a+1],vz=P[e+2]-P[a+2],x=uy*vz-uz*vy,y=uz*vx-ux*vz,z=ux*vy-uy*vx;for(const q of[a,b,e]){N[q]+=x;N[q+1]+=y;N[q+2]+=z}}
  let s=0;const w=c;{const a=I[0]*3;s=N[a]*(P[a]-w[0])+N[a+1]*(P[a+1]-w[1])+N[a+2]*(P[a+2]-w[2]*flip)}s=s<0?-1:1;if(s<0)for(let i=0;i<I.length;i+=3){const q=I[i+1];I[i+1]=I[i+2];I[i+2]=q}
  const buf=new ArrayBuffer(n*20),F=new Float32Array(buf),B=new Int8Array(buf),U=new Uint8Array(buf);
  for(let i=0;i<n;i++){const x=N[i*3]*s,y=N[i*3+1]*s,z=N[i*3+2]*s,l=Math.hypot(x,y,z)||1;N[i*3]=x/l;N[i*3+1]=y/l;N[i*3+2]=z/l;F.set([P[i*3],P[i*3+1],P[i*3+2]],i*5);for(let k=0;k<3;k++)B[i*20+12+k]=Math.round(N[i*3+k]*127);
   const L=lobe>=0?[lobe,lobe,0]:lobeAt(P[i*3],P[i*3+1],P[i*3+2]);U[i*20+16]=h[i];U[i*20+17]=L[0];U[i*20+18]=L[1];U[i*20+19]=L[2]*510}
  parts.push({buf,I,P,N,h,U,n})};
 mk(BAKED.L,HC,FQ,1,FOLD,-1);mk(BAKED.R,HC,FQ,-1,FOLD,-1);mk(BAKED.C,CC,FC,1,.20,8);
 // the stem
 {const nu=26,nv=30,n=(nu+1)*(nv+1),buf=new ArrayBuffer(n*20),F=new Float32Array(buf),B=new Int8Array(buf),U=new Uint8Array(buf),I=[];for(let j=0;j<=nv;j++)for(let i=0;i<=nu;i++){const t=j/nv,a=i/nu*TAU,c=bez([[.9,-1.2,0],[1.35,-2.6,0],[1.75,-3.7,0],[2.3,-5.5,0]],t),fl=.5+.5*Math.cos(a*11),r=lerp(.86,.20,Math.pow(t,.62))*(1+.045*fl)+.17*Math.exp(-Math.pow((t-.42)*9,2)),k=(j*(nu+1)+i);F.set([c[0]+Math.cos(a)*r,c[1]+Math.cos(a)*r*.25,c[2]+Math.sin(a)*r],k*5);B[k*20+12]=Math.cos(a)*123;B[k*20+13]=20;B[k*20+14]=Math.sin(a)*123;U[k*20+16]=90+fl*165;U[k*20+17]=U[k*20+18]=8;if(i<nu&&j<nv)I.push(k,k+1,k+nu+1,k+1,k+nu+2,k+nu+1)}parts.push({buf,I:new Uint16Array(I),stem:1})}
 return parts})();

// ---- every thing gets its own fold to sit on
const SIZE=[.30,.235,.24,.30,.27,.265,.215,.235,.20],SPOT=NODE.map(()=>null),HUB=[],SKIN=[];
{const lists=KIND.map(()=>[]);SHELL.forEach((s,pi)=>{if(s.stem)return;const f=pi===1?-1:1;for(let i=0;i<s.n;i++){const x=s.P[i*3],y=s.P[i*3+1],z=s.P[i*3+2],k=s.U[i*20+17];if(i%9===0)SKIN.push([x,y,z,s.N[i*3],s.N[i*3+1],s.N[i*3+2],k]);if(s.h[i]<(pi===2?170:225)||s.U[i*20+19]>60||s.N[i*3+1]<-.72||pi<2&&Math.abs(z)<.62&&y<2.2)continue;if(pi===2&&(x<2.4||y>-1.75))continue;
  const O=pi===2?[x-CC[0],(y-CC[1])*1.6,z*.8]:[x-HC[0],(y-HC[1])*1.5,z-HC[2]*f*.8];const o=norm(O);lists[k].push([x,y,z,...norm([s.N[i*3]*.35+o[0],s.N[i*3+1]*.35+o[1],s.N[i*3+2]*.35+o[2]]),f])}});
 KIND.forEach((K,k)=>{const L=lists[k],mine=NODE.filter(n=>n.k===k),n=mine.length,D=new Float32Array(L.length).fill(9e9),got=[];let c=0;const R=dice(k+3);for(let i=0;i<L.length;i++)L[i].j=R.r();c=Math.floor(R.r()*L.length);
  for(let q=0;q<n;q++){got.push(L[c]);let b=-1,m=c;for(let i=0;i<L.length;i++){const d=(L[i][0]-L[c][0])**2+(L[i][1]-L[c][1])**2+(L[i][2]-L[c][2])**2;if(d<D[i])D[i]=d;const v=D[i]*(.72+.28*L[i].j);if(v>b){b=v;m=i}}c=m}
  got.sort((a,b)=>(a[2]>0)-(b[2]>0)||a[0]*.8+a[1]*.6-b[0]*.8-b[1]*.6);mine.forEach((x,i)=>SPOT[x.id]=got[i]);
  const s=[0,0,0,0,0,0];let m=0;for(const g of got)if(g[2]>0||k===8){for(let i=0;i<6;i++)s[i]+=g[i];m++}HUB.push({p:s.slice(0,3).map(v=>v/m),n:norm(s.slice(3))})});
 // what the demo touches sits on the side you see first
 const eye=norm([-.42,.38,1]),seen=g=>dot(g.slice(3,6),eye)+(g[2]>0?.4:0),busy=new Set([...USED.flatMap(u=>u[1]),GOLDN]),taken=[];for(const id of busy){const k=NODE[id].k;let best=id,bv=-9;for(const n of NODE)if(n.k===k&&(!busy.has(n.id)||n.id===id)&&!taken.includes(n.id)){let v=seen(SPOT[n.id]);for(const t of taken){const d=len(sub(SPOT[t].slice(0,3),SPOT[n.id].slice(0,3)));if(d<1.3)v-=(1.3-d)*1.3}if(v>bv){bv=v;best=n.id}}[SPOT[id],SPOT[best]]=[SPOT[best],SPOT[id]];taken.push(id)}}
const scaleOf=n=>SIZE[n.k]*(n.job?.72:n.big?1.18:1)*(n.k===4?.82+.5*Math.min(1,n.v):1)*(1+Math.min(.42,Math.max(0,n.L.length-3)*.035));
const HOME=NODE.map(n=>{const g=SPOT[n.id],s=scaleOf(n);return add(g.slice(0,3),mul(g.slice(3,6),s*(n.k===0||n.k===4?.45:.80)))});

// ---------------------------------------------------------------- shapes, one per kind. Row: position, normal, what it is made of, distance from the edge
const GLASS=0,LIGHT=1,METAL=2,FACE=3,shapes=lo=>{let o,mat=0;const T=v=>v;let tf=T,tn=T;
 const v=(p,n,e=1)=>{o.push(...tf(p),...tn(n),mat,e)},face=ps=>{const c=mul(ps.reduce(add),1/ps.length),n=norm(cross(sub(ps[1],ps[0]),sub(ps[2],ps[0])));ps.forEach((p,i)=>{v(c,n,1);v(p,n,0);v(ps[(i+1)%ps.length],n,0)})};
 const at=(c,s,q,f)=>{if(typeof s==='number')s=[s,s,s];const a=tf,b=tn;tf=p=>add(c,q?qR(q,X.map(i=>p[i]*s[i])):X.map(i=>p[i]*s[i]));tn=n=>{const m=norm(X.map(i=>n[i]/s[i]));return q?qR(q,m):m};f();tf=a;tn=b};
 const box=()=>{for(const[a,s]of[[0,1],[0,-1],[1,1],[1,-1],[2,1],[2,-1]]){const b=(a+1)%3,c=(a+2)%3,w=(u,z)=>{const p=[0,0,0];p[a]=s;p[b]=u*s;p[c]=z;return p};face([w(-1,-1),w(1,-1),w(1,1),w(-1,1)])}};
 const pr=(y0,r0,y1,r1,m=6)=>{for(let i=0;i<m;i++){const a=i/m*TAU,b=(i+1)/m*TAU,P=(t,y,r)=>[Math.cos(t)*r,y,Math.sin(t)*r];if(r1<.01)face([P(b,y0,r0),P(a,y0,r0),[0,y1,0]]);else if(r0<.01)face([[0,y0,0],P(a,y1,r1),P(b,y1,r1)]);else face([P(b,y0,r0),P(a,y0,r0),P(a,y1,r1),P(b,y1,r1)])}};
 const gem=()=>{pr(-1,0,-.5,1);pr(-.5,1,.45,1);pr(.45,1,1,0)};
 const grid=(nu,nv,f)=>{for(let i=0;i<nu;i++)for(let j=0;j<nv;j++){const w=(a,b)=>{const q=f(a/nu,b/nv);v(q.slice(0,3),q.slice(3))};w(i,j);w(i+1,j);w(i+1,j+1);w(i,j);w(i+1,j+1);w(i,j+1)}};
 const ball=(a=14,b=9)=>grid(lo?6:a,lo?4:b,(u,w)=>{const x=u*TAU,y=(w-.5)*Math.PI,p=[Math.cos(x)*Math.cos(y),Math.sin(y),Math.sin(x)*Math.cos(y)];return[...p,...p]});
 const dome=()=>grid(lo?7:14,lo?2:5,(u,w)=>{const x=u*TAU,y=w*Math.PI/2,p=[Math.cos(x)*Math.cos(y),Math.sin(y),Math.sin(x)*Math.cos(y)];return[...p,...p]});
 const ring=(r,a=26,b=6)=>grid(lo?12:a,lo?3:b,(u,w)=>{const x=u*TAU,y=w*TAU,n=[Math.cos(x)*Math.cos(y),Math.sin(x)*Math.cos(y),Math.sin(y)];return[Math.cos(x)+n[0]*r,Math.sin(x)+n[1]*r,n[2]*r,...n]}); // faces the viewer
 const cyl=(m=18)=>{if(lo)m=10;grid(m,1,(u,w)=>{const a=u*TAU;return[Math.cos(a),w*2-1,Math.sin(a),Math.cos(a),0,Math.sin(a)]});for(const y of[1,-1])grid(m,1,(u,w)=>[Math.cos(u*TAU)*w,y,Math.sin(u*TAU)*w,0,y,0])};
 // a box with round corners seen from the front: [w,h,d], corner radius
 const tile=(w,h,d,r,front)=>{const n=lo?8:20,pt=t=>{const a=t*TAU,cx=Math.sign(Math.cos(a))*(w-r),cy=Math.sign(Math.sin(a))*(h-r);return[cx+Math.cos(a)*r,cy+Math.sin(a)*r]};const P=[];for(let i=0;i<n;i++)P.push(pt((i+.5)/n));const b=.06,m0=mat;for(let i=0;i<n;i++){const p=P[i],q=P[(i+1)%n],e=norm([q[1]-p[1],p[0]-q[0],0]),k=1-b/Math.min(w,h);const a=[...p,-d],c=[...q,-d],f=[...q,d-b],g=[...p,d-b],p2=[p[0]*k,p[1]*k,d],q2=[q[0]*k,q[1]*k,d],bn=norm(add(e,[0,0,1]));
   for(const x of[a,c,f,a,f,g])v(x,e);for(const x of[g,f,q2,g,q2,p2])v(x,bn,.0);mat=front??m0;for(const x of[[0,0,d],p2,q2])v(x,[0,0,1],x[0]||x[1]?0:1);mat=m0;for(const x of[[0,0,-d],c,a])v(x,[0,0,-1])}};
 const mesh=f=>{o=[];mat=0;f();return new Float32Array(o)},m=k=>mat=k,rx=a=>qA([1,0,0],a),rz=a=>qA([0,0,1],a);
 return[
  mesh(()=>{m(GLASS);at([0,.35,0],[.40,1.05,.40],0,gem);at([.42,-.12,.12],[.22,.62,.22],rz(-.52),gem);at([-.36,-.18,.18],[.20,.52,.20],rz(.55),gem);at([.02,-.2,-.38],[.17,.45,.17],rx(-.6),gem)}),          // memory: a crystal
  mesh(()=>{m(GLASS);at([0,.12,0],1,0,()=>tile(.98,.68,.20,.34));at([-.42,-.68,0],[.24,.34,.13],rz(.5),()=>pr(-1,0,.5,1,4));m(LIGHT);for(const x of[-.42,0,.42])at([x,.12,.21],[.125,.125,.07],0,()=>ball(10,6))}), // chat: a speech bubble
  mesh(()=>{m(METAL);at([0,0,0],[.80,.80,.80],0,()=>ring(.17));m(FACE);at([0,0,0],[.80,.16,.80],rx(Math.PI/2),()=>cyl(22));m(LIGHT);at([0,.21,.20],[.055,.27,.03],0,box);at([.17,.03,.20],[.19,.05,.03],0,box);m(GLASS);for(const s of[-1,1])at([s*.52,.86,0],[.29,.22,.24],rz(-s*.62),()=>ball(10,6));m(METAL);for(const s of[-1,1])at([s*.48,-.86,0],[.07,.17,.07],rz(s*.5),box)}), // reminder: an alarm clock
  mesh(()=>{m(GLASS);at([0,.22,0],1,0,()=>tile(.74,.56,.50,.22,FACE));m(LIGHT);for(const s of[-1,1])at([s*.29,.27,.51],[.115,.17,.04],0,box);at([0,-.06,.51],[.17,.03,.03],0,box);at([0,1.20,0],.115,0,()=>ball(10,6));m(METAL);at([0,.95,0],[.035,.2,.035],0,box);for(const s of[-1,1])at([s*.80,.22,0],[.09,.19,.19],0,box);at([0,-.62,0],[.46,.26,.34],0,()=>pr(-1,1.15,1,.8,8));m(LIGHT);at([0,-.62,.30],[.1,.1,.08],0,()=>ball(8,5))}), // bot: a small robot
  mesh(()=>{m(METAL);at([0,0,0],[.86,.86,.86],0,()=>ring(.13));m(GLASS);at([0,0,0],[.36,.52,.36],0,gem);m(LIGHT);for(let i=0;i<3;i++){const a=i/3*TAU+.52;at([Math.cos(a)*.86,Math.sin(a)*.86,0],.17,0,()=>ball(8,5))}}), // a bot's job: a ring with three steps
  mesh(()=>{m(GLASS);at([0,-.55,0],[.52,.45,.52],0,box);at([0,.24,0],[.38,.34,.38],0,box);at([0,.86,0],[.24,.28,.24],0,box);m(LIGHT);at([0,1.38,0],[.035,.25,.035],0,box);for(const[y,s]of[[-.10,.54],[.58,.40]])at([0,y,0],[s,.03,s],0,box)}), // trade: a tower
  mesh(()=>{m(GLASS);tile(.86,.86,.18,.30,FACE)}), // app: a tile, its sign is drawn on the face
  mesh(()=>{m(METAL);at([.16,.10,-.20],[.60,.80,.025],0,box);m(GLASS);at([.07,.04,-.08],[.62,.82,.025],0,box);m(FACE);at([-.04,-.04,.04],[.64,.84,.03],0,box)}), // file: sheets of paper
  mesh(()=>{m(GLASS);at([0,.48,0],.44,0,()=>ball(16,10));at([0,-.86,0],[.80,.76,.50],0,dome);m(LIGHT);at([0,-.10,0],[.36,.36,.36],rx(Math.PI/2),()=>ring(.10,20,5))}), // person: head and shoulders
  mesh(()=>{for(let i=0;i<3;i++){const y=.56-i*.56,w=[.98,.74,.88][i];m(GLASS);at([w-.98+.16,y,0],[w-.02,.17,.17],0,box);m(LIGHT);at([-1.02,y,0],[.13,.13,.13],0,()=>ball(8,5))}}), // log: lines, one under the other
  mesh(()=>{m(GLASS);box()}),mesh(()=>{m(METAL);cyl()}),mesh(()=>{m(LIGHT);ring(.012,64,4)}),mesh(()=>{m(GLASS);ball(24,16)}),mesh(()=>{m(LIGHT);box()})]},MESH=shapes(0),FAR=shapes(1).slice(0,10);
const BOX=10,CYL=11,RING=12,BALL=13,BAR=14;

// ---------------------------------------------------------------- the doors: four far places that open later
const DOOR=[{n:'City',a:-.80,c:[.10,.62,1.],t:'Every project as a building, with bots on the streets.'},{n:'Factory',a:-.47,c:[1.,.33,.12],t:'Watch a bot’s work move down the line, step by step.'},{n:'Globe',a:.47,c:[.10,.88,.56],t:'Your trips, people and weather, where they really are.'},{n:'Workshop',a:.80,c:[.82,.26,1.],t:'Ask for anything and Atlas builds it in 3D.'}],prop=MESH.map(()=>[]);
{const R=dice(9),q=[0,0,0];DOOR.forEach((D,i)=>{const far=36,o=[Math.sin(D.a)*far,i%3?-27.5:-20,-Math.cos(D.a)*far];D.p=add(o,[0,3.4,0]);const b=(m,p,s,l=.5)=>prop[m].push([...add(o,p),...(typeof s==='number'?[s,s,s]:s),10+i/10,l]);
  b(RING+0,[0,0,0],[3.0,3.0,3.0],-1.1);b(RING,[0,0,0],[2.45,2.45,2.45],-.5);b(CYL,[0,-.14,0],[2.9,.12,2.9],.1);
  if(i===0)for(let k=0;k<26;k++){const x=(k%6-2.5)*.72,z=(Math.floor(k/6)-2)*.8,h=(.35+R.r()*1.0)*(1.9-Math.hypot(x,z)*.42);if(h>.15)b(BOX,[x,h,z],[.24,h,.24],.6);if(k===14)b(BAR,[x,h*2+.4,z],[.03,.4,.03],1)}
  if(i===1){for(let k=0;k<3;k++){b(BOX,[-1.1+k*.85,.55,0],[.40,.55,1.0],.6);b(BOX,[-1.1+k*.85+.2,1.25,0],[.18,.16,1.0],1)}for(let k=0;k<3;k++){b(CYL,[1.35,1.35-k*.28,-.8+k*.75],[.17,1.35-k*.28,.17],.5);b(BALL,[1.35,2.95-k*.5,-.8+k*.75],[.16,.16,.16],1.1)}b(BAR,[0,.06,1.6],[2.0,.05,.16],1)}
  if(i===2){b(BALL,[0,2.1,0],[1.45,1.45,1.45],.8);for(const r of[1.95,2.15])b(RING,[0,2.1,0],[r,r,r],r>2?-.6:.9);b(CYL,[0,.35,0],[.35,.4,.35],.4)}
  if(i===3){b(BOX,[0,.35,0],[1.5,.10,.8],.4);for(const s of[-1,1])b(BOX,[s*1.25,.14,0],[.1,.2,.7],.3);b(BALL,[0,1.75,0],[.62,.62,.62],1.1);b(RING,[0,1.75,0],[1.05,1.05,1.05],1.2);b(RING,[0,1.75,0],[1.3,1.3,1.3],-.8);b(BOX,[-1.7,1.5,-.4],[.08,1.5,.08],.4);b(BOX,[-.9,2.95,-.4],[.85,.07,.07],.6)}})}

// ---------------------------------------------------------------- nerve bundles. Row: six points of a smooth curve, two colours, phase, kinds, strength
const STR=[],SR=dice(77),gather=(id,k)=>{const h=HUB[NODE[id].k].p,s=SPOT[id][2]<0?-1:1,b=NODE[id].k===8?[h[0],h[1],s*.7]:[h[0],h[1],h[2]*s];return add(mul(b,k),mul(MIND,1-k))};
const jit=a=>[(SR.r()-.5)*a,(SR.r()-.5)*a,(SR.r()-.5)*a],inward=(id,d)=>sub(HOME[id],mul(SPOT[id].slice(3,6),d));
const toMind=id=>{const g=gather(id,.60),h=gather(id,.27),e=norm(sub(h,MIND)),tw=cross(e,[0,1,0]);return[HOME[id],mix(inward(id,.75),g,.45),add(g,jit(.34)),add(add(h,mul(tw,.35)),jit(.34)),add(add(MIND,mul(e,.55)),jit(.3)),add(MIND,mul(e,.12))]};
const between=(a,b)=>{const A=SPOT[a],B=SPOT[b],same=NODE[a].k===NODE[b].k&&A[2]*B[2]>0;if(same){const m=mix(HOME[a],HOME[b],.5),i=norm(sub(m,MIND)),d=len(sub(HOME[a],HOME[b]))*.35;return[HOME[a],inward(a,d*.8),sub(mix(HOME[a],HOME[b],.35),mul(i,d)),sub(mix(HOME[a],HOME[b],.65),mul(i,d)),inward(b,d*.8),HOME[b]]}
 const ga=gather(a,.74),gb=gather(b,.74),m=mix(ga,gb,.5),o=sub(m,MIND),l=len(o),push=l<2?mul(norm(add(o,[0,.7,A[2]>0?.35:-.35])),(2-l)*.75):[0,0,0],j=jit(.30);return[HOME[a],mix(inward(a,.8),add(ga,push),.55),add(add(ga,push),j),add(add(gb,push),j),mix(inward(b,.8),add(gb,push),.55),HOME[b]]};
const strand=(P,ca,cb,ph,ka,kb,s)=>[...P.flat(),...ca,...cb,ph,ka,kb,s];
{for(const n of NODE)STR.push(...strand(toMind(n.id),KIND[n.k].c,mix(KIND[n.k].c,[.8,.86,1],.55),SR.r(),n.k,9,.62));for(const[a,b]of LINK)STR.push(...strand(between(a,b),KIND[NODE[a].k].c,KIND[NODE[b].k].c,SR.r(),NODE[a].k,NODE[b].k,1))
 // loose threads under the stem, and threads that run up through it
 for(let i=0;i<34;i++){const a=i*2.4,r=.10+SR.r()*.1,R=.5+SR.r()*1.9,p=[2.3,-5.5,0],c=KIND[8].c;STR.push(...strand([[2.0,-4.6,0],add(p,[Math.cos(a)*r,0,Math.sin(a)*r]),add(p,[Math.cos(a)*r*2,-.55,Math.sin(a)*r*2]),add(YOU,[Math.cos(a)*R*.5,.35,Math.sin(a)*R*.5]),add(YOU,[Math.cos(a)*R*.8,.05,Math.sin(a)*R*.8]),add(YOU,[Math.cos(a)*R,0,Math.sin(a)*R])],[.55,.7,1],[.3,.5,1],SR.r(),8,9,.55))}
 for(let i=0;i<26;i++){const j=jit(.5);STR.push(...strand([[2.2,-5.2,0],[1.9,-4,0],add([1.5,-3,0],j),add([1.0,-1.6,0],j),add([.5,-.6,0],j),MIND],[.5,.68,1],[.85,.9,1],SR.r(),9,9,.7))}}
const SF=28,SFAR=18,upStem=[YOU,[2.4,-5.4,0],[1.95,-3.9,0],[1.35,-2.3,0],[.6,-.7,0],MIND];

// ---- the Mind: a star with fine threads, and dust that gives the dark some depth
const PTS=[],pt=(p,c,s,k)=>PTS.push(...p,...c,s,k,SR.r());
{const{r,g}=dice(7),W=[.95,.97,1],dirs=[];for(const s of[1,-1]){dirs.push([[s,0,0],.92],[[0,s,0],.92],[[0,0,s],.8]);for(const a of[1,-1])dirs.push([norm([s,a,0]),.62],[norm([s,0,a]),.5],[norm([0,s,a]),.5])}
 for(let i=0;i<1100;i++){const[d,l]=dirs[i%dirs.length],t=r()**1.7,w=.15*(1-t)**1.6+.006;pt(X.map(k=>d[k]*t*l+g()*w),mix(W,[.45,.5,1],t*.9),1.5+r()*1.8,0)}
 for(let i=0;i<150;i++){const d=norm([g(),g(),g()]),l=.5+r()*.9,q=norm([g(),g(),g()]),b=(r()-.5)*.8,f=t=>add(MIND,X.map(k=>d[k]*l*1.25*t+q[k]*b*t*t));STR.push(...strand([0,.2,.4,.6,.8,1].map(f),[.9,.93,1],[.4,.45,1],r(),9,9,.75));pt(sub(f(1),MIND),W,1.6+r()*1.6,2)}
 for(let i=0;i<300;i++){const d=norm([g(),g()*.7,g()]),R=8+r()*20;pt(mul(d,R),mix([.45,.5,1],[1,.6,.9],r()),1+r()*1.6,3)}}
