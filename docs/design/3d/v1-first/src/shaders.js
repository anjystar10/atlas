// ---------------------------------------------------------------- shaders
const V3='#version 300 es\nprecision highp float;precision highp int;\n';
const UNI=`layout(std140)uniform World{mat4 uVP;vec4 wEye,wVel,wLead,wRes;mat3 uMR;vec4 uG[24];vec4 wD[24];vec4 uP[10];vec4 wK[10];};
#define uEye wEye.xyz
#define uT wEye.w
#define uVel wVel.xyz
#define uLevel wVel.w
#define uLead wLead.xyz
#define uFlare wLead.w
#define uRes wRes.xy
#define uE wRes.z
#define uPx wRes.w
#define uD(i) wD[i].x
#define uK(i) wK[i].xyz
const vec3 GOLD=vec3(1.,.68,.20);const float MS=3.0;
`;
const SOLID_V=V3+UNI+`
layout(location=0)in vec3 p;layout(location=1)in vec3 n;layout(location=2)in float e;
layout(location=3)in vec3 iP;layout(location=4)in vec3 iS;layout(location=5)in vec4 iQ;layout(location=6)in vec3 iC;layout(location=7)in vec4 iK;layout(location=8)in float iSpin;
uniform int uMesh;uniform float uMirror;
out vec3 vW,vN,vC,vL;out vec4 vK;out float vE;flat out int vG;flat out float vAs;
vec3 rot(vec4 q,vec3 v){return v+2.*cross(q.xyz,cross(q.xyz,v)+q.w*v);}
void main(){int g=int(iK.y+.5),k=int(iK.x+.5);vec3 S=iS,l,m=n;
 if(k==5){float a=iK.w;S.y*=.22+uLevel*(.75+.8*sin(a*4.+uT*9.)*sin(a*3.-uT*5.3)+.5*sin(a*11.+uT*13.))+.08*sin(uT*1.4+a*2.);S.y=max(S.y,.02);}
 if(uMesh==1)l=vec3(p.x*S.x,0,p.z*S.x)+n*S.y;          // ring: radius, thickness
 else if(uMesh==5){float r=iK.w;l=p*(S-r)+n*r;}         // rounded box
 else{l=p*S;m=normalize(n/S);}
 if(k==5)l.y+=S.y;
 float a=iSpin*uT;if(iSpin!=0.){float c=cos(a),s=sin(a);l.xz=mat2(c,-s,s,c)*l.xz;m.xz=mat2(c,-s,s,c)*m.xz;}
 vec3 w=iP+rot(iQ,l);m=rot(iQ,m);
 if(uMirror>.5){if(g>9||uP[min(g,9)].w<=0.){gl_Position=vec4(2,2,2,1);return;}w.y=2.*uP[g].y-w.y;m.y=-m.y;}
 vAs=iS.x/iS.y;vW=w;vN=m;vC=iC;vK=iK;vE=e;vL=uMesh==5?l/S:p;vG=g;gl_Position=uVP*vec4(w,1);}`;
