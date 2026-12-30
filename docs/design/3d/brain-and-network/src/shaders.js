// ---------------------------------------------------------------- shaders
const V3='#version 300 es\nprecision highp float;precision highp int;\n';
const UNI=`layout(std140)uniform World{mat4 uVP;vec4 wEye,wA,wB,wX,wY,wZ,wD;vec4 uL[12];vec4 uK[12];vec4 uJ[12];};
#define uEye wEye.xyz
#define uT wEye.w
#define uLevel wA.x
#define uFlare wA.y
#define uGlow wA.z
#define uPx wA.w
#define uRes wB.xy
#define uDim wB.z
#define uWave wB.w
#define uClear wD.z
#define uMor wD.w
#define uGrow wD.y
const vec3 GOLD=vec3(1.,.66,.16),MIND=vec3(.15,.35,0.);
vec3 live(vec3 p){vec3 q=p-MIND;float r=length(q);return p+q*(.011*sin(uT*.85)+.008*sin(uT*.85-p.x*.45))+q/max(r,.4)*uLevel*mix(.085,.05,uMor)*sin(r*2.3+p.x*.8-uT*7.)+uMor*(.05+uLevel*.10)*sin(p.yzx*.9+uT*vec3(.55,.43,.5)+vec3(0.,2.,4.));}
float haze(float d){return mix(exp(-d*.009),min(1.2,exp(-(d-wX.w)*1.35/wX.w)),uMor);}
float hsh(vec2 p){return fract(sin(dot(p,vec2(12.9898,78.233)))*43758.5453);}
`;
const ENV=`
float box(float x,float a,float b,float e){return smoothstep(a-e,a+e,x)*(1.-smoothstep(b-e,b+e,x));}
// a studio at night: big soft boxes, a strip overhead, a cool and a warm side, a dark floor
vec3 env(vec3 r){vec3 c=mix(vec3(.008,.009,.022),vec3(.050,.056,.115),smoothstep(-.5,.9,r.y));float a=atan(r.x,r.z);
 c+=vec3(1.,.985,.96)*box(r.y,.46,.80,.06)*(.50+.50*cos(a*2.+.6))*2.1+vec3(.9,.94,1.)*box(r.y,.16,.26,.03)*box(a,-.6,.9,.12)*.75;
 c+=vec3(.60,.30,1.)*box(a,-2.35,-1.60,.16)*box(r.y,-.12,.46,.12)*.70+vec3(.20,.70,1.)*box(a,1.05,1.65,.16)*box(r.y,-.10,.40,.12)*.60+vec3(1.,.40,.46)*box(a,2.45,2.95,.14)*box(r.y,.0,.30,.12)*.5;return c;}
vec3 fog(vec3 c,float d){return mix(vec3(.010,.010,.036),c,exp(-d*.0075));}
`;
const SHELL_V=V3+UNI+`layout(location=0)in vec3 p;layout(location=1)in vec3 n;layout(location=2)in vec4 m;out vec3 vW,vN,vC,vD;out vec4 vA;
void main(){int a=int(m.y*255.+.5),b=int(m.z*255.+.5);float w=m.w;vC=mix(uK[a].rgb,uK[b].rgb,w);vD=mix(uJ[a].rgb,uJ[b].rgb,w);vec4 L=mix(uL[a],uL[b],w);vW=live(p);vW+=(n*.9+vec3(sin(p.y*3.),cos(p.z*2.6),sin(p.x*2.8))*.7)*uMor*uMor*1.6;vN=n;vA=vec4(m.x,L.x,L.y,w);gl_Position=uVP*vec4(vW,1);}`;
const SHELL_F=V3+UNI+ENV+`in vec3 vW,vN,vC,vD;in vec4 vA;out vec4 o;uniform int uPass;
void main(){if(uMor>.001){float e=uMor*2.1,b=abs(fract(vA.x*2.6+.8*sin(vW.x*1.7+1.3*sin(vW.z*2.3+vW.y))+.8*sin(vW.y*2.1+1.3*sin(vW.x*1.9)))-.5)*2.;if(b>1.15-e*.95||hsh(floor(vW.xy*6.)+floor(vW.z*6.))<e-1.05)discard;}if(uPass==1){o=vec4(0);return;}vec3 V=uEye-vW;float d=length(V);V/=d;vec3 N=normalize(vN);float h=vA.x,act=vA.y,dim=vA.z;
 if(uPass==0){float nv=abs(dot(N,V)),f=pow(1.-nv,2.2);o=vec4(fog(vC*(.030+.16*f+.05*(1.-h))*dim*dim,d),0);return;}
 float nv=max(dot(N,V),0.),fr=pow(1.-nv,2.6),fr5=pow(1.-nv,5.);vec3 L=vW-MIND;float ld=length(L);L/=ld;vec3 S=normalize(vec3(-.45,.80,.42)),r=reflect(-V,N);
 float sun=max(dot(N,S),0.),wrap=max(dot(N,S)*.5+.5,0.),cr=smoothstep(.30,1.,h),gr=1.-smoothstep(.0,.42,h);
 float core=(1.-smoothstep(1.2,5.4,ld))*(.55+uGlow*.8);                       // light of the Mind coming through
 float wv=exp(-pow((ld-uWave)*1.5,2.))*step(.01,uWave);
 vec3 c=vC*(.022+.36*wrap*wrap*cr+.46*sun*sun*cr)+mix(vC,vD,.60)*fr*(.80+.5*act)*(.35+.65*cr)+mix(vC,vD,.2)*core*(.09+.22*act)*(.25+.75*cr);
 c+=env(r)*(.12+.60*fr5)*cr+vec3(1)*pow(max(dot(normalize(S+V),N),0.),95.)*.95*cr;
 c*=1.-.74*gr;c+=mix(vC,vD,.35)*gr*(.02+.42*act+uLevel*.35)*(.4+.6*nv);                    // light in the folds
 c+=mix(vC,vec3(1),.25)*wv*(.55*gr+.35*fr+.15);
 float a=clamp(mix(.70+.24*fr+.22*gr,.10+.55*fr+.10*gr,uClear),0.,.97);c*=1.-uClear*(.70-.40*fr);c+=mix(vC,vec3(1),.35)*smoothstep(0.,.3,uMor)*.7;c*=dim*(1.-smoothstep(.55,.95,uMor));a*=1.-smoothstep(.35,.9,uMor);a*=mix(.55,1.,min(dim,1.));o=vec4(fog(min(c,vec3(3)),d),a);}`;
