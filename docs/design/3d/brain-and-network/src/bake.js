// grows the folds once, at build time. Output: brain.bin.json with base64 of radius (u16) and fold height (u8)
const fs=require('fs'),path=require('path');const src=fs.readFileSync(path.join(__dirname,'geo.js'),'utf8');const{ico,HC,CC,FQ,FC}=new Function(src+';return{ico,HC,CC,FQ,FC}')();
let seed=11;const rnd=()=>(seed=seed*16807%2147483647)/2147483647;
const ell=(p,c,r,rz=0)=>{let x=p[0]-c[0],y=p[1]-c[1],z=p[2]-c[2];if(rz){const s=Math.sin(rz),k=Math.cos(rz);[x,y]=[k*x+s*y,-s*x+k*y]}const a=Math.hypot(x/r[0],y/r[1],z/r[2]),b=Math.hypot(x/r[0]/r[0],y/r[1]/r[1],z/r[2]/r[2]);return a<1e-6?-Math.min(...r):a*(a-1)/b};
const smin=(a,b,k)=>{const h=Math.max(k-Math.abs(a-b),0)/k;return Math.min(a,b)-h*h*k*.25},smax=(a,b,k)=>-smin(-a,-b,k);
const cap=(p,a,b)=>{const ab=b.map((v,i)=>v-a[i]),ap=p.map((v,i)=>v-a[i]),t=Math.max(0,Math.min(1,(ab[0]*ap[0]+ab[1]*ap[1]+ab[2]*ap[2])/(ab[0]**2+ab[1]**2+ab[2]**2)));return[Math.hypot(...ap.map((v,i)=>v-ab[i]*t)),t]};
function hemi(p){let d=ell(p,[.15,.75,1.62],[4.75,2.65,1.9]);d=smin(d,ell(p,[-2.85,.10,1.40],[2.35,2.05,1.5]),.7);d=smin(d,ell(p,[1.2,1.45,1.55],[2.9,2.45,1.75]),.6);d=smin(d,ell(p,[3.65,-.1,1.25],[1.75,1.75,1.25]),.6);
 d=smin(d,ell(p,[-.75,-1.72,2.42],[2.75,1.10,1.28],.15),.28);const[c,t]=cap(p,[-3.0,-1.05,3.1],[1.7,.30,3.95]);d=smax(d,-(c-(.54-.32*t)),.26);
 d=smax(d,.12-p[2],1.15);return smax(d,-(p[1]+2.95),.5)}
function cereb(p){let d=smin(ell(p,[3.0,-2.5,1.12],[1.62,1.12,1.45],-.18),ell(p,[3.0,-2.5,-1.12],[1.62,1.12,1.45],-.18),.35);return smax(d,-Math.hypot(p[0]-4.7,p[2])+.32,.3)}
const solve=(f,c,d)=>{let t=7;for(let i=0;i<140;i++){const v=f(d.map((x,k)=>c[k]+x*t));if(v<.002)break;t-=Math.max(v*.55,.002)}return t};
function pattern(P,n,R,iters){ // waves that grow into a labyrinth, like real folds do
 const cs=R*2.4,g=new Map(),K=(x,y,z)=>x*73856093^y*19349663^z*83492791,cell=i=>[0,1,2].map(k=>Math.floor(P[i*3+k]/cs));for(let i=0;i<n;i++){const k=K(...cell(i));(g.get(k)||g.set(k,[]).get(k)).push(i)}
 const st=new Int32Array(n+1),nb=[],wt=[],s1=R*.55,s2=R*.95;for(let i=0;i<n;i++){st[i]=nb.length;const c=cell(i),L=[];for(let a=-1;a<2;a++)for(let b=-1;b<2;b++)for(let e=-1;e<2;e++)for(const j of g.get(K(c[0]+a,c[1]+b,c[2]+e))||[]){const q=(P[i*3]-P[j*3])**2+(P[i*3+1]-P[j*3+1])**2+(P[i*3+2]-P[j*3+2])**2;if(q<cs*cs)L.push([j,q])}
  let A=0,B=0;for(const[,q]of L){A+=Math.exp(-q/2/s1/s1);B+=Math.exp(-q/2/s2/s2)}for(const[j,q]of L){nb.push(j);wt.push(Math.exp(-q/2/s1/s1)/A-Math.exp(-q/2/s2/s2)/B)}}st[n]=nb.length;const N=Int32Array.from(nb),Wt=Float32Array.from(wt);
 let u=Float32Array.from({length:n},()=>rnd()-.5),v=new Float32Array(n);for(let k=0;k<iters;k++){for(let i=0;i<n;i++){let s=0;for(let j=st[i];j<st[i+1];j++)s+=Wt[j]*u[N[j]];v[i]=Math.tanh(u[i]*.35+s*7+.05)}[u,v]=[v,u]}return u}
const out={};
function blob(name,f,c,F,fold){const{d}=ico(F),n=d.length/3,P=new Float32Array(n*3),r=new Uint16Array(n),R=[];for(let i=0;i<n;i++){const D=[d[i*3],d[i*3+1],d[i*3+2]],t=solve(f,c,D);R.push(t);for(let k=0;k<3;k++)P[i*3+k]=c[k]+D[k]*t}
 const h=fold(P,n);const H=new Uint8Array(n);for(let i=0;i<n;i++){r[i]=Math.round(R[i]/8*65535);H[i]=Math.round(Math.max(0,Math.min(1,h[i]))*255)}
 // three-byte rows, split so the page packs well
 out[name]=[Buffer.from(r.buffer).toString('base64'),Buffer.from(H.buffer).toString('base64')];console.log(name,n,'mean fold',H.reduce((a,b)=>a+b)/n/255)}
const gyri=(P,n)=>pattern(P,n,.205,34).map(x=>{const t=Math.max(0,Math.min(1,(x+1.0)/1.75));return Math.sqrt(1-(1-t)**2)});
blob('L',hemi,HC,FQ,gyri);blob('R',hemi,HC,FQ,gyri);
blob('C',cereb,CC,FC,(P,n)=>Float32Array.from({length:n},(_,i)=>{const x=P[i*3]-2.0,y=P[i*3+1]+2.4,z=P[i*3+2];const a=Math.atan2(y,x+.9)*7.2+.35*Math.sin(z*3+x*2);return Math.abs(Math.cos(a*Math.PI*.5+z*z*.12))**.6}));
fs.writeFileSync(path.join(__dirname,'baked.json'),JSON.stringify(out));console.log(JSON.stringify(out).length);