const ENV=`
vec3 env(vec3 r){vec3 c=mix(vec3(.012,.015,.05),vec3(.07,.09,.30),smoothstep(-.4,.9,r.y));
 c+=vec3(.50,.58,1.)*smoothstep(.10,.0,abs(r.y-.62))*.55+vec3(.55,.30,1.)*smoothstep(.965,.995,dot(r,normalize(vec3(-.7,.25,.6))))*1.1+vec3(.3,.75,1.)*smoothstep(.97,.995,dot(r,normalize(vec3(.8,.35,.4))))*.9;return c;}
float hsh(vec2 p){return fract(sin(dot(p,vec2(12.9898,78.233)))*43758.5453);}
vec3 fog(vec3 c,float d){return mix(vec3(.006,.008,.03),c,exp(-d*.0125));}
`;
const SOLID_F=V3+UNI+ENV+`
in vec3 vW,vN,vC,vL;in vec4 vK;in float vE;flat in int vG;flat in float vAs;out vec4 o;uniform float uMirror;
void main(){vec4 G=uG[vG];if(G.w<.995&&hsh(gl_FragCoord.xy)>G.w)discard;
 int k=int(vK.x+.5);float glow=vK.z,A=glow*(.55+G.x*.9);vec3 V=uEye-vW;float d=length(V);V/=d;vec3 N=normalize(vN);if(dot(N,V)<0.)N=-N;
 vec3 col=mix(vC,GOLD,G.y*step(.001,glow));float nv=max(dot(N,V),0.),fr=pow(1.-nv,3.);float ld=length(vW);vec3 L=-vW/max(ld,.01);
 float dif=dot(N,L)*.5+.5,att=uE*1.25/(1.+ld*.035);vec3 key=mix(vec3(.62,.72,1.),uLead,.35)*att;float sp=pow(max(dot(N,normalize(L+V)),0.),48.);
 vec3 c;float ln=1.-smoothstep(.4,1.9,vE/max(fwidth(vE),1e-5));
 if(k==1||k==5){c=col*(A*1.15+.04)+vec3(1)*A*pow(nv,3.)*.45;if(k==5)c*=.35+.65*smoothstep(-1.,1.,vL.y);}
 else if(k==2){vec2 q=vL.xy;float zz=min(1.,vAs*1.6);vec2 qq=(q*vec2(vAs,1.)-vec2(0,.12))/zz;float r=length(qq);c=vec3(.012,.016,.06)+env(reflect(-V,N))*.18*(.3+fr);
   if(vL.z>.5){float a=atan(qq.y,qq.x);float ray=pow(abs(cos(a*2.)),60.)*exp(-r*5.);c+=col*(exp(-r*4.5)*.9+smoothstep(.03,.0,abs(r-.42))*.5)*glow+vec3(1)*(exp(-r*r*120.)+ray*.7)*glow;
    c+=vec3(.55,.62,1.)*step(abs(q.x),.5)*smoothstep(.035,.02,abs(q.y+.62))*.35*glow+vec3(.55,.62,1.)*step(abs(q.x),.32)*smoothstep(.03,.015,abs(q.y+.76))*.2*glow;}
   c+=col*fr*.5;}
 else{vec3 r=reflect(-V,N);c=col*(.055+.24*dif*dif*att)+env(r)*(k==3?.75:.42)*(.35+.9*fr)+key*(sp*(k==4?.25:1.1)+fr*dif*.7);if(k==3)c+=vec3(.16,.19,.42)*dif*dif*att*.55;
   if(k==0){c+=col*A*(.16+.55*nv*nv)*(.55+.45*vL.y)+col*ln*(.34+A*1.25);c+=vec3(.9,.95,1)*pow(max(dot(refract(-V,N,.72),L),0.),12.)*A*.35;}
   if(k==4)c+=col*ln*(.25+A*1.6)+col*A*.10;}
 c*=uD(vG);if(uMirror>.5){vec4 P=uP[vG];if(uEye.y<P.y+.05||vW.y>P.y)discard;float t=(P.y-uEye.y)/(vW.y-uEye.y);vec3 h=mix(uEye,vW,t);if(length(h.xz-P.xz)>P.w-.03)discard;c*=.62*exp(-(P.y-vW.y)*.42);}
 o=vec4(fog(c,d),1);}`;
// platforms: dark polished glass with engraved rings; the reflection shows through
const PLAT_V=V3+UNI+`layout(location=0)in vec2 p;out vec3 vW;out vec2 vU;flat out int vG;void main(){int g=gl_InstanceID;vG=g;vec4 P=uP[g];vU=p;vW=P.xyz+vec3(p.x,0,p.y)*max(P.w,0.);gl_Position=P.w>0.?uVP*vec4(vW,1):vec4(2,2,2,1);}`;
const PLAT_F=V3+UNI+ENV+`in vec3 vW;in vec2 vU;flat in int vG;out vec4 o;
void main(){float r=length(vU);if(r>1.)discard;vec4 G=uG[vG];if(G.w<.995&&hsh(gl_FragCoord.xy)>G.w)discard;vec3 V=uEye-vW;float d=length(V);V/=d;float fr=pow(1.-abs(V.y),4.),R=uP[vG].w,w=fwidth(r);
 vec3 k=mix(uK(vG),GOLD,G.y);float a=atan(vU.y,vU.x);
 float edge=smoothstep(1.-w*2.6-.004,1.-w*.8,r),in1=1.-smoothstep(0.,w*1.3,abs(r-.955)),in2=1.-smoothstep(0.,w*1.2,abs(r-.62)),in3=1.-smoothstep(0.,w*1.2,abs(r-.3));
 float ta=a*36./6.28318,tick=(1.-smoothstep(0.,fwidth(ta)*1.3,abs(fract(ta)-.5)))*step(.90,r)*step(r,.945);
 float ld=length(vW);vec3 L=-vW/ld;float sp=pow(max(normalize(L+V).y,0.),420.)*uE;
 vec3 c=k*(edge*(1.3+G.x*1.2)+in1*.30+in2*.10+in3*.07+tick*.22+.035*(1.-r)+G.x*.05*exp(-r*2.))+env(reflect(-V,vec3(0,1,0)))*(.05+.35*fr)+mix(k,vec3(.8,.86,1.),.4)*sp*.35;
 float rp=0.;if(vG==9)rp=pow(max(sin(r*16.-uT*5.5),0.),10.)*exp(-r*1.4)*uLevel;c+=k*rp*.9;
 o=vec4(fog(c*uD(vG),d),mix(.66,.42,fr));}`;