const NODE_V=V3+UNI+`layout(location=0)in vec3 p;layout(location=1)in vec3 n;layout(location=2)in vec2 me;layout(location=3)in vec4 iP;layout(location=4)in vec4 iG;layout(location=5)in vec3 iN;layout(location=6)in vec3 iK;
out vec3 vW,vN,vL,vC,vD;out vec4 vA;out vec2 vM;flat out vec3 vI;uniform int uMesh;
void main(){float lobe=iK.x;vec3 w,m,l=p;int g=int(lobe+.001);
 if(g>=10){vec3 q=p*iN,nn=normalize(n/iN);if(uMesh==12&&iG.x<0.){q=q.xzy;nn=nn.xzy;}else if(uMesh==12){float a=.45;q.xz=vec2(q.x*cos(a),q.x*sin(a));}q+=iP.xyz;int di=int((lobe-10.)*10.+.5);const float cp=.93590,sp=.35227;vec3 e=q-vec3(0.,6.961,21.151),Yh=vec3(0,cp,-sp),Zh=vec3(0,sp,cp);e.x+=uK[10][di]*(wD.x-1.);w=uEye+wX.xyz*e.x+wY.xyz*dot(e,Yh)+wZ.xyz*dot(e,Zh);m=wX.xyz*nn.x+wY.xyz*dot(nn,Yh)+wZ.xyz*dot(nn,Zh);if(uL[10].y<.02){gl_Position=vec4(2,2,2,1);return;}vC=di==0?vec3(.08,.42,1.):di==1?vec3(1.,.22,.05):di==2?vec3(.05,.80,.42):vec3(.62,.16,1.);vD=mix(vC,vec3(.6,.7,1.),.5);vA=vec4(abs(iG.x)*.8,uL[10].y*uK[11][di],0,1);}
 else{vec3 F=vec3(wZ.x,0,wZ.z);F=normalize(mix(F,wZ.xyz,.55));vec3 U=normalize(vec3(0,1,0)-F*F.y);
  if(uMesh==0||uMesh==5){U=normalize(uMesh==5?iN*.55+vec3(0,1.3,0):iN+vec3(0,.35,0)+wZ.xyz*.12);U=normalize(mix(U,vec3(0,1,0),uMor*.8));F=normalize(wZ.xyz-U*dot(wZ.xyz,U));}
  float t=(uMesh==4?uT*.5:0.)+iK.y*6.28,sw=.16*sin(uT*.6+iK.y*40.);if(uMesh==4){float c=cos(t),s=sin(t);l.xy=mat2(c,s,-s,c)*l.xy;m=n;m.xy=mat2(c,s,-s,c)*m.xy;}else m=n;if(uMesh==0||uMesh==5){float c=cos(t),s=sin(t);l.xz=mat2(c,s,-s,c)*l.xz;m.xz=mat2(c,s,-s,c)*m.xz;}else if(uMesh!=4){float c=cos(sw),s=sin(sw);l.xz=mat2(c,s,-s,c)*l.xz;m.xz=mat2(c,s,-s,c)*m.xz;}
  vec3 R=normalize(cross(U,F));mat3 B=mat3(R,U,F);vec3 E=uEye-iP.xyz;float ed=length(E),fc=max(uMor,smoothstep(-.35,.25,dot(iN,E)/ed));float s=iP.w*mix(1.,.52,uMor)*mix(1.,mix(.50,1.,uMor),smoothstep(8.,19.,ed)*(1.-smoothstep(.45,.9,iG.x)));w=live(iP.xyz)+B*(l*s)+vec3(0,.02*s*sin(uT*1.1+iK.y*30.),0);m=B*m;vC=uK[g].rgb;vD=uJ[g].rgb;vA=vec4(iG.x,iG.y*uL[g].y*mix(.22,1.,max(fc,smoothstep(.45,.9,iG.x))),iG.z,uL[g].x);}
 vW=w;vN=m;vL=p;vM=me;vI=vec3(iK.y,iK.z,float(uMesh));gl_Position=uVP*vec4(w,1);if(iP.w<.004)gl_Position=vec4(2,2,2,1);}`;
