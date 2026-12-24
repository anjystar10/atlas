// ---------------------------------------------------------------- state
const $=i=>document.getElementById(i),view=$('view'),cv=$('c'),query=new URLSearchParams(location.search);
let still=matchMedia('(prefers-reduced-motion: reduce)').matches;matchMedia('(prefers-reduced-motion: reduce)').addEventListener('change',e=>{still=e.matches;wake()});
const GOLD=[1,.68,.20],idx=id=>PLACE.findIndex(p=>p.id===id);
const STATE={
 calm:{w:'Ready',level:0,flare:.25,glow:.62,act:.42,lead:[.45,.5,1]},listening:{w:'Listening',level:1,flare:.35,glow:.80,act:.30,lead:[.35,.8,1]},
 thinking:{w:'Thinking',level:.10,flare:1.1,glow:.95,act:.24,lead:[.62,.42,1]},speaking:{w:'Speaking',level:1,flare:.6,glow:.95,act:.36,lead:[.5,.65,1]},
 working:{w:'A bot is working',level:.05,flare:.45,glow:.70,act:.22,lead:[.25,.75,1]},needs:{w:'Needs you',level:.03,flare:.3,glow:.70,act:.16,lead:[1,.70,.28],gold:1}};
let st='calm',at='home',sel=-1,W=1,H=1,T=20,since=0,placeT=0,asked=-1,gateOpen=0,say=['Good evening.',''],hint=10,answered='';
const cur={level:0,flare:.25,glow:.4,lead:[.45,.5,1],act:new Float32Array(24),gold:new Float32Array(24),head:new Float32Array(24).fill(-1),vis:new Float32Array(24).fill(1),dim:new Float32Array(24).fill(1),b0:-1,b1:6,sx:0,sy:0,ray:1};
const voice=x=>{const a=Math.sin(x*1.1)+Math.sin(x*.47)*.5;return clamp((a+.5)*1.5)*(.35+.65*Math.abs(Math.sin(x*7.3)*Math.sin(x*4.1+1)))};

// ---- a question's journey, step by step
const TRIP=[[0,'Your question reaches Atlas'],[1.4,'Atlas adds what it remembers about you'],[2.2,'On its way to the AI model'],[3.6,'Thinking'],[4.4,'Searching the web'],[6.4,'Reading a page'],[8.4,'Writing the answer'],[9.4,'The answer comes back'],[11.6,'']];
function trip(){const q=asked;if(q<0)return null;const h={},M=[0,0,0],e=(a,b)=>smooth(a,b,q);let p=null,tool=-1,think=0;const D=1.75;
 h.up=q<1.4?e(0,1.4):D;h.out=q<2.2?-1:q<3.6?e(2.2,3.6):D;h.home=q<9.4?-1:q<10.6?e(9.4,10.6):D;h.down=q<10.6?-1:e(10.6,11.6);
 if(q<1.4)p=bez(ROUTE.up,h.up);else if(q<2.2)p=M;else if(q<3.6)p=bez(ROUTE.out,h.out);else if(q<9.4){p=MODEL;for(const[t0,k]of[[4.4,0],[6.4,1]])if(q>=t0&&q<t0+2){const u=q<t0+1.2?e(t0,t0+.7):1-e(t0+1.3,t0+2);tool=k;h['t'+k]=u;p=add(mix(MODEL,toolAt(k),u),[0,Math.sin(u*Math.PI)*.35,0])}think=tool<0?1:.45}
 else if(q<10.6)p=bez(ROUTE.home,h.home);else p=bez(ROUTE.down,h.down);
 return{h,p,tool,think,text:TRIP.filter(x=>x[0]<=q).pop()[1],done:q>=11.6}}

// ---------------------------------------------------------------- the camera: one continuous flight
const cam={pos:[0,9.5,37],look:[0,-.4,0],vel:[0,0,0],yaw:0,pitch:0,vy:0,vp:0,zoom:1,z:1,mx:0,my:0,px:0,py:0,fov:.66,roll:0,fly:null,eye:[0,9.5,37],last:[0,9.5,37],R:[1,0,0,0,1,0,0,0,1]};
const wide=()=>at==='home'||at==='map';
function pose(where){const asp=W/H;if(where==='map'){const k=Math.max(1,1.7/asp);return{pos:[0,45*k,27*k],look:[0,-3.5,-6.4]}}
 if(where==='home'){const k=Math.max(1,1.62/asp)*(st==='needs'?1.17:1);return{pos:[0,13.2*k,37*k],look:[0,.1,-2.5]}}
 if(where==='ask'){const k=Math.max(1,1.5/asp);return{pos:add([0,1,-1],mul([19.2,5.9,15.4],k)),look:[0,.75,-.6]}}
 const P=PLACE[idx(where)],k=Math.max(1,1.62/asp);let look=add(P.p,[0,P.ly,0]),d=P.d*k,a=itemAt(where,sel);if(a&&sel>=0){look=mix(look,a,.22);d*=.93}
 return{pos:add(look,add(mul(P.dir,d),[0,P.h,0])),look}}
function fly(where,quick){const from={pos:cam.pos.slice(),look:cam.look.slice(),vel:cam.vel.slice()},to=pose(where);
 // what he turned by hand becomes the starting point, so nothing jumps
 const o=orbit(from.pos,from.look);from.pos=o;cam.yaw=cam.pitch=cam.vy=cam.vp=0;cam.zoom=1;cam.z=1;cam.pos=o;
 const d=len(sub(to.pos,from.pos));if(still){cam.pos=to.pos;cam.look=to.look;cam.fly=null;cam.vel=[0,0,0];wake();return}
 const m=mix(from.pos,to.pos,.5),r=len(m),out=r<13?mul(norm(add(m,[.01,2.5,2])),(13-r)*1.15):[0,0,0],side=mul(norm(cross(sub(to.pos,from.pos),[0,1,0])),d*.09*(to.pos[0]>=from.pos[0]?1:-1));
 cam.fly={from,to,t:0,T:quick?.9:1.55+Math.min(1.5,d*.036),out:add(out,quick?[0,0,0]:side),k:quick?0:Math.min(1,d/22),dir:to.pos[0]>=from.pos[0]?1:-1};wake()}
function orbit(p,l){const v=sub(p,l),r=len(v)*cam.z,y=Math.atan2(v[0],v[2])+cam.yaw,b=clamp(Math.asin(clamp(v[1]/len(v),-1,1))+cam.pitch,at==='home'?-.1:.06,1.42);return add(l,[Math.sin(y)*Math.cos(b)*r,Math.sin(b)*r,Math.cos(y)*Math.cos(b)*r])}
function moveCam(dt){const f=cam.fly;let kick=0,roll=0;
 if(f){f.t+=dt;const s=clamp(f.t/f.T),s2=s*s,s3=s2*s,e=s3*(10-15*s+6*s2),v=f.T*(s-6*s3+8*s2*s2-3*s2*s3),b=16*s2*(1-s)*(1-s),p=X.map(i=>lerp(f.from.pos[i],f.to.pos[i],e)+f.from.vel[i]*v+f.out[i]*b),l=clamp(s*1.22),le=l*l*l*(10-15*l+6*l*l);
  cam.vel=mul(sub(p,cam.pos),1/Math.max(dt,.004));cam.pos=p;cam.look=mix(f.from.look,f.to.look,le);kick=b*f.k;roll=Math.sin(s*TAU)*.05*f.k*f.dir;if(s>=1){cam.fly=null;cam.vel=[0,0,0];cam.pos=f.to.pos;cam.look=f.to.look}}
 if(!drag){cam.yaw+=cam.vy;cam.pitch+=cam.vp;cam.vy*=Math.exp(-dt*5);cam.vp*=Math.exp(-dt*5)}cam.pitch=clamp(cam.pitch,-.5,.9);
 cam.z+=(cam.zoom-cam.z)*(1-Math.exp(-dt*7));cam.px+=(cam.mx-cam.px)*(1-Math.exp(-dt*3));cam.py+=(cam.my-cam.py)*(1-Math.exp(-dt*3));
 const y0=cam.yaw,p0=cam.pitch,m=at==='home'?1:.55;if(!still){cam.yaw+=(Math.sin(T*.13)*.10+cam.px*.10)*m;cam.pitch+=(Math.sin(T*.09)*.035+cam.py*.05)*m}
 cam.eye=orbit(cam.pos,cam.look);cam.yaw=y0;cam.pitch=p0;cam.fov=.66+kick*.20;cam.roll=roll;cam.warp=kick;
 const sx=wide()?(st==='needs'?.5*190/W*2:0):.5*344/W*2,k=1-Math.exp(-dt*2.6);cur.sx=still?sx:lerp(cur.sx,sx,k);const sy=at==='home'?.03:at==='map'?.0:.05;cur.sy=still?sy:lerp(cur.sy,sy,k)}
let VP=new Float32Array(16),tan=[1,1];
function matrix(){const z=norm(sub(cam.eye,cam.look)),up=[Math.sin(cam.roll),Math.cos(cam.roll),0],x=norm(cross(up,z)),y=cross(z,x),E=cam.eye,f=1/Math.tan(cam.fov/2),a=W/H,n=.3,q=160;tan=[a/f,1/f];cam.R=[...x,...y,...z];
 const V=[x[0],y[0],z[0],0,x[1],y[1],z[1],0,x[2],y[2],z[2],0,-dot(x,E),-dot(y,E),-dot(z,E),1],P=[f/a,0,0,0,0,f,0,0,-cur.sx,-cur.sy,(q+n)/(n-q),-1,0,0,2*q*n/(n-q),0];
 for(let c=0;c<4;c++)for(let r=0;r<4;r++){let s=0;for(let k=0;k<4;k++)s+=P[k*4+r]*V[c*4+k];VP[c*4+r]=s}}
const px=p=>{const w=VP[3]*p[0]+VP[7]*p[1]+VP[11]*p[2]+VP[15];return[((VP[0]*p[0]+VP[4]*p[1]+VP[8]*p[2]+VP[12])/w*.5+.5)*W,(.5-(VP[1]*p[0]+VP[5]*p[1]+VP[9]*p[2]+VP[13])/w*.5)*H,w]};

