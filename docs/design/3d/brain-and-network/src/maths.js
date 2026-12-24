// ---------------------------------------------------------------- small maths
const X=[0,1,2],TAU=Math.PI*2,add=(a,b)=>X.map(i=>a[i]+b[i]),sub=(a,b)=>X.map(i=>a[i]-b[i]),mul=(a,k)=>X.map(i=>a[i]*k),dot=(a,b)=>a[0]*b[0]+a[1]*b[1]+a[2]*b[2];
const cross=(a,b)=>[a[1]*b[2]-a[2]*b[1],a[2]*b[0]-a[0]*b[2],a[0]*b[1]-a[1]*b[0]],len=a=>Math.hypot(a[0],a[1],a[2]),norm=a=>mul(a,1/(len(a)||1)),mix=(a,b,t)=>a.map((x,i)=>x+(b[i]-x)*t),lerp=(a,b,t)=>a+(b-a)*t;
const clamp=(x,a=0,b=1)=>Math.min(b,Math.max(a,x)),smooth=(a,b,x)=>{x=clamp((x-a)/(b-a));return x*x*(3-2*x)};
const qA=(ax,a)=>{const s=Math.sin(a/2);return[ax[0]*s,ax[1]*s,ax[2]*s,Math.cos(a/2)]},qM=(a,b)=>[a[3]*b[0]+a[0]*b[3]+a[1]*b[2]-a[2]*b[1],a[3]*b[1]-a[0]*b[2]+a[1]*b[3]+a[2]*b[0],a[3]*b[2]+a[0]*b[1]-a[1]*b[0]+a[2]*b[3],a[3]*b[3]-a[0]*b[0]-a[1]*b[1]-a[2]*b[2]];
const qR=(q,v)=>{const u=[q[0],q[1],q[2]],c=add(cross(u,v),mul(v,q[3]));return add(v,mul(cross(u,c),2))},Q0=[0,0,0,1];
const dice=seed=>{let s=seed;const r=()=>(s=s*16807%2147483647)/2147483647;return{r,g:()=>(r()+r()+r()+r()-2)*.9}};
const bez=(p,t)=>{const u=1-t;return X.map(i=>u*u*u*p[0][i]+3*u*u*t*p[1][i]+3*u*t*t*p[2][i]+t*t*t*p[3][i])};
const arc=(a,b,up)=>[a,add(mix(a,b,.28),[0,up,0]),add(mix(a,b,.72),[0,up,0]),b];