const NODE_F=V3+UNI+ENV+`in vec3 vW,vN,vL,vC,vD;in vec4 vA;in vec2 vM;flat in vec3 vI;out vec4 o;
float seg(vec2 p,vec2 a,vec2 b){vec2 q=p-a,e=b-a;return length(q-e*clamp(dot(q,e)/dot(e,e),0.,1.));}
// the signs on the app tiles, drawn, not written
float icon(vec2 q,int k,float w){float d=9.;if(k==0){d=abs(max(abs(q.x)-.42,abs(q.y)-.36));d=min(d,seg(q,vec2(-.42,.14),vec2(.42,.14)));d=min(d,length(q-vec2(.16,-.12))-.05);}
 else if(k==1){d=abs(max(abs(q.x)-.46,abs(q.y)-.32));d=min(d,min(seg(q,vec2(-.46,.32),vec2(0,-.04)),seg(q,vec2(.46,.32),vec2(0,-.04))));}
 else if(k==2){d=abs(length(q)-.40);d=min(d,min(seg(q,vec2(0),vec2(0,.26)),seg(q,vec2(0),vec2(.18,0))));}
 else if(k==3){d=min(min(seg(q,vec2(-.4,.24),vec2(.4,.24)),seg(q,vec2(-.4,0),vec2(.4,0))),seg(q,vec2(-.4,-.24),vec2(.14,-.24)));}
 else if(k==4){d=abs(length(q)-.40);d=min(d,abs(length(q*vec2(2.1,1.))-.40)/1.6);d=min(d,seg(q,vec2(-.4,0),vec2(.4,0)));}
 else if(k==5){d=min(length(q-vec2(-.22,-.26))-.13,length(q-vec2(.26,-.18))-.13);d=min(d,min(seg(q,vec2(-.10,-.26),vec2(-.10,.32)),seg(q,vec2(.38,-.18),vec2(.38,.40))));d=min(d,seg(q,vec2(-.10,.32),vec2(.38,.40)));}
 else if(k==6){d=min(min(seg(q,vec2(-.32,-.34),vec2(-.32,.0)),seg(q,vec2(0,-.34),vec2(0,.34))),seg(q,vec2(.32,-.34),vec2(.32,.16)))-.03;}
 else{d=abs(max(abs(q.x),abs(q.y))-.40);d=min(d,length(q-vec2(.1,.12))-.08);d=min(d,min(seg(q,vec2(-.4,-.28),vec2(-.08,.02)),seg(q,vec2(-.08,.02),vec2(.4,-.36))));}
 return 1.-smoothstep(.05,.05+w,d);}
void main(){vec3 V=uEye-vW;float d=length(V);V/=d;vec3 N=normalize(vN);if(dot(N,V)<0.)N=-N;int k=int(vM.x+.5),mesh=int(vI.z+.5);float glow=vA.x,dim=vA.y,act=vA.w;
 vec3 col=mix(vC,GOLD,vA.z),alt=mix(vD,vec3(1.,.84,.45),vA.z);if(mesh<10)col=mix(col,vec3(1),.42*uMor);if(mesh==5&&vI.y<0.)col=mix(col,vec3(.02,.46,.62),.80*(1.-vA.z));float nv=max(dot(N,V),0.),fr=pow(1.-nv,3.);vec3 S=normalize(vec3(-.45,.80,.42)),L=normalize(MIND-vW),r=reflect(-V,N),c;
 float dif=max(dot(N,S)*.6+.4,0.),sun=max(dot(N,S),0.),A=.40+glow*1.0+act*.18,ln=1.-smoothstep(.3,1.6,vM.y/max(fwidth(vM.y),1e-5)),near=1.-smoothstep(4.,11.,d),up=clamp(vL.y*.5+.5,0.,1.);if(mesh>9)near=.12;
 float sp=pow(max(dot(N,normalize(S+V)),0.),80.);
 if(k==1){c=mix(col,vec3(1),.42)*(.62+glow*.95)+vec3(1)*pow(nv,3.)*.18*A;}
 else if(k==2){vec3 F0=mix(vec3(.30,.33,.46),col,.40);c=env(r)*(F0+(1.-F0)*fr)*1.15+F0*(dif*dif*.42+sun*.25)+col*A*.13+F0*sp*1.4;if(mesh>9)c*=.16;}
 else{float inn=pow(max(dot(refract(-V,N,.70),-V),0.),5.),thin=.5+.5*cos(6.283*(nv*1.35+.12));vec3 body=mix(col,alt,clamp(.10+.70*fr+.30*(1.-up),0.,1.));
   c=body*(.07+.34*dif*dif+.18*sun)+body*A*(.10+.42*nv*nv)*(.45+.55*up)+env(r)*(.10+.75*fr)+mix(col,vec3(1),.22)*inn*A*.20+alt*thin*fr*.55+vec3(1)*sp*1.1+body*ln*(.22+A*.55)*(mesh==13?.0:1.);
   if(k==3){vec2 q=vL.xy,w=fwidth(q)*1.4;float ink=0.;c=mix(col*.055,c,.16+fr*.5)+env(r)*.05;
     if(mesh==6)ink=icon(q/.86,int(vI.y+.5),w.x*1.6+.02)*1.5;
     else if(mesh==7){float y=(q.y+.04)*6.,row=floor(y),f=abs(fract(y)-.5),len=.52-.36*hsh(vec2(row,vI.x*9.));ink=(1.-smoothstep(.16,.16+w.y*6.,f))*step(-.5,q.x+.04)*step(q.x,len)*step(abs(q.y+.04),.68);if(row>2.5)ink*=1.6;}
     else if(mesh==2){float R=length(q),a=atan(q.y,q.x)*12./6.2832,t=abs(fract(a+.5)-.5);ink=smoothstep(.12,.05,t)*box(R,.60,.70,.01)*.9;}
     else if(mesh==3){ink=(1.-smoothstep(0.,w.y*2.+.02,abs(fract(q.y*9.)-.5)-.1))*.05*near;}
     c+=mix(col,vec3(1),.50)*ink*(.55+glow*.6);c+=col*.10*A;}
   else if((mesh==5||mesh==10)&&abs(N.y)<.75){vec2 q=vec2(abs(vL.x)>abs(vL.z)*1.0?vL.z:vL.x,vL.y),s=mesh==5?vec2(5.,7.):vec2(2.,4.),id=floor(q*s),f=abs(fract(q*s)-.5),w=fwidth(q*s);float win=(1.-smoothstep(.30,.30+w.x*1.5,f.x))*(1.-smoothstep(.26,.26+w.y*1.5,f.y))*step(.38,hsh(id+floor(vI.x*90.)));c=mix(c,c*.30,near*.9)+mix(col,vec3(1.,.97,.9),.45)*win*(.35+.9*near)*(.5+glow*.7);}}
 c+=col*vA.z*.35;if(mesh<10)c+=mix(col,vec3(1),.12)*smoothstep(9.,18.,d)*(.34+.30*nv);c*=mix(1.,min(dim,1.),.97)*(1.+max(dim-1.,0.));if(mesh<10&&uMor>0.)c*=mix(1.,haze(d),uMor);o=vec4(min(fog(c,mesh>9?d*1.5:d),vec3(3)),1);}`;