// ---------------------------------------------------------------- what moves (a small list, rebuilt each frame)
const planetAt=k=>{const[,R,,,v]=PLANET[k],t=T*v*.16+k*2.3;return add(SUN,qR(tilt(.16,.08),[Math.cos(t)*R,0,Math.sin(t)*R]))};
function qOf(x,y,z){const t=x[0]+y[1]+z[2];let q;if(t>0){const s=Math.sqrt(t+1)*2;q=[(y[2]-z[1])/s,(z[0]-x[2])/s,(x[1]-y[0])/s,s/4]}else if(x[0]>y[1]&&x[0]>z[2]){const s=Math.sqrt(1+x[0]-y[1]-z[2])*2;q=[s/4,(y[0]+x[1])/s,(z[0]+x[2])/s,(y[2]-z[1])/s]}else if(y[1]>z[2]){const s=Math.sqrt(1+y[1]-x[0]-z[2])*2;q=[(y[0]+x[1])/s,s/4,(z[1]+y[2])/s,(z[0]-x[2])/s]}else{const s=Math.sqrt(1+z[2]-x[0]-y[1])*2;q=[(z[0]+x[2])/s,(z[1]+y[2])/s,s/4,(x[1]-y[0])/s]}return q}
const rod=(a,b,r,o)=>{const d=sub(b,a),l=len(d),y=mul(d,1/l),x=norm(cross(y,Math.abs(y[1])>.9?[1,0,0]:[0,1,0]));put(CYL,mix(a,b,.5),[r,l/2,r],{k:LIGHT,...o,q:qOf(x,y,cross(x,y))})};
const spline=(xs,p)=>{p=clamp(p,0,xs.length-1);const i=Math.min(xs.length-2,p|0);return lerp(xs[i],xs[i+1],smooth(0,1,p-i))};
const laneX=(b,p)=>spline([-2.1,...BOT[b].plan.map((_,i)=>gateX(b,i)),b?gateX(b,5)+.5:3.15],p+1);
const MSG=[['A reminder',0],['Your OK',1],['A photo',1],['A bot’s report',0]];
let msg=null,order=null,face=Q0;
function live(){for(const a of moving)a.length=0;const R=cam.R;face=qOf(R.slice(0,3),R.slice(3,6),R.slice(6,9));
 const glow=(p,s,c,g,l=1)=>put(QUAD,p,[s,s,1],{k:2,c,g,l,q:face}),near=i=>at===PLACE[i].id||cam.fly||wide();
 // the question itself
 const tr=trip();if(tr&&tr.p&&!tr.done){put(GEM,tr.p,[.20,.26,.20],{g:22,c:[.85,.95,1],k:LIGHT,l:1.5,spin:2});glow(tr.p,1.5,tr.h.home>0?C.model:C.you,22,1.3)}
 if(tr&&tr.tool>=0){const p=toolAt(tr.tool);put(RING,p,[.58,.02,1],{g:22,c:C.ice,k:LIGHT,l:1.3,q:tilt(.0,.0)});glow(p,1.3,C.you,22,.7)}
 if(tr&&tr.think){const n=((T*2.2)%1)*9;for(let i=0;i<9;i++){const d=Math.abs(((i-n+13.5)%9)-4.5)*-1+4.5,y=(i-4)*.46,r=1.5*Math.sqrt(1-((i-4)/5.6)**2);put(RBOX,add(MODEL,[0,y+.115,0]),[r*.91,.038,r*.91],{g:22,c:mix(C2.model,C.model,i/8),k:LIGHT,a:.025,l:tr.think*clamp(d/4.5)**3*1.3})}}
 // Reminders
 if(near(1)){const o=on(1),c=[0,RY,0];REM.forEach((m,i)=>{const p=remAt(m),hot=i===Math.max(0,sel)&&(at==='reminders'||i===0),s=m.alarm?.15:.11;o(m.alarm?GEM:BALL,p,hot?s*1.45:s,{k:m.alarm?GLASS:LIGHT,l:hot?1.5:.75,spin:m.alarm?.6:0,c:hot?[1,.62,.82]:C.reminders});if(hot){o(RING,p,[.34,.014,1],{k:LIGHT,l:1.1,q:RQ[m.ring]});rod(PLACE[1].w([0,RY,0]),PLACE[1].w(p),.013,{g:1,c:C.reminders,l:.9});glow(PLACE[1].w(p),1,C.reminders,1,.9)}})}
 // Bots
 if(near(2)){const o=on(2),busy=st==='working'||st==='needs';LANE.forEach((L,b)=>{const run=b===1?st==='working':b===0?st==='working'||st==='needs':1,x=-2.75;
  const Hd=HEAD(b),bl=still?1:Math.max(.12,1-Math.max(0,Math.sin(T*.9+b*2.1)-.985)*66),wait=st==='needs'&&b===0,ec=wait?GOLD:mix(C.bots,[1,1,1],.25),lk=still?0:Math.sin(T*.5+b*1.7)*.05;for(const s of[-1,1])o(RBOX,add(Hd,qR(fq,[s*.135+lk,.02,.402])),[.052,(run?.085:.030)*bl,.014],{k:LIGHT,l:run?1.5:.7,a:.012,q:fq,c:ec});if(run)o(BOX,add(Hd,qR(fq,[lk,-.115,.402])),[.07,.010,.010],{k:LIGHT,l:.9,q:fq,c:ec});o(BALL,add(Hd,qR(fq,[0,.62,0])),.055,{k:LIGHT,l:run?1.5:.5,c:ec});
  if(BOT[b].loop){const a=T*.22;const p=[loopC[0]+Math.cos(a)*loopR,L.y,loopC[2]+Math.sin(a)*loopR];o(GEM,p,[.10,.14,.10],{l:1,spin:1});glow(PLACE[2].w(p),.7,C.bots,2,.6);const g=[loopC[0]-loopR,L.y,loopC[2]];o(RING,g,[.34,.026,1],{k:LIGHT,l:.8,q:RX});return}
  const p=b?cur.b1:cur.b0;BOT[b].plan.forEach((_,i)=>{const gx=gateX(b,i),done=p>i+.6,now=run&&Math.abs(p-i)<=.6,isGate=BOT[b].gate===i;const l=now?1.35:done?.85:.17;
   if(isGate){const go=gateOpen,w=.62,h=.66,gold=st==='needs'&&go<.5,c=gold?GOLD:C.bots,y=L.y+.06;for(const z of[-w,w]){o(RBOX,[gx,y,L.z+z],[.11,h+.12,.09],{k:METAL,l:.1,a:.03,c:gold?[1,.86,.62]:[.62,.74,.92]});o(BOX,[gx,y,L.z+z*.85],[.05,h,.010],{k:LIGHT,l:gold?1.4:l,c})}for(const v of[-h,h])o(RBOX,[gx,y+v*1.08,L.z],[.12,.075,w+.12],{k:DARK,l:gold?1.2:l,a:.03,c});
     if(gold){for(const s of[-1,1])o(QUAD,[gx,y,L.z+s*w*.5*(1+go)],[w*.5*(1-go),h,1],{k:1,c:GOLD,l:.95,q:qA([0,1,0],Math.PI/2)});glow(PLACE[2].w([gx,y,L.z]),2.3,GOLD,2,.42)}else o(QUAD,[gx,y,L.z],[w,h,1],{k:0,l:.30*(1-go),q:qA([0,1,0],Math.PI/2)})}
   else{o(RING,[gx,L.y+.08,L.z],[.47,.062,1],{k:METAL,l:.1,q:RZ,c:[.62,.74,.92]});o(RING,[gx,L.y+.08,L.z],[.405,.020,1],{k:LIGHT,l:l*1.05,q:RZ,c:done?mix(C.bots,C2.bots,.35):C.bots})}});
  if(p>-.9){const q=[laneX(b,p),L.y,L.z];o(GEM,q,[.15,.20,.15],{l:busy&&run?1.5:.6,c:[.55,.92,1],spin:run?1.4:.2});if(run)glow(PLACE[2].w(q),1.15,C.bots,2,1);if(p>-.5)rod(PLACE[2].w([-2.2,L.y,L.z]),PLACE[2].w(q),.014,{g:2,c:C.bots,l:run?.8:.35})}})}
 // Trading: an order that is too big meets the doorway
 if(at==='trading'&&order!==null){const u=order,o=on(3),x=u<1.3?lerp(-5.2,PORTAL-.42,smooth(0,1.3,u)):lerp(PORTAL-.42,-5.0,smooth(2.3,3.7,u)),h=260*USD,fade=smooth(0,.4,u)*(1-smooth(3.0,3.7,u));if(fade>.02)o(BOX,[x,h/2+.05,.25],[.30*fade,h/2*fade,.30*fade],{k:6,l:.55*fade,c:[.80,.84,1],a:14});
  if(u>1.2&&u<3){const f=1-smooth(1.7,3,u);o(QUAD,[PORTAL,3.7,.25],[.72,.45,1],{k:0,l:.9*f,c:C.ice,q:qA([0,1,0],Math.PI/2)});o(BOX,[PORTAL,200*USD+.05,.25],[.06,.06,.78],{k:LIGHT,l:.95*f,c:C.ice})}}
 // Devices: a message is closed in its own box before it leaves
 if(near(4)&&msg){const u=msg.t,b=msg.m[1],A=b?devLine2.slice().reverse():devLine,B=b?devLine.slice().reverse():devLine2,p=u<1.5?bez(A,smooth(0,1.5,u)):u<2.2?RELAY:bez(B,smooth(2.2,3.7,u)),w=PLACE[4].w(p);msg.p=w;const o=on(4),k=smooth(0,.35,u)*(1-smooth(3.6,3.95,u));o(BOX,p,[.24*k+.001,.17*k+.001,.17*k+.001],{l:1.2,c:C.you,q:qA([0,1,0],T)});glow(w,1.1*k+.01,C.devices,4,1)}
 // Memories: the chosen one and what it is linked to
 if(near(0)&&at==='memories'){const i=sel<0?MEM.length-1:sel,p=PLACE[0].w(memAt(i));on(0)(GEM,memAt(i),[.25,.62,.25],{l:1.5,c:[.86,.76,1],spin:.5});glow(p,1.5,C.memories,0,1);for(const j of linked(i)){const q=PLACE[0].w(memAt(j));rod(p,q,.014,{g:0,c:C.ice,l:.8});glow(q,.75,C.ice,0,.7)}}
 // Workshop: what he asked for, built from light
 if(near(6)){const o=on(6),P=PLACE[6],m=at==='workshop'?Math.max(0,sel):0,up=at==='workshop'?smooth(0,1.6,placeT):1;
  if(m===0){o(BALL,SUN,.36*up,{k:LIGHT,l:1.5,c:[1,.80,.42]});glow(P.w(SUN),2.1*up,[1,.62,.24],21,1.1);PLANET.forEach(([,R,r,c],k)=>{o(RING,SUN,[R*up,.007,1],{k:LIGHT,l:.42,q:tilt(.16,.08),c:mix(C.workshop,C.ice,.4)});const p=mix(SUN,planetAt(k),up);o(BALL,p,r*1.15*up,{k:PAINT,l:.55,a:k>3?1:.4,c:c.map(v=>v**1.6),spin:.5});if(k===5){o(RING,p,[.33*up,.024,1],{k:METAL,l:.2,c:[1,.88,.66],q:tilt(.5,.2)});o(RING,p,[.42*up,.014,1],{k:METAL,l:.2,c:[.9,.76,.56],q:tilt(.5,.2)})}if(k===2){const a=T*1.6;o(BALL,add(p,[Math.cos(a)*.2,.03,Math.sin(a)*.2]),.028,{k:LIGHT,l:.8,c:[.9,.92,1]})}})}
  else if(m===1){const n=11,b=[0,1.05,0];for(let i=0;i<n;i++){const t=i/n,r=lerp(1.72,.36,Math.pow(t,.62))*up;o(CYL,[0,b[1]+t*2.0,0],[r,.093,r],{k:i%2?DARK:GLASS,l:i%2?.30:.25,c:mix([.42,.22,.30],[1,.40,.16],t*.7),q:qA([0,1,0],i)})}o(CYL,[0,3.10,0],[.30*up,.03,.30*up],{k:LIGHT,l:1.6,c:[1,.46,.12]});glow(P.w([0,3.25,0]),1.9*up,[1,.36,.10],21,1.2);
   for(let i=0;i<46;i++){const s=(i*.618+T*.42)%1,a=i*2.4,v=.35+((i*37)%17)/17*.95,x=Math.cos(a)*v*s*1.25,z=Math.sin(a)*v*s*1.25,y=3.15+2.5*s*(1.25-.35*v)-3.1*s*s;if(y>1.0)o(BALL,[x*up,y,z*up],.050*(1-s*.55),{k:LIGHT,l:1.7*(1-s*.7),c:mix([1,.74,.30],[1,.20,.08],s)})}
   for(let i=0;i<4;i++){const a=i*1.57+.5;for(let k=0;k<9;k++){const t=k/9,r=lerp(.36,1.62,t**1.6),w=a+Math.sin(t*5+i)*.22;o(BALL,[Math.cos(w)*r*up,3.05-2.0*t+.07,Math.sin(w)*r*up],[.085,.05,.085],{k:LIGHT,l:1.25*(.55+.45*Math.sin(T*2.2-k*.9)),c:[1,.34,.08]})}}}
  else{const f=still?.5:.5+.5*Math.sin(T*.55),A=lerp(.06,1.5,smooth(0,1,f)),q0=qA([0,1,0],T*.25),C0=[0,2.65,0];for(const s of[-1,1]){const q=qM(q0,qA([0,1,0],s*(Math.PI/2-A))),e=v=>add(C0,qR(q,v));o(RBOX,e([s*.56,0,0]),[.54,1.12,.055],{k:METAL,l:.1,a:.05,q,c:[.80,.86,.95]});o(RBOX,e([s*.56,0,.052]),[.50,1.07,.010],{k:SCREEN,l:1,a:.008,q,c:C.workshop});if(s>0)for(let k=0;k<2;k++)o(CYL,e([.78,.72-k*.36,-.075]),[.13,.035,.13],{k:DARK,l:.6,q:qM(q,RX)})}o(CYL,C0,[.055,1.12,.055],{k:METAL,l:.2,c:C2.workshop});glow(P.w(C0),2.2,C.workshop,21,.35)}}
 // World: a light on every place
 if(near(7)){const o=on(7),P=PLACE[7],c=Math.max(0,sel);CITY.forEach((x,k)=>{if(k===3){const t=(T*.16)%1,p=geo(lerp(CITY[0].la,CITY[2].la,t),lerp(CITY[0].lo,CITY[2].lo,t),.03+Math.sin(t*Math.PI)*.42);o(GEM,p,[.045,.075,.045],{k:LIGHT,l:1.6,c:[1,.95,.82],spin:2});glow(P.w(p),.26,[1,.86,.60],23,.6);return}const p=geo(x.la,x.lo,.02),h=geo(x.la,x.lo,k===1?.30:.13),col=[[.70,.92,1],[1,.52,.74],[1,.78,.46]][k];rod(P.w(p),P.w(h),.012,{g:23,c:col,l:1.1});o(BALL,h,k===c?.065:.045,{k:LIGHT,l:1.7,c:col});glow(P.w(h),k===c?.34:.22,col,23,.55)})}
 // Apps: the port in use
 if(at==='apps'){const i=Math.max(0,sel),p=appAt(i),q=qA([0,1,0],-appA(i));glow(PLACE[5].w(add(p,qR(q,[0,0,.05]))),2.1,TILE[i],5,.75);for(const s of[-1,1]){on(5)(BOX,add(p,qR(q,[s*.70,0,0])),[.020,.70,.05],{k:LIGHT,l:1.2,q,c:mix(TILE[i],[1,1,1],.3)});on(5)(BOX,add(p,qR(q,[0,s*.70,0])),[.70,.020,.05],{k:LIGHT,l:1.2,q,c:mix(TILE[i],[1,1,1],.3)})}}
}
const linked=i=>LINKS.filter(l=>l[0]===i||l[1]===i).map(l=>l[0]===i?l[1]:l[0]);