// light: walls, barriers, glows, beams
const PANEL_F=V3+UNI+ENV+`in vec3 vW,vN,vC,vL;in vec4 vK;in float vE;flat in int vG;out vec4 o;uniform vec4 uHit;
void main(){vec4 G=uG[vG];int k=int(vK.x+.5);vec3 col=mix(vC,GOLD,G.y);vec2 q=vL.xy;float g=vK.z,a=0.,d=length(uEye-vW);vec2 w=fwidth(q);
 if(k==0){vec2 s=vec2(length(dFdx(vW)),length(dFdy(vW)));vec2 e=(1.-abs(q))/w;float b=1.-smoothstep(.5,2.2,min(e.x,e.y));vec2 gq=q*vec2(9.,5.),gw=fwidth(gq);vec2 ga=abs(fract(gq)-.5)/gw;float gr=1.-smoothstep(0.,1.1,min(.5/gw.x-ga.x,.5/gw.y-ga.y));
  float f=vK.w,lv=q.y*.5+.5;float hd=length(vW-uHit.xyz),ht=uHit.w,rp=ht<1.6?exp(-abs(hd-ht*2.6)*5.)*(1.6-ht)*1.5+exp(-hd*3.)*max(0.,.7-ht)*2.:0.;
  a=b*.85+gr*.10+.035+smoothstep(.3,1.,q.y)*.05+rp*(.5+gr*1.5);if(f>0.)a+=lv<f?.20:0.,a+=(1.-smoothstep(0.,2.4,abs(lv-f)/fwidth(lv)))*1.1;a*=g*(.75+G.x*.5);}
 else if(k==1){float x=q.x*5.,bar=exp(-pow(abs(fract(x)-.5)*2.,2.)*22.);float r=.8+.2*sin(uT*2.2);vec2 e=(1.-abs(q))/w;float b=1.-smoothstep(.5,2.5,min(e.x,e.y));a=(bar*(.75+.25*sin(q.y*9.-uT*3.))+b*1.1+.13)*g*r;}
 else if(k==2){float r=length(q);a=(exp(-r*r*5.)-.0067)*g*step(r,1.);if(vG<6&&abs(vN.y)<.95)a*=smoothstep(0.,1.1,vW.y-uP[vG].y);}
 else if(k==4){a=(exp(-q.x*q.x*30.)*.75+exp(-q.x*q.x*5.)*.2)*smoothstep(1.,-.2,q.y)*smoothstep(-1.,-.9,q.y)*g;}
 else if(k==6){float r=length(q),wr=fwidth(r);a=(1.-smoothstep(0.,wr*1.6,abs(r-.9)))*g+exp(-abs(r-.9)*14.)*g*.35*step(r,1.);}
 o=vec4(col*a*uD(vG)*G.w*exp(-d*.0125),1);}`;