// nerve strands: a smooth curve worked out on the graphics chip. head>=0: a question travelling, otherwise quiet pulses
const STRAND_V=V3+UNI+`layout(location=0)in vec2 q;layout(location=1)in vec3 a0;layout(location=2)in vec3 a1;layout(location=3)in vec3 a2;layout(location=4)in vec3 a3;layout(location=5)in vec3 a4;layout(location=6)in vec3 a5;layout(location=7)in vec3 c0;layout(location=8)in vec3 c1;layout(location=9)in vec4 m;layout(location=10)in vec3 b0;layout(location=11)in vec3 b1;layout(location=12)in vec3 b2;layout(location=13)in vec3 b3;layout(location=14)in vec3 b4;layout(location=15)in vec3 b5;
out vec3 vC;out float vX;uniform float uLive,uCalm;
vec3 cb(float t){float u=1.-t,u2=u*u,t2=t*t;return b0*u2*u2*u+b1*5.*u2*u2*t+b2*10.*u2*u*t2+b3*10.*u2*t2*t+b4*5.*u*t2*t2+b5*t2*t2*t;}
vec3 cv(float t){float u=1.-t,u2=u*u,t2=t*t;return a0*u2*u2*u+a1*5.*u2*u2*t+a2*10.*u2*u*t2+a3*10.*u2*t2*t+a4*5.*u*t2*t2+a5*t2*t2*t;}
void main(){float t=q.x;vec3 A,B;if(uLive>.5||uMor<.001){A=cv(t);B=cv(t+.012);}else if(uMor>.999){A=cb(t);B=cb(t+.012);}else{float k=clamp(uMor*1.5-fract(m.x*5.)*.32-.12,0.,1.);k=k*k*(3.-2.*k);A=mix(cv(t),cb(t),k);B=mix(cv(t+.012),cb(t+.012),k);vec3 z=sin(A.yzx*1.3+uT)*.8*k*(1.-k)*4.;A+=z;B+=z;}if(uLive<.5||m.z<1.5){A=live(A);B=live(B);}vec4 s=uVP*vec4(A,1),e=uVP*vec4(B,1);if(s.w<.3||e.w<.3){gl_Position=vec4(2,2,2,1);return;}
 vec2 d=e.xy/e.w*uRes-s.xy/s.w*uRes;float L=length(d);d=L>1e-4?d/L:vec2(1,0);float br,w=.011,g=0.,dim=1.;
 if(uLive>.5){float h=m.x,x=t-h;w=m.y;g=m.z<1.5?m.z:m.z-2.;br=m.w*(h<0.?1.:(x<0.?.50*exp(x*1.2)+2.2*exp(x*16.):exp(-x*x*3000.)*1.5));if(h<0.){float y=t-fract(uT*.45-h);br*=.8+1.1*exp(-y*y*220.);}}
 else{int ka=int(m.y+.5),kb=int(m.z+.5);vec4 G=mix(uL[ka],uL[kb],smoothstep(.2,.8,t));float act=G.x;dim=G.y*uDim;float h=fract(uT*(.055+.03*fract(m.x*7.))+m.x),x=t-h,pu=exp(-x*x*1600.)*1.6+(x<0.?exp(x*16.)*.45:0.);if(kb==9&&ka<9)pu*=.7;br=m.w*(.050+act*.09-uClear*.024+uLevel*.12)+pu*(.24+act*.55)*m.w*step(fract(m.x*13.),uCalm);
  if(uMor>0.){w=mix(w,.013,uMor);br*=mix(1.,ka==kb?.7:kb==9?1.6:3.0,uMor);}float core=length(A-MIND);br*=smoothstep(.15,1.6,core)*.75+.25;if(ka==9)br=m.w*(.20+uFlare*.32)*(1.-t*.75);}
 float px=w*uPx/s.w*2.2,W=clamp(px,1.35,uMor>.5?7.:60.),thin=min(1.,.30+.70*px/W);vC=mix(mix(c0,c1,smoothstep(.30,.70,t)),GOLD,g)*br*thin*dim*haze(s.w)*mix(1.,smoothstep(.5,2.6,s.w),uMor);vX=q.y;gl_Position=vec4(s.xy+vec2(-d.y,d.x)*q.y*W/uRes*2.*s.w,s.z,s.w);}`;