// ---------------------------------------------------------------- words: labels in the world, and one panel
function itemAt(where,i){const P=PLACE[idx(where)];if(!P||i<0)return null;const p=where==='memories'?memAt(i):where==='reminders'?remAt(REM[i]):where==='bots'?[-.4,LANE[i].y,LANE[i].z]:where==='trading'?[[PLOT[0],1,.25],[PLOT[1],1,.25],[PORTAL,1.8,.25],[.55,1.4,-2.35],[.1,.4,2.75]][i]:where==='workshop'?SUN:where==='world'?geo(CITY[i].la,CITY[i].lo,.05):where==='devices'?[add(LAP,[0,1.1,0]),add(PHO,[0,1.3,0]),RELAY][i]:appAt(i);return P.w(p)}
const count=w=>({memories:MEM,reminders:REM,bots:BOT,trading:[1,2,3,4,5],devices:[1,2,3],apps:APP,workshop:MAKE,world:CITY}[w]||[]).length;
const botNote=b=>b===2?['Next check in 20 minutes']:b===1?(st==='working'?[`Step ${Math.min(6,Math.floor(cur.b1+.4)+1)} of 6`,BOT[1].plan[Math.min(5,Math.floor(cur.b1+.4))]]:['Finished all 6 steps']):st==='needs'?['Waiting for your OK','',1]:st==='working'?['Step 2 of 3',BOT[0].plan[1]]:gateOpen>.5?['Sent. Finished all 3 steps']:['Waiting for new mail'];
function panel(){const i=idx(at),rows=[];let h='',p='',more='';
 if(at==='ask'){h=ASK.n;p='It goes from you to Atlas, on to the AI model you chose, out to any tool it needs, and back to you as the answer.';const t=trip(),q=asked<0?0:asked;for(const[a,n,s]of[[0,'Atlas','Adds your newest 40 memories'],[2.2,'AI model','Gemini, in this sample'],[4.4,'Search the web','Used for this question'],[6.4,'Read a page','Used for this question']])rows.push([n,q>=a&&t?s:'',0,1])}
 else if(i>=0){h=PLACE[i].n;
  if(at==='memories'){p='Each crystal is one thing you asked Atlas to remember. The newest is at the top. The newest 40 go along with every question.';const c=sel<0?MEM.length-1:sel;rows.push([MEM[c],'',0]);for(const j of linked(c).slice(0,3))rows.push([MEM[j],'Shares a word with it',0,j]);more=`${MEM.length} memories. Use the up and down arrows to look through them.`}
  if(at==='reminders'){p='Time as rings around now. The closer the ring, the sooner it is. Crystals ring an alarm; round ones only notify you.';REM.slice(0,5).forEach(m=>rows.push([m.t,m.w]));more=`${REM.length} coming up`}
  if(at==='bots'){p='One machine per bot. Each ring is a step of its plan, and the light is the work moving through.';BOT.forEach((b,k)=>{const n=botNote(k);rows.push([b.n,n.filter(x=>typeof x==='string'&&x).join(': '),n[2]])})}
  if(at==='trading'){p='Towers are what you hold. The walls are your own limits, and nothing gets past them.';rows.push(...ACC.pos.map(x=>[x.s,'$'+x.usd+' held']),['Most in one order','$'+ACC.max.order],['Lost today',`$${ACC.lost}. Trading stops at $${ACC.max.loss}`],['Trades today',`${ACC.trades} of ${ACC.max.trades}`]);more='Practice account, no real money'}
  if(at==='devices'){p='Your PC and phone talk over a private line. Every message is locked before it leaves.';rows.push(['This PC','Online'],['Your phone','Online'],['Your Supabase project','Passes messages on, can’t read them'])}
  if(at==='workshop'){p='Ask for anything and Atlas builds it here in 3D. Turn it, change it, and ask about what you see.';MAKE.forEach(m=>rows.push([m.n,m.w]));more='Try: “Show me a black hole”'}
  if(at==='world'){p='The people, trips and weather Atlas knows about, where they really are.';CITY.forEach(m=>rows.push([m.n,m.w]));more='Only places you told Atlas about'}
  if(at==='apps'){p='One port for each service you connected. It lights up when Atlas uses it. More rings mean Atlas asks you more often.';APP.forEach((a,k)=>rows.push([a.n,(k===0?'In use now. ':'')+TRUST[a.trust]]))}}
 return{h,p,rows,more,c:i<0?C.you:C[PLACE[i].id]}}