// lines of light. head >= 0: a question travelling; otherwise quiet pulses
const LINE_V=V3+UNI+`
layout(location=0)in vec2 q;layout(location=1)in vec3 a;layout(location=2)in vec3 b;layout(location=3)in vec3 c;layout(location=4)in vec4 m;layout(location=5)in vec2 w;
out vec3 vC;out float vX;
vec3 wob(vec3 p){float k=.05*smoothstep(1.,3.,length(p));return p+k*vec3(sin(p.y*2.1+uT*.7),sin(p.z*2.3+uT*.6),sin(p.x*1.9+uT*.8));}
float rip(vec3 n){return sin(n.x*5.+uT*3.1)*.5+sin(n.y*6.-uT*2.6)*.5+sin(n.z*5.+n.x*3.+uT*3.7)*.5;}
vec3 mem(vec3 p){vec3 n=normalize(p);return n*(1.+uLevel*.17*rip(n)+.018*sin(uT*1.3+n.y*3.));}
void main(){int g=int(m.w+.5);vec3 A=a,B=b,mn=vec3(0);float rim=1.;
 if(g==7){A=uMR*mem(a);B=uMR*mem(b);mn=normalize(mix(A,B,q.x));rim=.16+.84*pow(1.-abs(dot(mn,normalize(uEye))),1.6);A*=MS;B*=MS;}else if(g==6){A=uMR*wob(a)*MS;B=uMR*wob(b)*MS;}
 else if(g==19)B=A+uVel;
 vec4 s=uVP*vec4(A,1),e=uVP*vec4(B,1);if(s.w<.25&&e.w<.25||uG[g].w<.01){gl_Position=vec4(2,2,2,1);return;}float t0=m.x,t1=m.y;
 if(s.w<.25){float k=(.25-s.w)/(e.w-s.w);s=mix(s,e,k);t0=mix(t0,t1,k);}else if(e.w<.25){float k=(.25-e.w)/(s.w-e.w);e=mix(e,s,k);t1=mix(t1,t0,k);}
 vec2 S=s.xy/s.w*uRes*.5,E=e.xy/e.w*uRes*.5,d=E-S;float L=length(d);d=L>.01?d/L:vec2(1,0);vec2 n=vec2(-d.y,d.x);vec4 P=mix(s,e,q.x);
 float px=w.x*uPx/P.w*2.2;if(g==19)px=min(px,2.4);float W=max(px,1.5),thin=min(1.,.35+.65*px/W);float t=mix(t0,t1,q.x);vec4 G=uG[g];float act=G.x,br;
 if(g==19){br=w.y*(.6+.4*sin(uT*.8+m.z*50.))/(1.+L*.05);W=max(px,1.3);}
 else if(g==7)br=w.y*(.5+uLevel*1.1)*rim+pow(max(dot(mn,normalize(vec3(cos(uT*.9),sin(uT*.55)*.6,sin(uT*.9)*.5+.45))),0.),7.)*uFlare*1.6;
 else if(G.z>=0.){float x=t-G.z;br=w.y*(.35+act*.6)+(x<0.?.55*exp(x*2.2)+1.6*exp(x*14.):exp(-x*x*3000.)*1.5)*step(G.z,1.6);}
 else{float h=fract(uT*(.10+.16*act)+m.z),x=t-h,pu=exp(-x*x*900.)*1.9+(x<0.?exp(x*8.)*.42:0.);br=w.y*(.42+act*1.15)+pu*(.10+act*1.2)*(1.-.35*t)*w.y*3.2;if(g==6)br*=1.-t*.55;}
 vC=mix(c,GOLD,G.y)*br*thin*uD(g)*G.w*exp(-P.w*.0125);vX=q.y;vec2 o=n*q.y*W+(g==19?d*(q.x*2.-1.)*W*.5:vec2(0));gl_Position=vec4(P.xy+o/uRes*2.*P.w,P.z,P.w);}`;
const LINE_F=V3+`in vec3 vC;in float vX;out vec4 o;void main(){o=vec4(vC*exp(-vX*vX*4.5),1);}`;
const PT_V=V3+UNI+`
layout(location=0)in vec3 p;layout(location=1)in vec3 c;layout(location=2)in vec4 m;out vec3 vC;
float rip(vec3 n){return sin(n.x*5.+uT*3.1)*.5+sin(n.y*6.-uT*2.6)*.5+sin(n.z*5.+n.x*3.+uT*3.7)*.5;}
void main(){int g=int(m.y+.5),k=int(m.w+.5);vec3 q=p;float br=1.,sz=m.x;
 if(k==0){q*=1.+uLevel*.32+uFlare*.12+.05*sin(uT*2.+m.z*9.);br=.40+uG[6].x*.34+uLevel*.34;q=uMR*q*MS;}
 else if(k==1){vec3 n=normalize(p);q=uMR*n*(1.+uLevel*.17*rip(n)+.018*sin(uT*1.3+n.y*3.));br=(.62+uLevel*.9)*(.16+.84*pow(1.-abs(dot(normalize(q),normalize(uEye))),1.6))+pow(max(dot(normalize(q),normalize(vec3(cos(uT*.9),sin(uT*.55)*.6,sin(uT*.9)*.5+.45))),0.),7.)*uFlare*2.4;q*=MS;}
 else if(k==2){float a=.05*smoothstep(1.,3.,length(p));q=uMR*(p+a*vec3(sin(p.y*2.1+uT*.7),sin(p.z*2.3+uT*.6),sin(p.x*1.9+uT*.8)))*MS;br=(.62+uG[6].x*1.)*(.75+.25*sin(uT*(1.+m.z*2.)+m.z*40.));}
 vec4 s=uVP*vec4(q,1);if(s.w<.4){gl_Position=vec4(2,2,2,1);return;}vC=mix(c,GOLD*1.1,uG[g].y)*br*uD(g)*smoothstep(.4,3.,s.w)*exp(-s.w*.0125);gl_Position=s;gl_PointSize=clamp(sz*uPx*.050/s.w,1.4,48.);}`;
