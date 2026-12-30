// ---------------------------------------------------------------- an even ball of points and its triangles (used when baking and when loading)
function ico(f){const t=(1+Math.sqrt(5))/2,B=[[-1,t,0],[1,t,0],[-1,-t,0],[1,-t,0],[0,-1,t],[0,1,t],[0,-1,-t],[0,1,-t],[t,0,-1],[t,0,1],[-t,0,-1],[-t,0,1]],
 T=[[0,11,5],[0,5,1],[0,1,7],[0,7,10],[0,10,11],[1,5,9],[5,11,4],[11,10,2],[10,7,6],[7,1,8],[3,9,4],[3,4,2],[3,2,6],[3,6,8],[3,8,9],[4,9,5],[2,4,11],[6,2,10],[8,6,7],[9,8,1]],
 d=[],key=new Map(),ix=[],vt=(a,b,c,i,j,k)=>{const x=[0,1,2].map(q=>(B[a][q]*i+B[b][q]*j+B[c][q]*k)/f),l=Math.hypot(...x),n=x.map(v=>v/l),s=n.map(v=>Math.round(v*4e4)).join();let id=key.get(s);if(id===undefined){id=d.length/3;d.push(...n);key.set(s,id)}return id};
 for(const[a,b,c]of T){const g=[];for(let i=0;i<=f;i++){g.push([]);for(let j=0;j<=f-i;j++)g[i].push(vt(a,b,c,f-i-j,i,j))}
  for(let i=0;i<f;i++)for(let j=0;j<f-i;j++){ix.push(g[i][j],g[i+1][j],g[i][j+1]);if(j<f-i-1)ix.push(g[i+1][j],g[i+1][j+1],g[i][j+1])}}
 return{d:new Float32Array(d),ix:new Uint16Array(ix)}}
const HC=[.1,-.45,1.55],CC=[3.0,-2.45,0],FQ=64,FC=44;