let panelKey='';
function paintPanel(){const el=$('info');if(wide()){el.hidden=true;panelKey='';return}const d=panel(),short=st==='needs';const key=JSON.stringify([d,sel,short]);if(key===panelKey)return;const fresh=!panelKey||JSON.parse(panelKey)[0].h!==d.h;panelKey=key;el.hidden=false;el.style.setProperty('--c',`rgb(${mix(d.c,[1,1,1],.35).map(x=>x*255|0)})`);el.replaceChildren();
 const mk=(t,c,x,to=el)=>{const e=document.createElement(t);if(c)e.className=c;e.textContent=x;to.appendChild(e);return e};mk('h2','',d.h);mk('p','',d.p);
 if(!short||at==='bots'){const u=mk('ul','','');d.rows.slice(0,6).forEach(([a,b,g,to],k)=>{const l=mk('li','','',u),x=mk('button','','',l);mk('b','',a,x);if(b)mk('span',g?'g':'',b,x);const mine=at==='memories'?k===0:sel===k;if(at!=='ask')x.setAttribute('aria-pressed',mine);x.onclick=()=>{stopDemo();if(at!=='ask')pick(at==='memories'?(k?to:(sel<0?MEM.length-1:sel)):k)}});if(d.more)mk('p','more',d.more)}
 if(fresh){el.classList.remove('in');void el.offsetWidth;el.classList.add('in')}}
function names(){const L=[],a=(id,p,t,n='',c='',go=null,up=0)=>L.push({id,p,t,n,c,go,up});
 if(wide()){const NOTE=[MEM.length+' memories',REM.length+' coming up','3 bots','2 open, inside your limits','PC and phone online',APP.length+' connected','Ask, and it is built in 3D','3 places you care about'];PLACE.forEach((P,i)=>{const gold=st==='needs'&&i===2;a(P.id,add(P.p,[0,[6.3,3.2,3.4,3.3,4.4,3.9,5.2,6.3][i],0]),P.n,gold?'Needs you':st==='working'&&i===2?'Research bot is working':at==='map'?NOTE[i]:'',gold?'gold':'',P.id)});a('model',add(MODEL,[0,2.7,0]),'AI model','','','ask');a('you',add(YOU,[0,-1.0,1.9]),'You','','','ask');return L}
 if(at==='ask'){const t=trip();a('you',add(YOU,[0,st==='speaking'?2.3:1.3,0]),'You');a('mind',[0,-3.1,0],'Atlas');a('model',add(MODEL,[0,2.75,0]),'AI model');if(t&&t.tool>=0)a('t'+t.tool,add(toolAt(t.tool),[0,-1.1,0]),TOOL[t.tool],'In use');return L}
 const i=idx(at),P=PLACE[i];
 if(at==='memories'){const c=sel<0?MEM.length-1:sel;a('m',P.w(add(memAt(c),[0,.65,0])),MEM[c]);linked(c).slice(0,3).forEach(j=>a('m'+j,P.w(add(memAt(j),[0,.4,0])),MEM[j],'','quiet'))}
 if(at==='reminders'){RINGS.forEach((t,k)=>{const b=[2.25,2.45,2.62,2.72][k];a('r'+k,P.w(add(qR(RQ[k],[Math.cos(b)*RAD[k],0,Math.sin(b)*RAD[k]]),[0,RH[k]+.05,0])),t,'','quiet')});a('now',P.w([0,RY+.55,0]),'Now','','quiet');const m=REM[Math.max(0,sel)];a('s',P.w(add(remAt(m),[0,.35,0])),m.t,m.w+(sel<=0?', next':''))}
 if(at==='bots'){BOT.forEach((b,k)=>{const n=botNote(k);a('b'+k,P.w([-3.45,LANE[k].y+.25,LANE[k].z]),b.n,'','','',1);if(k<2&&(st==='working'&&k===1||st==='working'&&k===0))a('s'+k,P.w([laneX(k,k?cur.b1:cur.b0),LANE[k].y+.55,LANE[k].z]),n[1]||n[0],'','quiet')});if(st==='needs'&&gateOpen<.5)a('g',P.w([gateX(0,2),LANE[0].y+.95,LANE[0].z]),'Only you can open this','','gold')}
 if(at==='trading'){ACC.pos.forEach((x,k)=>a('p'+k,P.w([PLOT[k],x.usd*USD+.25,.25]),x.s,'$'+x.usd));a('f',P.w([PLOT[2],.15,.25]),'Room for one more','','quiet');a('d',P.w([PORTAL-.2,(order>1.2&&order<3.6?4.35:200*USD+.2),.25]),order!==null&&order>1.2&&order<3.6?'$260 order refused':'$200 at most',order!==null&&order>1.2&&order<3.6?'Over your $200 limit':'','quiet');a('l',P.w([1.4,WALLH+.12,-2.35]),'Trading stops here','$40 lost in a day','quiet');a('w',P.w([2.7,ACC.lost/ACC.max.loss*WALLH+.12,-2.35]),'$6 lost today','','quiet');a('n',P.w([.15,.62,2.75]),'2 of 5 trades today','','quiet')}
 if(at==='devices'){a('pc',P.w(add(LAP,[-.1,2.2,-.7])),'This PC');a('ph',P.w(add(PHO,[.1,2.65,0])),'Your phone');a('rl',P.w(add(RELAY,[0,.68,0])),'Your Supabase project');if(msg&&msg.p&&msg.t>.2&&msg.t<3.6)a('ms',add(msg.p,[0,.22,0]),msg.m[0],msg.t>1.5&&msg.t<2.2?'Still locked':'','quiet')}
 if(at==='workshop'){const m=Math.max(0,sel);if(m===0)for(const k of[2,4,5])a('w'+k,PLACE[6].w(add(planetAt(k),[0,PLANET[k][2]+.10,0])),PLANET[k][0],'','quiet');else a('w',PLACE[6].w([0,m===1?4.55:4.35,0]),MAKE[m].n)}
 if(at==='world')CITY.forEach((x,k)=>{if(k===3||k===Math.max(0,sel)||sel<0)a('c'+k,PLACE[7].w(geo(x.la+(k===1?7:k===0?1:k===2?-9:3),x.lo+(k===1?14:k===0?22:k===2?-16:-24),k===3?.45:.10)),x.n,k===Math.max(0,sel)?x.w:'',k===Math.max(0,sel)?'':'quiet')});
 if(at==='apps')APP.forEach((x,k)=>a('a'+k,P.w(add(appAt(k),[0,.62,0])),x.n,k===sel?TRUST[x.trust]:k===0&&sel<0?'In use now':'',k===Math.max(0,sel)?'':'quiet'));
 return L}
const els=new Map();
function labels(){const L=at==='home'&&hint<=0&&st!=='needs'&&st!=='working'&&asked<0?[]:names(),box=$('labels'),seen=new Set(),put=[],flying=cam.fly&&cam.fly.t<cam.fly.T*.72;
 const no=[];if(!$('card').hidden)no.push([28,92,316,cardH]);if(!wide())no.push([0,H-infoH-40,350,infoH+40]);
 for(const n of L){let e=els.get(n.id);if(!e){e=document.createElement('button');e.tabIndex=n.go?0:-1;e.append('',document.createElement('small'));e.firstChild.textContent=n.t;box.appendChild(e);els.set(n.id,e)}
  const key=n.t+'|'+n.n+'|'+n.c;if(e.k!==key){e.k=key;e.firstChild.textContent=n.t;e.lastChild.textContent=n.n;e.lastChild.style.display=n.n?'':'none';e.className='lb '+n.c;e.onclick=()=>{stopDemo();n.go?go(n.go):itemClick(n.id)};e.w=e.offsetWidth;e.h=e.offsetHeight;const i=idx(n.id);e.style.color=n.c||i<0?'':`rgb(${mix(C[n.id],[1,1,1],.62).map(x=>x*255|0)})`}
  seen.add(n.id);const q=px(n.p);let x=q[0]-(n.up?e.w:e.w/2),y=q[1]-e.h;x=clamp(x,8,W-e.w-8);if(at==='map')y=Math.max(y,14);const ok=q[2]>.5&&!flying&&q[0]>-20&&q[0]<W+20&&y>8&&y<H-20&&!no.some(r=>x<r[0]+r[2]&&x+e.w>r[0]&&y<r[1]+r[3]&&y+e.h>r[1]);put.push({e,x,y,ok,w:e.w,h:e.h,n})}
 const shown=put.filter(p=>p.ok).sort((a,b)=>(a.n.c==='quiet')-(b.n.c==='quiet')||a.y-b.y);shown.forEach((p,i)=>{for(const o of shown.slice(0,i)){if(o.ok&&p.x<o.x+o.w+4&&o.x<p.x+p.w+4&&p.y<o.y+o.h&&o.y<p.y+p.h){if(p.n.c==='quiet'&&at!=='ask'&&at!=='trading')p.ok=false;else p.y=p.y<o.y?o.y-p.h:o.y+o.h}}});
 for(const p of put){p.e.classList.toggle('on',p.ok);if(p.ok){const X0=Math.round(p.x),Y0=Math.round(p.y);if(p.e.X!==X0||p.e.Y!==Y0){p.e.X=X0;p.e.Y=Y0;p.e.style.transform=`translate(${X0}px,${Y0}px)`}}}
 for(const[id,e]of els)if(!seen.has(id)){if(e.classList.contains('on')){e.classList.remove('on');e.gone=T+.5}else if(!(e.gone>T)){e.remove();els.delete(id)}}}