const STRAND_F=V3+`in vec3 vC;in float vX;out vec4 o;void main(){o=vec4(vC*exp(-vX*vX*4.),0);}`;
const PT_V=V3+UNI+`layout(location=0)in vec3 p;layout(location=1)in vec3 c;layout(location=2)in vec3 m;out vec3 vC;flat out float vK;
void main(){int k=int(m.y+.5);vec3 q=p;float br=1.,sz=m.x,cap=48.;if(k==0){float a=uT*.06,s=sin(a),z=cos(a);q.xz=mat2(z,s,-s,z)*q.xz;q=q*(1.+uLevel*.34+uFlare*.14+.05*sin(uT*2.+m.z*9.))*1.05+MIND;br=.34+uFlare*.30+uLevel*.34;}
 else if(k==2){q=live(p+MIND);br=(.35+uFlare*.5)*(.7+.3*sin(uT*(1.+m.z*2.)+m.z*40.));}else if(k==1){q=live(p);br=uDim*uDim*uGrow*(1.1+.5*sin(uT*1.6+m.z*50.))*haze(length(uEye-p));}else if(k==3)br=.30+.15*sin(uT*.8+m.z*40.);else if(k>=4){cap=700.;if(k==4)q=live(p);}
 vec4 s=uVP*vec4(q,1);if(s.w<.5){gl_Position=vec4(2,2,2,1);return;}vK=float(k);vC=c*br*smoothstep(.5,3.,s.w)*exp(-s.w*.008);gl_Position=s;gl_PointSize=clamp(k>=4?sz*uPx*2./s.w:sz*uPx*.026/s.w,1.4,cap);}`;