const PT_F=V3+`in vec3 vC;out vec4 o;void main(){vec2 d=gl_PointCoord*2.-1.;float r=dot(d,d);if(r>1.)discard;o=vec4(vC*(exp(-r*7.)*1.25+exp(-r*2.4)*.22-.02),1);}`;
const TRI_V=V3+`out vec2 u;void main(){vec2 p=vec2((gl_VertexID<<1)&2,gl_VertexID&2);u=p;gl_Position=vec4(p*2.-1.,0,1);}`;
const SKY_F=V3+`in vec2 u;out vec4 o;uniform mat3 uB;uniform vec2 uTan,uSh;uniform vec3 uLead,uMd;uniform float uT,uE;
float h(vec3 p){p=fract(p*.3183+.1);p*=17.;return fract(p.x*p.y*p.z*(p.x+p.y+p.z));}
float n(vec3 x){vec3 i=floor(x),f=fract(x);f=f*f*(3.-2.*f);return mix(mix(mix(h(i),h(i+vec3(1,0,0)),f.x),mix(h(i+vec3(0,1,0)),h(i+vec3(1,1,0)),f.x),f.y),mix(mix(h(i+vec3(0,0,1)),h(i+vec3(1,0,1)),f.x),mix(h(i+vec3(0,1,1)),h(i+vec3(1,1,1)),f.x),f.y),f.z);}
void main(){vec2 q=u*2.-1.-uSh;vec3 r=normalize(uB*vec3(q*uTan,-1.));float a=n(r*2.6+4.),b=n(r*5.5+a*1.5+uT*.01),c=n(r*12.+b*2.);
 float m=smoothstep(.42,.95,a*.6+b*.42+c*.16);vec3 s=vec3(.010,.012,.040)+vec3(.030,.036,.125)*exp(-abs(r.y+.05)*2.2);
 s+=mix(vec3(.13,.07,.42),vec3(.05,.10,.40),b)*m*.20*(.5+.7*a);float d=max(dot(r,uMd),0.);s+=mix(vec3(.30,.26,1.),uLead,.6)*(pow(d,10.)*.085+pow(d,60.)*.10)*uE;o=vec4(s,1);}`;
const BLUR_F=V3+`in vec2 u;out vec4 o;uniform sampler2D s;uniform vec2 d;uniform float uTh;void main(){vec3 c=texture(s,u).rgb*.227;float w[4]=float[](.194,.121,.054,.016);for(int i=0;i<4;i++){vec2 k=d*float(i+1);c+=(texture(s,u+k).rgb+texture(s,u-k).rgb)*w[i];}if(uTh>0.){float m=max(c.r,max(c.g,c.b));c*=smoothstep(.02,uTh,m);}o=vec4(min(c,vec3(6)),1);}`;
const COMP_F=V3+`in vec2 u;out vec4 o;uniform sampler2D s,b1,b2,sk;uniform vec2 uRes,uC;uniform float uS,uE,uTurn,uRay,uWarp,uVeil,uVW;uniform vec3 uLead;
void main(){vec2 v=(u-.5);float vv=dot(v,v);vec2 k=v*uWarp*vv*.012;vec3 c=texture(s,u).rgb;if(uWarp>.02){c.r=texture(s,u-k).r;c.b=texture(s,u+k).b;}
 c+=texture(b1,u).rgb*.62+texture(b2,u).rgb*.80+texture(sk,u).rgb;
 vec2 p=(vec2(u.x,1.-u.y)*uRes-uC)/uS;float r=length(p),a=atan(p.y,p.x)+uTurn;float ray=pow(abs(cos(a*2.)),90.)*exp(-r*1.15)+pow(abs(cos(a*2.+.7854)),70.)*exp(-r*2.3)*.7;
 c+=(mix(uLead,vec3(1),.25)*(exp(-r*4.2)*.5+exp(-r*1.1)*.10)+vec3(.9,.95,1)*ray*.75+vec3(1)*exp(-r*r*60.)*1.3)*uE*uRay;
 c*=1.-vv*.75;c*=1.-uVeil*(1.-smoothstep(.1,1.,u.x/uVW));c=1.-exp(-c*1.28);o=vec4(c+(fract(sin(dot(gl_FragCoord.xy,vec2(12.9898,78.233)))*43758.5)-.5)/255.,1);}`;