let cardH=200,infoH=0;const sized=()=>{cardH=$('card').offsetHeight;infoH=$('info').offsetHeight};new ResizeObserver(()=>{sized();wake()}).observe($('info'));new ResizeObserver(sized).observe($('card'));
function itemClick(id){const n=parseInt(id.slice(1));if(at==='memories')pick(id==='m'?sel:n);else if(at==='bots'&&id[0]==='b')pick(n);else if(at==='apps'||at==='world')pick(n);else if(at==='trading')pick({p0:0,p1:1,d:2,l:3,n:4}[id]??-1);else if(at==='devices')pick({pc:0,ph:1,rl:2}[id]??-1)}
function paint(){const s=STATE[st],t=trip();$('st').textContent=st==='working'?'Research bot is working':s.w;let a=say;if(st==='thinking'&&t)a=[t.text,''];const d=$('say');if(d.children[0].textContent!==a[0])d.children[0].textContent=a[0];if(d.children[1].textContent!==a[1])d.children[1].textContent=a[1];d.className=st==='listening'?'you':'';
 view.classList.toggle('inside',!wide());$('back').hidden=at==='home';$('card').hidden=st!=='needs';paintPanel();for(const b of $('bar').querySelectorAll('[data-s]'))b.setAttribute('aria-pressed',b.dataset.s===st);for(const b of $('bar').querySelectorAll('[data-p]'))b.setAttribute('aria-pressed',b.dataset.p===at)}

// ---------------------------------------------------------------- doing things
const SAY={calm:['Good evening.',''],listening:['“Which laptop should I buy?”',''],thinking:['',''],speaking:['The Swift 16. It lasts all day, and it’s under your $1,000 budget.','From a page it just read'],working:['',''],needs:['','']};
function set(s,words){const was=st;if(s!==st){since=0;hint=Math.max(hint,6)}st=s;say=words||SAY[s];if(s==='thinking')asked=0;else if(s!=='speaking')asked=-1;if(s==='needs'||s==='working'){gateOpen=0;if(s==='working'&&cur.b1>5)cur.b1=1.6;}if(still){cur.b0=s==='needs'?2:s==='working'?1:-1;cur.b1=s==='working'?3:s==='needs'?4:6}if(at==='home'&&(was==='needs')!==(s==='needs'))fly('home',1);paint();wake()}
function go(where){if(where!==at){at=where;if(st==='calm')say=['',''];sel=-1;placeT=0;order=where==='trading'?-2.6:null;msg=null;hint=9;fly(where)}paint();wake()}
function pick(i){const n=count(at);if(!n)return;sel=(i+n)%n;if(at==='trading'&&sel===2)order=0;fly(at,1);paint()}
const MODES=[['calm','Calm','home'],['listening','Listening','home'],['thinking','Thinking','ask'],['speaking','Speaking',''],['working','Bot working','bots'],['needs','Needs you','bots']],ORDER=['ask',...PLACE.map(p=>p.id),'map'];
$('bar').innerHTML='<button id="play">Play demo</button>'+MODES.map(m=>`<button data-s="${m[0]}">${m[1]}</button>`).join('')+'<i></i>'+ORDER.map(p=>`<button data-p="${p}">${p==='ask'?'Question':p==='map'?'Map':PLACE[idx(p)].n}</button>`).join('')+'<em>Mock-up, sample data</em>';
$('bar').onclick=e=>{const b=e.target.closest('button');if(!b)return;if(b.id==='play')return demo();stopDemo();if(b.dataset.s){const m=MODES.find(x=>x[0]===b.dataset.s);set(m[0]);if(m[2])go(m[2])}else{if(b.dataset.p==='ask'&&asked<0)set('thinking');go(b.dataset.p)}};
$('back').onclick=()=>{stopDemo();go('home')};
$('no').onclick=()=>{stopDemo();set('calm',['Okay. I won’t send it.',''])};$('yes').onclick=e=>{if(!e.isTrusted&&!query.has('test'))return;stopDemo();set('working',['Sending it now.','']);cur.b0=2;gateOpen=.51;opening=1};let opening=0;
let tour=null;const stopDemo=()=>{tour=null;$('play').textContent='Play demo'};
const DEMO=[[0,()=>{set('calm');go('map')}],[2.4,()=>go('home')],[4.6,()=>set('listening')],[7.0,()=>{set('thinking');go('ask')}],[20.6,()=>{go('memories');set('calm',['','']);}],[24.4,()=>go('reminders')],[28,()=>go('trading')],[33.0,()=>go('workshop')],[38.4,()=>go('world')],[42.6,()=>{set('working');go('bots')}],[46.4,()=>set('needs')],[50,()=>stopDemo()]];
function demo(){if(tour){stopDemo();return}cam.zoom=1;tour={t:0,i:0};$('play').textContent='Stop demo';wake()}
// mouse, wheel, keys
let drag=null;
cv.addEventListener('pointerdown',e=>{if(e.button)return;cv.setPointerCapture(e.pointerId);drag={x:e.clientX,y:e.clientY,m:0};cam.vy=cam.vp=0;hint=9;wake()});
cv.addEventListener('pointermove',e=>{const r=view.getBoundingClientRect();cam.mx=(e.clientX-r.left)/r.width*2-1;cam.my=(e.clientY-r.top)/r.height*2-1;hint=Math.max(hint,5);if(!drag){if(calmNow())soon();return}const dx=e.clientX-drag.x,dy=e.clientY-drag.y;drag.x=e.clientX;drag.y=e.clientY;drag.m+=Math.hypot(dx,dy);cam.vy=-dx*.0042;cam.vp=dy*.0032;cam.yaw+=cam.vy;cam.pitch=clamp(cam.pitch+cam.vp,-.5,.9);if(drag.m>6&&tour)stopDemo();wake()});
const nearest=(x,y,max)=>{let b=[max,null];for(const P of PLACE){const q=px(add(P.p,[0,1.4,0])),d=Math.hypot(q[0]-x,q[1]-y);if(d<b[0])b=[d,P.id]}const m=px(MODEL),d=Math.hypot(m[0]-x,m[1]-y);if(d<Math.min(b[0],max*.6))b=[d,'ask'];return b[1]};
const up=e=>{if(!drag)return;const m=drag.m;drag=null;wake();if(m>6||e.type!=='pointerup')return;const r=view.getBoundingClientRect(),x=e.clientX-r.left,y=e.clientY-r.top;stopDemo();
 if(wide()){const p=nearest(x,y,H*.17);if(p){if(p==='ask'&&asked<0)set('thinking');go(p)}return}
 const n=at==='ask'?0:count(at);let b=[46,-1];for(let i=0;i<n;i++){const q=px(itemAt(at,i)),d=Math.hypot(q[0]-x,q[1]-y);if(d<b[0])b=[d,i]}if(b[1]>=0)pick(b[1]);else go('home')};
cv.addEventListener('pointerup',up);cv.addEventListener('pointercancel',up);
view.addEventListener('wheel',e=>{e.preventDefault();if(cam.fly&&!still)return;stopDemo();const k=Math.exp(e.deltaY*.0011),z=cam.zoom*k,r=view.getBoundingClientRect();hint=6;if(at==='home'&&z<.72){const p=nearest(e.clientX-r.left,e.clientY-r.top,W);if(p==='ask'&&asked<0)set('thinking');go(p)}else if(at!=='home'&&z>1.45)go('home');else cam.zoom=clamp(z,.5,1.45);wake()},{passive:false});
addEventListener('keydown',e=>{if(e.ctrlKey||e.altKey||e.metaKey)return;const k=e.key,i=ORDER.indexOf(at);if(k==='Escape'){stopDemo();go('home')}else if(k>='1'&&k<='9'||k==='0'){stopDemo();const p=ORDER[k==='0'?9:k-1];if(p==='ask'&&asked<0)set('thinking');go(p)}else if(k==='ArrowRight'||k==='ArrowLeft'){stopDemo();const p=ORDER[(i+(k==='ArrowRight'?1:i<0?0:-1)+ORDER.length)%ORDER.length];if(p==='ask'&&asked<0)set('thinking');go(p)}else if((k==='ArrowDown'||k==='ArrowUp')&&count(at)){stopDemo();const n=count(at),c=at==='memories'&&sel<0?n-1:sel;pick(at==='memories'?c+(k==='ArrowUp'?1:-1):c+(k==='ArrowDown'?1:-1))}else if((k===' '||k==='p')&&e.target.tagName!=='BUTTON')demo();else return;e.preventDefault()});