const PT_F=V3+`in vec3 vC;flat in float vK;out vec4 o;void main(){vec2 d=gl_PointCoord*2.-1.;float r=dot(d,d);if(r>1.)discard;if(vK>4.5){float R=sqrt(r),w=fwidth(R);o=vec4(vC*((1.-smoothstep(w,w*2.2,abs(R-.86)))+exp(-abs(R-.86)*16.)*.35*(1.-R)),0);return;}if(vK>3.5){o=vec4(vC*(exp(-r*5.)-.0067),0);return;}o=vec4(vC*(exp(-r*7.)*1.25+exp(-r*2.4)*.22-.02),0);}`;
// a cell: a soft glassy skin round the small object
const SOMA_V=V3+UNI+`layout(location=0)in vec3 p;layout(location=1)in vec4 iP;layout(location=2)in vec4 iG;layout(location=3)in vec3 iK;out vec3 vW,vN,vC,vD;out vec4 vA;void main(){int g=int(iK.x+.5);float z=iK.y*40.;float d=1.+.10*sin(p.x*4.+z)+.10*sin(p.y*5.+z*1.7)+.08*sin(p.z*4.5+z*.7+uT*.6);vN=normalize(p+vec3(cos(p.x*4.+z),cos(p.y*5.+z*1.7),0.)*-.16);vW=live(iP.xyz)+p*d*iP.w*.74*smoothstep(0.,.5,uGrow);vC=mix(uK[g].rgb,GOLD,iG.z);vD=mix(uJ[g].rgb,GOLD,iG.z);vA=vec4(iG.x,iG.y*uL[g].y,uL[g].x,iG.z);gl_Position=uVP*vec4(vW,1);if(iP.w<.004)gl_Position=vec4(2,2,2,1);}`;
const SOMA_F=V3+UNI+ENV+`in vec3 vW,vN,vC,vD;in vec4 vA;out vec4 o;void main(){vec3 V=uEye-vW;float d=length(V);V/=d;vec3 N=normalize(vN);float nv=max(dot(N,V),0.),f=pow(1.-nv,2.);vec3 c=mix(vC,vD,f*.22)*(.12+f*(.62+vA.x*.55)+vA.z*.12)+env(reflect(-V,N))*(.05+.35*f)+vC*pow(nv,4.)*(.05+vA.x*.10)+vec3(1)*pow(max(dot(N,normalize(normalize(vec3(-.45,.8,.42))+V)),0.),60.)*.7;float a=clamp(.14+f*.66,0.,.92),k=uGrow*mix(1.,min(vA.y,1.4),.95)*haze(d)*smoothstep(.5,1.6,d);o=vec4(c*k,a*min(k,1.));}`;
// arms: tapering, branching, swaying; a faint spark now and then runs along them
const ARM_V=V3+UNI+`layout(location=0)in vec3 p;layout(location=1)in vec3 t;layout(location=2)in vec4 m;layout(location=3)in vec4 iP;layout(location=4)in vec4 iG;layout(location=5)in vec3 iK;out vec3 vC,vD;out vec4 vA;out float vX;uniform float uBig;
void main(){int g=int(iK.x+.5);float z=iK.y*6.283,c=cos(z),s=sin(z),c2=cos(z*2.7),s2=sin(z*2.7);mat3 R=mat3(c,0,-s,0,1,0,s,0,c)*mat3(1,0,0,0,c2,s2,0,-s2,c2);float tt=m.z;vec3 q=p+sin(p.yzx*1.7+uT*vec3(.8,.67,.74)+m.w*6.)*tt*(.07+uLevel*.42);vec3 T=R*t,w=live(iP.xyz)+R*q*iP.w;vec3 V=uEye-w;float d=length(V);V/=d;
 float r=m.y*iP.w*smoothstep(.35,2.6,d)*smoothstep(uGrow*1.2+.001,uGrow*1.2-.16,tt)*(uBig>.5?smoothstep(-.01,.16,tt):1.+1.7*exp(-tt*16.)),px=r*uPx/d,W=max(px,.62),th=min(1.,px/.62);vec3 sd=normalize(cross(T,V));w+=sd*m.x*W*d/uPx;vX=m.x;vC=mix(uK[g].rgb,GOLD,iG.z);vD=mix(uJ[g].rgb,GOLD,iG.z);float h=fract(uT*.16+m.w+iK.y*7.)*3.,x=(1.-tt)-h;float pu=exp(-x*x*90.);
 vA=vec4(iG.x,iG.y*uL[g].y*th*haze(d)*(1.-tt*.45)*(uBig>.5?.55+uFlare*.7:1.),pu,uL[g].x);gl_Position=uVP*vec4(w,1);if(iP.w<.004||r<=0.)gl_Position=vec4(2,2,2,1);}`;
const ARM_F=V3+UNI+`in vec3 vC,vD;in vec4 vA;in float vX;out vec4 o;void main(){float n=sqrt(max(0.,1.-vX*vX));vec3 c=vC*(.06+.36*n*n+vA.x*.38+vA.w*.10)+mix(vC,vD,.30)*(1.-n)*.34+mix(vC,vec3(1),.5)*vA.z*.9*n+vec3(.9,.95,1.)*pow(n,14.)*.16;if(n<.22)discard;float k=min(vA.y,1.6);o=vec4(c*k,min(k,.96));}`;
// a soft light round every cell, so far ones are gentle points
const HALO_V=V3+UNI+`layout(location=0)in vec4 iP;layout(location=1)in vec4 iG;layout(location=2)in vec3 iK;out vec3 vC;void main(){int g=int(iK.x+.5);vec4 s=uVP*vec4(live(iP.xyz),1);float d=s.w;vC=mix(uK[g].rgb,GOLD,iG.z)*(.10+iG.x*.35+uL[g].x*.18)*iG.y*uL[g].y*uGrow*haze(d)*smoothstep(4.,13.,d);gl_Position=s;gl_PointSize=clamp(iP.w*uPx*5.2/d,2.,260.);if(d<.8||iP.w<.004)gl_Position=vec4(2,2,2,1);}`;
const HALO_F=V3+`in vec3 vC;out vec4 o;void main(){vec2 d=gl_PointCoord*2.-1.;float r=dot(d,d);if(r>1.)discard;o=vec4(vC*(exp(-r*4.5)-.0111),0);}`;
// the ring under the brain: where your voice goes in
const FLOOR_V=V3+UNI+`out vec2 vU;out float vD;void main(){vec2 p=vec2(gl_VertexID&1,gl_VertexID>>1)*2.-1.;vU=p*9.;vec4 s=uVP*vec4(vec3(2.45,-6.35,0.)+vec3(vU.x,0,vU.y),1);vD=s.w;gl_Position=s;}`;
const FLOOR_F=V3+UNI+`in vec2 vU;in float vD;out vec4 o;uniform vec3 uV;void main(){float r=length(vU),a=atan(vU.y,vU.x),w=fwidth(r);if(r>9.)discard;float l=0.;
 for(int i=0;i<3;i++){float R=i==0?1.2:i==1?2.5:4.6;l+=(1.-smoothstep(w*.6,w*2.,abs(r-R)-.006))*(i==0?.9:i==1?.5:.24);}
 float t=a*72./6.28318;l+=smoothstep(.16,.08,abs(fract(t)-.5))*step(2.62,r)*step(r,2.62+.12+.12*step(.95,fract(floor(t)/6.+.99)))*.35;
 l+=pow(max(sin(r*3.4-uT*6.),0.),12.)*exp(-r*.34)*uV.x*1.5;vec3 c=mix(vec3(.22,.36,1.),vec3(.45,.75,1.),uV.x)*l*(.42+uV.x*.6);
 vec2 q=(vU+vec2(2.3,0.))*vec2(.72,1.25);float pool=exp(-dot(q,q)*.055);c+=mix(vec3(.30,.05,.34),vec3(.0,.22,.24),smoothstep(-5.,5.,vU.x))*pool*.22;o=vec4(c*uV.y*(1.-smoothstep(5.,9.,r)),0);}`;