// ---------------------------------------------------------------- time passing
function step(dt){if(still)cam.eye=orbit(cam.pos,cam.look);const s=STATE[st];since+=dt;placeT+=dt;hint-=dt;if(!still)T+=dt;const e=1-Math.exp(-dt*4.5),snap=still?1:e;
 if(tour){tour.t+=dt;while(tour&&tour.i<DEMO.length&&DEMO[tour.i][0]<=tour.t)DEMO[tour.i++][1]()}
 if(asked>=0&&st==='thinking'){const before=trip().text;asked+=dt;const t=trip();if(t.done)set('speaking');else if(t.text!==before)paint()}
 if(st==='speaking'&&asked>=0&&asked<20)asked+=dt;if(st==='speaking'&&since>7&&!tour)set('calm',['','']);
 const lv=s.level===1?voice(st==='speaking'?T*1.05:T):s.level;cur.level+=(lv-cur.level)*(1-Math.exp(-dt*(s.level===1?16:5)));if(still)cur.level=s.level===1?.4:0;
 const beat=.55+.45*Math.max(0,Math.sin(T*(st==='thinking'?2.3:1.05)))**3;cur.flare+=(s.flare*beat-cur.flare)*e;cur.glow+=(s.glow*(.86+.2*beat)+cur.level*.3-cur.glow)*snap;cur.lead=mix(cur.lead,s.lead,snap);
 const tr=trip(),here=idx(at),hg=here<0?-1:PLACE[here].g,fw=norm(sub(cam.look,cam.eye)),fd=len(sub(cam.look,cam.eye)),before=(p,r)=>here>=0&&!cam.fly&&dot(sub(p,cam.eye),fw)<fd+r,busyG=st==='needs'||st==='working'?2:-1;
 for(let i=0;i<24;i++){let a=s.act,g=0,v=1,d=1;
  const Pg=byG(i);if(Pg){if(st==='thinking'&&i===0&&asked>1&&asked<2.6)a=1;if((st==='working'||st==='needs')&&i===2)a=.8;if(here>=0){a=i===hg?.72:.05;d=i===hg?1:.22;if(i!==hg&&before(Pg.p,2))v=0}else if(wide()&&st!=='calm'&&st!=='speaking')d=i===busyG?1.1:st==='thinking'&&i===0&&asked>1&&asked<2.6?1.1:.42;if(at==='ask'){d=.26;if(i===1||i===2||i===3)v=0}if(st==='needs'&&i===2&&at!=='bots')g=.9}
  if(i===6||i===7){a=st==='thinking'?1:st==='speaking'?.8:.35;g=s.gold?.75:0;d=here>=0?.8:1}
  if(i===8){a=tr&&tr.think?.9:at==='ask'?.35:.15;d=at==='ask'?1:wide()?(asked>=0?1:st==='calm'||st==='speaking'?.8:.42):.16;if(before(MODEL,2))v=0}if(i===9){a=st==='listening'||st==='speaking'?1:.3;d=here>=0?.15:1;if(before(YOU,2))v=0}
  if(i>=10&&i<=18){const h=tr?[tr.h.up,tr.h.out,tr.h.home,tr.h.down,tr.h.t0,tr.h.t1,-1,-1,-1][i-10]??-1:-1;cur.head[i]=tr?(h<0?-.5:h):-1;a=h>=0?1:0;v=(tr||at==='ask')&&here<0?1:0;d=h>=0?1:i>=14?.45:.4}
  if(i===20){a=.5;d=at==='devices'?1:.4}if(i===22)d=1.1;if(i===19)d=1;
  cur.act[i]+=(a-cur.act[i])*snap;cur.gold[i]+=(g-cur.gold[i])*snap;cur.vis[i]+=(v-cur.vis[i])*(still?1:1-Math.exp(-dt*5));cur.dim[i]+=(d-cur.dim[i])*snap}
 const b0=st==='needs'?1.62:st==='working'?(opening?3.2:1):gateOpen>.5?3:-1,b1=st==='working'?null:st==='needs'?4:6;cur.b0+=(b0-cur.b0)*(1-Math.exp(-dt*(opening?1.4:2)));if(b0<0&&cur.b0<-.9)cur.b0=-1;if(b1===null)cur.b1=Math.min(5.4,cur.b1+dt*.24);else cur.b1+=(b1-cur.b1)*(1-Math.exp(-dt*1.6));
 if(opening){gateOpen=Math.min(1,gateOpen+dt);opening+=dt;if(opening>4.2){opening=0;set('calm',['Sent to Ada.','']);gateOpen=1}}
 if(order!==null&&at==='trading'){order+=still?0:dt;if(order>4.2)order=9}
 if(at==='devices'&&!still&&placeT>1.6){if(!msg)msg={t:0,i:0,m:MSG[0]};msg.t+=dt;if(msg.t>4.6){msg.i=(msg.i+1)%MSG.length;msg.m=MSG[msg.i];msg.t=0}}
 cur.ray+=((at==='home'?1:at==='ask'?.75:.42)-cur.ray)*snap;moveCam(dt)}

// ---------------------------------------------------------------- drawing with the graphics chip
let gl=null,G=null,TG=null,draws=0,quality=1,samples=4;
const software=g=>{const x=g.getExtension('WEBGL_debug_renderer_info');return/swiftshader|llvmpipe|software|basic render/i.test(String(g.getParameter(x?x.UNMASKED_RENDERER_WEBGL:g.RENDERER)))};
function program(v,f){const p=gl.createProgram();for(const[t,s]of[[gl.VERTEX_SHADER,v],[gl.FRAGMENT_SHADER,f]]){const h=gl.createShader(t);gl.shaderSource(h,s);gl.compileShader(h);if(!gl.getShaderParameter(h,gl.COMPILE_STATUS))throw Error(gl.getShaderInfoLog(h)||'shader');gl.attachShader(p,h)}gl.linkProgram(p);if(!gl.getProgramParameter(p,gl.LINK_STATUS))throw Error(gl.getProgramInfoLog(p)||'link');const u={};for(let i=0;i<gl.getProgramParameter(p,gl.ACTIVE_UNIFORMS);i++){const n=gl.getActiveUniform(p,i).name;u[n.replace('[0]','')]=gl.getUniformLocation(p,n)}const wb=gl.getUniformBlockIndex(p,'World');if(wb!==gl.INVALID_INDEX)gl.uniformBlockBinding(p,wb,0);return{p,u}}
const attr=(l,n,s,o,each)=>{gl.enableVertexAttribArray(l);gl.vertexAttribPointer(l,n,gl.FLOAT,false,s*4,o*4);if(each)gl.vertexAttribDivisor(l,1)},buffer=(d,use)=>{const b=gl.createBuffer();gl.bindBuffer(gl.ARRAY_BUFFER,b);gl.bufferData(gl.ARRAY_BUFFER,d,use||gl.STATIC_DRAW);return b};
const ROOM=180,scratch=new Float32Array(ROOM*F);
function setup(){TG=null;perf.q=[];perf.ext=gl.getExtension('EXT_disjoint_timer_query_webgl2');const hf=gl.getExtension('EXT_color_buffer_float');G={hdr:!!hf,solid:program(SOLID_V,SOLID_F),land:program(LAND_V,LAND_F),panel:program(SOLID_V,PANEL_F),plat:program(PLAT_V,PLAT_F),line:program(LINE_V,LINE_F),pt:program(PT_V,PT_F),sky:program(TRI_V,SKY_F),blur:program(TRI_V,BLUR_F),comp:program(TRI_V,COMP_F),aa:program(TRI_V,AA_F)};
 const fmt=hf?gl.R11F_G11F_B10F:gl.RGBA8,s=gl.getInternalformatParameter(gl.RENDERBUFFER,fmt,gl.SAMPLES);G.max=s&&s.length?s[0]:0;
 G.mesh=MESH.map((m,i)=>{const v=gl.createVertexArray();gl.bindVertexArray(v);buffer(m);attr(0,3,7,0);attr(1,3,7,3);attr(2,1,7,6);const base=fixed[i].length/F,b=gl.createBuffer();gl.bindBuffer(gl.ARRAY_BUFFER,b);gl.bufferData(gl.ARRAY_BUFFER,(base+ROOM)*F*4,gl.DYNAMIC_DRAW);gl.bufferSubData(gl.ARRAY_BUFFER,0,new Float32Array(fixed[i]));let o=0;[3,3,4,3,4,1].forEach((n,k)=>{attr(3+k,n,F,o,1);o+=n});return{v,b,base,n:m.length/7,live:0}});
 G.ubo=gl.createBuffer();gl.bindBuffer(gl.UNIFORM_BUFFER,G.ubo);gl.bufferData(gl.UNIFORM_BUFFER,block.byteLength,gl.DYNAMIC_DRAW);
 const line=gl.createVertexArray();gl.bindVertexArray(line);buffer(new Float32Array([0,-1,0,1,1,-1,1,1]));attr(0,2,2,0);buffer(new Float32Array(seg));attr(1,3,15,0,1);attr(2,3,15,3,1);attr(3,3,15,6,1);attr(4,4,15,9,1);attr(5,2,15,13,1);
 const point=gl.createVertexArray();gl.bindVertexArray(point);buffer(new Float32Array(pts));attr(0,3,10,0);attr(1,3,10,3);attr(2,4,10,6);
 const plat=gl.createVertexArray();gl.bindVertexArray(plat);const d=[0,0];for(let i=0;i<=72;i++)d.push(Math.cos(-i/72*TAU)*1.002,Math.sin(-i/72*TAU)*1.002);buffer(new Float32Array(d));attr(0,2,2,0);const land=gl.createVertexArray();gl.bindVertexArray(land);buffer(LAND.v);attr(0,3,14,0);attr(1,3,14,3);attr(2,3,14,6);attr(3,3,14,9);attr(4,2,14,12);gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER,gl.createBuffer());gl.bufferData(gl.ELEMENT_ARRAY_BUFFER,LAND.ix,gl.STATIC_DRAW);G.landV=land;G.none=gl.createVertexArray();gl.bindVertexArray(null);Object.assign(G,{lineV:line,ptV:point,platV:plat});W=H=0}
function target(w,h,ldr){const t=gl.createTexture(),f=gl.createFramebuffer();gl.bindTexture(gl.TEXTURE_2D,t);gl.texStorage2D(gl.TEXTURE_2D,1,G.hdr&&!ldr?gl.R11F_G11F_B10F:gl.RGBA8,w,h);for(const[k,v]of[[gl.TEXTURE_MIN_FILTER,gl.LINEAR],[gl.TEXTURE_MAG_FILTER,gl.LINEAR],[gl.TEXTURE_WRAP_S,gl.CLAMP_TO_EDGE],[gl.TEXTURE_WRAP_T,gl.CLAMP_TO_EDGE]])gl.texParameteri(gl.TEXTURE_2D,k,v);gl.bindFramebuffer(gl.FRAMEBUFFER,f);gl.framebufferTexture2D(gl.FRAMEBUFFER,gl.COLOR_ATTACHMENT0,gl.TEXTURE_2D,t,0);return{t,f,w,h}}
function size(){W=view.clientWidth;H=view.clientHeight;if(!gl||!G)return;const d=Math.min(devicePixelRatio||1,1.5)*quality,w=Math.max(2,Math.round(W*d)),h=Math.max(2,Math.round(H*d));if(TG&&TG.w===w&&TG.h===h)return;cv.width=w;cv.height=h;if(TG){for(const k of['s','sky','a','b','c','d','f']){gl.deleteTexture(TG[k].t);gl.deleteFramebuffer(TG[k].f)}gl.deleteFramebuffer(TG.ms.f);TG.ms.r.forEach(r=>gl.deleteRenderbuffer(r))}
 samples=Math.min(G.max,2);const q=n=>[Math.max(1,w/n|0),Math.max(1,h/n|0)],f=gl.createFramebuffer(),c=gl.createRenderbuffer(),z=gl.createRenderbuffer();gl.bindFramebuffer(gl.FRAMEBUFFER,f);gl.bindRenderbuffer(gl.RENDERBUFFER,c);gl.renderbufferStorageMultisample(gl.RENDERBUFFER,samples,G.hdr?gl.R11F_G11F_B10F:gl.RGBA8,w,h);gl.framebufferRenderbuffer(gl.FRAMEBUFFER,gl.COLOR_ATTACHMENT0,gl.RENDERBUFFER,c);gl.bindRenderbuffer(gl.RENDERBUFFER,z);gl.renderbufferStorageMultisample(gl.RENDERBUFFER,samples,gl.DEPTH_COMPONENT24,w,h);gl.framebufferRenderbuffer(gl.FRAMEBUFFER,gl.DEPTH_ATTACHMENT,gl.RENDERBUFFER,z);
 TG={w,h,ms:{f,r:[c,z]},s:target(w,h),f:target(w,h,1),sky:target(...q(5)),a:target(...q(3)),b:target(...q(3)),c:target(...q(9)),d:target(...q(9))}}
const block=new Float32Array(16+16+12+96+96+96+96),uG=block.subarray(44,140);block.set(plats.flat(),236);platC.forEach((c,i)=>block.set(c,332+i*4));
function shared(){const a=T*.05+Math.sin(T*.16)*.3,c=Math.cos(a),n=Math.sin(a),b=.12+Math.sin(T*.11)*.1,d=Math.cos(b),q=Math.sin(b),B=block;B.set(VP,0);B.set(cam.eye,16);B[19]=T;B.set(cam.streak,20);B[23]=cur.level;B.set(cur.lead,24);B[27]=cur.flare;B[28]=TG.w;B[29]=TG.h;B[30]=cur.glow;B[31]=TG.h/2/Math.tan(cam.fov/2);
 B[32]=c;B[33]=q*n;B[34]=-d*n;B[36]=0;B[37]=d;B[38]=q;B[40]=n;B[41]=-q*c;B[42]=d*c;for(let i=0;i<24;i++)B[140+i*4]=cur.dim[i];gl.bindBufferBase(gl.UNIFORM_BUFFER,0,G.ubo);gl.bufferSubData(gl.UNIFORM_BUFFER,0,B)}
const uniforms=({p,u})=>{gl.useProgram(p);return u};
function draw(){size();draws=0;matrix();live();for(let i=0;i<24;i++){uG[i*4]=cur.act[i];uG[i*4+1]=cur.gold[i];uG[i*4+2]=cur.head[i];uG[i*4+3]=i===20&&at!=='devices'&&!wide()?0:cur.vis[i]<.05?0:cur.vis[i]>.95?1:cur.vis[i]}
 shared();G.mesh.forEach((m,i)=>{const a=moving[i],n=Math.min(a.length/F,ROOM);m.live=n;if(!n)return;for(let k=0;k<n*F;k++)scratch[k]=a[k];gl.bindBuffer(gl.ARRAY_BUFFER,m.b);gl.bufferSubData(gl.ARRAY_BUFFER,m.base*F*4,scratch,0,n*F)});
 const tri=()=>{gl.drawArrays(gl.TRIANGLES,0,3);draws++},R=cam.R;
 gl.disable(gl.BLEND);gl.disable(gl.DEPTH_TEST);gl.bindVertexArray(G.none);gl.bindFramebuffer(gl.FRAMEBUFFER,TG.sky.f);gl.viewport(0,0,TG.sky.w,TG.sky.h);let u=uniforms(G.sky);gl.uniform3fv(u.uLead,cur.lead);gl.uniform1f(u.uT,T);gl.uniform1f(u.uE,cur.glow);gl.uniformMatrix3fv(u.uB,false,R);gl.uniform2f(u.uTan,...tan);gl.uniform2f(u.uSh,cur.sx,cur.sy);gl.uniform3fv(u.uMd,norm(mul(cam.eye,-1)));tri();
 gl.bindFramebuffer(gl.FRAMEBUFFER,TG.ms.f);gl.viewport(0,0,TG.w,TG.h);gl.clearColor(0,0,0,1);gl.depthMask(true);gl.clear(gl.COLOR_BUFFER_BIT|gl.DEPTH_BUFFER_BIT);gl.enable(gl.DEPTH_TEST);
 const solids=mirror=>{u=uniforms(G.solid);gl.uniform1f(u.uMirror,mirror);for(let i=0;i<7;i++){const m=G.mesh[i];gl.uniform1i(u.uMesh,i);gl.bindVertexArray(m.v);gl.drawArraysInstanced(gl.TRIANGLES,0,m.n,m.base+m.live);draws++}};
 const ground=()=>{u=uniforms(G.land);gl.uniform1f(u.uLake,LAKE);cur.map=still?+(at==='map'):lerp(cur.map||0,+(at==='map'),.06);gl.uniform1f(u.uMap,cur.map);gl.bindVertexArray(G.landV);gl.drawElements(gl.TRIANGLES,LAND.ix.length,gl.UNSIGNED_INT,0);draws++};
 solids(1);gl.enable(gl.BLEND);gl.blendFunc(gl.ONE_MINUS_DST_ALPHA,gl.ONE);gl.blendFunc(gl.ONE,gl.ONE_MINUS_SRC_ALPHA);uniforms(G.plat);gl.bindVertexArray(G.platV);gl.drawArraysInstanced(gl.TRIANGLE_FAN,0,74,24);draws++;gl.disable(gl.BLEND);solids(0);ground();
 gl.enable(gl.BLEND);gl.blendFunc(gl.ONE,gl.ONE);gl.depthMask(false);
 u=uniforms(G.panel);gl.uniform1f(u.uMirror,0);gl.uniform1i(u.uMesh,7);const hp=PLACE[3].w([PORTAL,3.4,.25]);gl.uniform4f(u.uHit,...hp,at==='trading'&&order!==null&&order>1.25?order-1.25:9);const m=G.mesh[7];gl.bindVertexArray(m.v);gl.drawArraysInstanced(gl.TRIANGLES,0,m.n,m.base+m.live);draws++;
 uniforms(G.line);gl.bindVertexArray(G.lineV);gl.drawArraysInstanced(gl.TRIANGLE_STRIP,0,4,seg.length/15);draws++;uniforms(G.pt);gl.bindVertexArray(G.ptV);gl.drawArrays(gl.POINTS,0,pts.length/10);draws++;
 gl.disable(gl.BLEND);gl.disable(gl.DEPTH_TEST);gl.bindFramebuffer(gl.READ_FRAMEBUFFER,TG.ms.f);gl.bindFramebuffer(gl.DRAW_FRAMEBUFFER,TG.s.f);gl.blitFramebuffer(0,0,TG.w,TG.h,0,0,TG.w,TG.h,gl.COLOR_BUFFER_BIT,gl.NEAREST);gl.bindFramebuffer(gl.READ_FRAMEBUFFER,TG.ms.f);gl.invalidateFramebuffer(gl.READ_FRAMEBUFFER,[gl.COLOR_ATTACHMENT0,gl.DEPTH_ATTACHMENT]);
 gl.bindVertexArray(G.none);gl.useProgram(G.blur.p);gl.activeTexture(gl.TEXTURE0);gl.uniform1i(G.blur.u.s,0);const pass=(a,b,x,y,th=0)=>{gl.bindFramebuffer(gl.FRAMEBUFFER,b.f);gl.viewport(0,0,b.w,b.h);gl.bindTexture(gl.TEXTURE_2D,a.t);gl.uniform2f(G.blur.u.d,x/b.w,y/b.h);gl.uniform1f(G.blur.u.uTh,th);tri()},t=TG;
 pass(t.s,t.a,1.2,0,.5);pass(t.a,t.b,0,1.2);pass(t.b,t.c,1.3,0);pass(t.c,t.d,0,1.3);pass(t.d,t.c,2.2,0);pass(t.c,t.d,0,2.2);
 gl.bindFramebuffer(gl.FRAMEBUFFER,t.f.f);gl.viewport(0,0,t.w,t.h);u=G.comp.u;gl.useProgram(G.comp.p);[['s',t.s],['b1',t.b],['b2',t.d],['sk',t.sky]].forEach(([n,x],i)=>{gl.activeTexture(gl.TEXTURE0+i);gl.bindTexture(gl.TEXTURE_2D,x.t);gl.uniform1i(u[n],i)});gl.activeTexture(gl.TEXTURE0);
 const o=px([0,0,0]),k=t.w/W;gl.uniform2f(u.uRes,t.w,t.h);gl.uniform2f(u.uC,o[0]*k,o[1]*k);gl.uniform1f(u.uS,3.0*t.h/2/Math.tan(cam.fov/2)/Math.max(o[2],1));gl.uniform1f(u.uE,cur.glow);gl.uniform1f(u.uRay,o[2]>1?cur.ray*smooth(1,8,o[2]):0);gl.uniform1f(u.uTurn,Math.sin(T*.13)*.12);gl.uniform1f(u.uWarp,cam.warp||0);cur.veil=still?+(!wide()):lerp(cur.veil||0,wide()?0:.72,.05);gl.uniform1f(u.uVeil,cur.veil);gl.uniform1f(u.uVW,640/W);gl.uniform3fv(u.uLead,mix(cur.lead,GOLD,0));tri();
 gl.bindFramebuffer(gl.FRAMEBUFFER,null);gl.useProgram(G.aa.p);gl.bindTexture(gl.TEXTURE_2D,t.f.t);gl.uniform1i(G.aa.u.s,0);gl.uniform2f(G.aa.u.d,1/t.w,1/t.h);tri()}