const TRI_V=V3+`out vec2 u;void main(){vec2 p=vec2((gl_VertexID<<1)&2,gl_VertexID&2);u=p;gl_Position=vec4(p*2.-1.,0,1);}`;
const SKY_F=V3+`in vec2 u;out vec4 o;uniform mat3 uB;uniform vec2 uTan,uSh;uniform float uT,uE;
float h(vec3 p){p=fract(p*.3183+.1);p*=17.;return fract(p.x*p.y*p.z*(p.x+p.y+p.z));}
float n(vec3 x){vec3 i=floor(x),f=fract(x);f=f*f*(3.-2.*f);return mix(mix(mix(h(i),h(i+vec3(1,0,0)),f.x),mix(h(i+vec3(0,1,0)),h(i+vec3(1,1,0)),f.x),f.y),mix(mix(h(i+vec3(0,0,1)),h(i+vec3(1,0,1)),f.x),mix(h(i+vec3(0,1,1)),h(i+vec3(1,1,1)),f.x),f.y),f.z);}
void main(){vec2 q=u*2.-1.-uSh;vec3 r=normalize(uB*vec3(q*uTan,-1.));float a=n(r*2.2+4.),b=n(r*4.6+a*1.5+uT*.006);float m=smoothstep(.40,.95,a*.62+b*.50);
 vec3 s=vec3(.0045,.005,.017)+vec3(.012,.012,.045)*exp(-abs(r.y+.1)*2.6);s+=mix(vec3(.16,.03,.20),vec3(.01,.10,.22),b)*m*.12;float v=dot(q,q);s+=vec3(.030,.026,.095)*exp(-v*2.2)*uE;o=vec4(s,1);}`;
const BLUR_F=V3+`in vec2 u;out vec4 o;uniform sampler2D s;uniform vec2 d;uniform float uTh;void main(){vec3 c=texture(s,u).rgb*.227;float w[4]=float[](.194,.121,.054,.016);for(int i=0;i<4;i++){vec2 k=d*float(i+1);c+=(texture(s,u+k).rgb+texture(s,u-k).rgb)*w[i];}if(uTh>0.){float m=max(c.r,max(c.g,c.b));c*=smoothstep(.10,uTh,m);}o=vec4(min(c,vec3(6)),1);}`;
const COMP_F=V3+`in vec2 u;out vec4 o;uniform sampler2D s,b1,b2,sk;uniform vec2 uRes,uC;uniform float uS,uE,uTurn,uRay,uWarp;
void main(){vec2 v=(u-.5);float vv=dot(v,v);vec2 k=v*uWarp*vv*.012;vec3 c=texture(s,u).rgb;if(uWarp>.02){c.r=texture(s,u-k).r;c.b=texture(s,u+k).b;}
 vec3 g1=texture(b1,u).rgb,g2=texture(b2,u).rgb;c+=g1*.30+g2*.42+texture(sk,u).rgb*(1.-.0*vv);
 vec2 p=(vec2(u.x,1.-u.y)*uRes-uC)/uS;float r=length(p),a=atan(p.y,p.x)+uTurn;float ray=pow(abs(cos(a*2.)),110.)*exp(-r*1.3)+pow(abs(cos(a*2.+.7854)),80.)*exp(-r*2.6)*.6;
 c+=(vec3(.42,.52,1.)*(exp(-r*4.)*.34+exp(-r*1.2)*.07)+vec3(.9,.95,1)*ray*.30+vec3(1)*exp(-r*r*46.)*1.1)*uE*uRay;
 c*=1.-vv*.70;float pk=max(c.r,max(c.g,c.b))+1e-4,pt=clamp((pk*(2.51*pk+.03))/(pk*(2.43*pk+.59)+.14),0.,1.);vec3 tm=clamp((c*(2.51*c+.03))/(c*(2.43*c+.59)+.14),0.,1.);c=mix(tm,c/pk*pt,.70);float gy=dot(c,vec3(.3,.59,.11));c=max(mix(vec3(gy),c,1.12),vec3(0));o=vec4(c+(fract(sin(dot(gl_FragCoord.xy,vec2(12.9898,78.233)))*43758.5)-.5)/255.,1);}`;
const AA_F=V3+`in vec2 u;out vec4 o;uniform sampler2D s;uniform vec2 d;float L(vec3 c){return dot(c,vec3(.3,.59,.11));}
void main(){vec3 m=texture(s,u).rgb;float a=L(texture(s,u+d*vec2(-1,-1)).rgb),b=L(texture(s,u+d*vec2(1,-1)).rgb),c=L(texture(s,u+d*vec2(-1,1)).rgb),e=L(texture(s,u+d).rgb),l=L(m),mn=min(l,min(min(a,b),min(c,e))),mx=max(l,max(max(a,b),max(c,e)));
 if(mx-mn<max(.03,mx*.11)){o=vec4(m,1);return;}vec2 v=vec2(-((a+b)-(c+e)),(a+c)-(b+e));float r=max((a+b+c+e)*.03125,.0078);v=clamp(v/(min(abs(v.x),abs(v.y))+r),-8.,8.)*d;
 vec3 A=.5*(texture(s,u+v*(-1./6.)).rgb+texture(s,u+v*(1./6.)).rgb),B=A*.5+.25*(texture(s,u-v*.5).rgb+texture(s,u+v*.5).rgb);float lb=L(B);o=vec4(lb<mn||lb>mx?A:B,1);}`;