// ---------------------------------------------------------------- without a graphics chip: the same world as a still picture
let flat=null,flatKey='';
function drawFlat(){W=view.clientWidth;H=view.clientHeight;matrix();live();const key=[W,H,at,sel,st,cam.eye.map(x=>x.toFixed(1))].join();if(key===flatKey)return;flatKey=key;const x=flat,d=Math.min(devicePixelRatio||1,1.5);cv.width=W*d;cv.height=H*d;x.setTransform(d,0,0,d,0,0);x.clearRect(0,0,W,H);
 const col=(c,a)=>`rgba(${c.map(v=>Math.min(1,v)*255|0)},${clamp(a).toFixed(3)})`,scale=H/2/Math.tan(cam.fov/2),shade=g=>cur.dim[g]*cur.vis[g];
 for(const[i,p]of plats.entries()){if(p[3]<=0||cur.vis[i]<.5)continue;x.beginPath();for(let k=0;k<=60;k++){const q=px([p[0]+Math.cos(k/60*TAU)*p[3],p[1],p[2]+Math.sin(k/60*TAU)*p[3]]);if(q[2]<.5)break;x[k?'lineTo':'moveTo'](q[0],q[1])}x.fillStyle='rgba(12,15,46,.72)';x.fill();x.strokeStyle=col(platC[i],.9*shade(i));x.lineWidth=1.6;x.stroke()}
 const all=[];for(let m=0;m<7;m++)for(const a of[fixed[m],moving[m]])for(let i=0;i<a.length;i+=F){const g=a[i+14];if(shade(g)<.1)continue;const p=[a[i],a[i+1],a[i+2]],w=px(p)[2];if(w>.6)all.push([w,m,a,i,p,g])}all.sort((a,b)=>b[0]-a[0]);
 for(const[w,m,a,i,p,g]of all){const s=[a[i+3],a[i+4]*(a[i+13]===BARS?.3:1),a[i+5]],q=[a[i+6],a[i+7],a[i+8],a[i+9]],c=[a[i+10],a[i+11],a[i+12]],k=a[i+13],l=clamp(a[i+15]*.75+.12)*shade(g),P=v=>px(add(p,qR(q,v)));
  if(m===RING){x.beginPath();for(let j=0;j<=40;j++){const v=P([Math.cos(j/40*TAU)*s[0],0,Math.sin(j/40*TAU)*s[0]]);x[j?'lineTo':'moveTo'](v[0],v[1])}x.strokeStyle=col(c,l);x.lineWidth=Math.max(.8,s[1]*2*scale/w);x.stroke();continue}
  if(m===BALL){const v=px(p),r=s[0]*scale/w;x.beginPath();x.arc(v[0],v[1],r,0,7);x.fillStyle=col(mix(c,[1,1,1],.3),l+.15);x.fill();continue}
  const n=m===GEM||m===HEX||m===CYL?6:4,ring=(y,r)=>Array.from({length:n},(_,j)=>{const t=j/n*TAU+(n===4?Math.PI/4:0),e=n===4?Math.SQRT2:1;return P([Math.cos(t)*s[0]*r*e,y*s[1],Math.sin(t)*s[2]*r*e])}),poly=(v,f)=>{x.beginPath();v.forEach((q,j)=>x[j?'lineTo':'moveTo'](q[0],q[1]));x.closePath();if(f){x.fillStyle=f;x.fill()}x.stroke()};
  x.strokeStyle=col(c,k===LIGHT?l:l*.8+.05);x.lineWidth=k===LIGHT?1.4:.9;const lo=ring(m===GEM?-.5:-1,1),hi=ring(m===GEM?.45:1,1),f=k===LIGHT?col(c,l):`rgba(${mix([.03,.04,.13],c,.12+l*.2).map(v=>v*255|0)},.94)`;for(let j=0;j<n;j++)poly([lo[j],lo[(j+1)%n],hi[(j+1)%n],hi[j]],f);if(m===GEM)for(let j=0;j<n;j++)poly([hi[j],hi[(j+1)%n],P([0,s[1],0])],f),poly([lo[j],lo[(j+1)%n],P([0,-s[1],0])],f);else poly(hi,f)}
 x.globalCompositeOperation='lighter';const spun=(p,g)=>g===6||g===7?mul(p,3):p;for(let i=0;i<seg.length;i+=15){const g=seg[i+12];if(shade(g)<.12||g===19)continue;const a=px(spun([seg[i],seg[i+1],seg[i+2]],g)),b=px(spun([seg[i+3],seg[i+4],seg[i+5]],g));if(a[2]<.6||b[2]<.6)continue;x.strokeStyle=col(cur.gold[g]>.5?GOLD:[seg[i+6],seg[i+7],seg[i+8]],(seg[i+14]*1.1+.05)*shade(g));x.lineWidth=.9;x.beginPath();x.moveTo(a[0],a[1]);x.lineTo(b[0],b[1]);x.stroke()}
 const o=px([0,0,0]);if(o[2]>1){const r=3.4*scale/o[2],g=x.createRadialGradient(o[0],o[1],0,o[0],o[1],r),gd=st==='needs';g.addColorStop(0,'rgba(255,255,255,1)');g.addColorStop(.12,gd?'rgba(255,214,140,.75)':'rgba(200,210,255,.75)');g.addColorStop(.45,gd?'rgba(255,190,90,.16)':'rgba(120,130,255,.18)');g.addColorStop(1,'rgba(90,100,255,0)');x.fillStyle=g;x.beginPath();x.arc(o[0],o[1],r,0,7);x.fill()}x.globalCompositeOperation='source-over'}
function toFlat(){view.classList.add('flat');gl=null;G=null;TG=null;still=true;const n=cv.cloneNode();cv.replaceWith(n);flat=n.getContext('2d');n.style.pointerEvents='none';window.cvNow=n}

// ---------------------------------------------------------------- frames: fast only when something moves, none when hidden
let last=0,timer=0,asking=0,dirty=1,slow={n:0,sum:0,done:query.has('test'),before:0,prev:1};
const calmNow=()=>!cam.fly&&!drag&&!tour&&(st==='calm'||st==='working'||st==='needs')&&!opening;
function gapNow(){if(still)return cam.fly||dirty||asked>=0&&st==='thinking'||st==='speaking'?100:Infinity;if(!calmNow())return 0;const watching=document.hasFocus()||query.has('focus');if(!watching)return 90;const moving=Math.abs(cam.vy)+Math.abs(cam.vp)>.0004||Math.abs(cam.mx-cam.px)+Math.abs(cam.my-cam.py)>.02||Math.abs(cam.z-cam.zoom)>.003;return moving?0:st==='calm'&&(at==='home'||placeT>12)?42:33}
function wake(){dirty=1;clearTimeout(timer);timer=0;if(!asking&&!document.hidden)asking=requestAnimationFrame(frame)}
const soon=()=>{if(timer&&hint>4){}else wake()};
function next(){if(document.hidden)return;const g=gapNow();if(g===Infinity)return;if(g<20){if(!asking)asking=requestAnimationFrame(frame)}else{clearTimeout(timer);timer=setTimeout(()=>{timer=0;if(!asking)asking=requestAnimationFrame(frame)},g-6)}}
const perf={js:0,n:0,gpu:0,gn:0,q:[]};
function frame(now){asking=0;if(document.hidden)return;if(now-last<(cam.fly||drag?13:16)&&!dirty){asking=requestAnimationFrame(frame);return}const raw=now-last,dt=Math.min(.05,last?raw/1000:.016);last=now;dirty=0;const t0=performance.now();
 if(W<2){W=view.clientWidth;H=view.clientHeight}step(still?Math.min(.1,Math.max(dt,raw>90?.1:dt)):Math.max(dt,Math.min(.1,raw/1000)));
 const v=sub(cam.eye,cam.last);cam.last=cam.eye;cam.streak=still||len(v)>6?[0,0,0]:mul(v,-.9*clamp(16/Math.max(raw,8)));
 if(gl&&G){let q=null;if(perf.on&&perf.ext&&perf.q.length<4){q=gl.createQuery();gl.beginQuery(perf.ext.TIME_ELAPSED_EXT,q)}draw();if(q){gl.endQuery(perf.ext.TIME_ELAPSED_EXT);perf.q.push(q)}while(perf.q.length&&gl.getQueryParameter(perf.q[0],gl.QUERY_RESULT_AVAILABLE)){const x=perf.q.shift();if(!gl.getParameter(perf.ext.GPU_DISJOINT_EXT)){perf.gpu+=gl.getQueryParameter(x,gl.QUERY_RESULT)/1e6;perf.gn++}gl.deleteQuery(x)}}else if(flat)drawFlat();
 labels();if(at==='bots'&&st==='working')paintPanel();perf.js+=performance.now()-t0;perf.n++;
 if(!slow.done&&gl&&!calmNow()&&raw<200){slow.sum+=raw;if(++slow.n===70){const a=slow.sum/70;if(slow.before&&a>slow.before*.92){quality=slow.prev;slow.done=true}else if(a>24&&quality>.55){slow.before=a;slow.prev=quality;quality*=.82}else slow.done=a<19;slow.n=slow.sum=0}}
 next()}
document.addEventListener('visibilitychange',()=>{if(document.hidden){cancelAnimationFrame(asking);asking=0;clearTimeout(timer);timer=0}else{last=0;wake()}});addEventListener('focus',wake);
new ResizeObserver(()=>{W=view.clientWidth;H=view.clientHeight;if(!cam.fly){const p=pose(at);cam.pos=p.pos;cam.look=p.look}else cam.fly.to=pose(at);sized();wake()}).observe(view);
function start(){W=view.clientWidth;H=view.clientHeight;const p=pose('home');cam.look=p.look;cam.pos=still?p.pos:add(p.pos,[0,1.5,7]);if(!still)fly('home');if(!query.has('still')){gl=cv.getContext('webgl2',{alpha:false,antialias:false,powerPreference:'default'});if(gl&&software(gl)&&!query.has('soft'))gl=null}
 if(gl){let lost=0;cv.addEventListener('webglcontextlost',e=>{e.preventDefault();G=null;TG=null;lost=setTimeout(()=>{toFlat();go(at);wake()},4000)});cv.addEventListener('webglcontextrestored',()=>{clearTimeout(lost);if(!gl)return;setup();wake()});try{setup()}catch(e){console.error(e.message);toFlat()}}else{still=true;const c=cv.getContext('2d');if(c){flat=c;view.classList.add('flat')}else toFlat();cam.fly=null;cam.pos=p.pos}
 paint();wake()}
window.hud3d={set,go,pick,demo,cam,cur,place:()=>at,state:()=>st,draws:()=>draws,lose:()=>{const x=gl.getExtension('WEBGL_lose_context');x.loseContext();setTimeout(()=>x.restoreContext(),600)},
 stats(on){if(on){Object.assign(perf,{on:1,js:0,n:0,gpu:0,gn:0,t:performance.now()});return}const s=(performance.now()-perf.t)/1000;return{fps:+(perf.n/s).toFixed(1),js_ms:+(perf.js/perf.n).toFixed(2),gpu_ms:perf.gn?+(perf.gpu/perf.gn).toFixed(2):null,draws,w:TG&&TG.w,h:TG&&TG.h,samples,quality,frames:perf.n}},
 info:()=>{const x=gl&&gl.getExtension('WEBGL_debug_renderer_info');return{gpu:gl?gl.getParameter(x?x.UNMASKED_RENDERER_WEBGL:gl.RENDERER):'none',solids:fixed.map(a=>a.length/F),lines:seg.length/15,points:pts.length/10}}};
start();
