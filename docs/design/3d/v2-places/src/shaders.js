// ---------------------------------------------------------------- shaders
const V3='#version 300 es\nprecision highp float;precision highp int;\n';
const UNI=`layout(std140)uniform World{mat4 uVP;vec4 wEye,wVel,wLead,wRes;mat3 uMR;vec4 uG[24];vec4 wD[24];vec4 uP[24];vec4 wK[24];};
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
// the second colour of every part: what its glass turns into at the edge and its metal picks up from the sky
const vec3 K2[10]=vec3[10](vec3(1.,.42,.86),vec3(1.,.60,.38),vec3(.36,.34,1.),vec3(.16,.78,1.),vec3(.66,.86,1.),vec3(1.,.30,.62),vec3(.62,.74,1.),vec3(.62,.74,1.),vec3(.22,.82,1.),vec3(.52,.50,1.));
vec3 k2(int g){return g==21?vec3(.30,.95,.86):g==23?vec3(.30,.90,.52):K2[min(g,9)];}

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
 if(uMirror>.5){if(uP[g].w<=0.){gl_Position=vec4(2,2,2,1);return;}w.y=2.*uP[g].y-w.y;m.y=-m.y;}
 vAs=iS.x/iS.y;vW=w;vN=m;vC=iC;vK=iK;vE=e;vL=uMesh==5?l/S:p;vG=g;gl_Position=uVP*vec4(w,1);}`;
const ENV=`
float box(float x,float a,float b,float e){return smoothstep(a-e,a+e,x)*(1.-smoothstep(b-e,b+e,x));}
// a studio at night: two big soft boxes, a strip overhead, a warm and a cool side, a dark floor
vec3 env(vec3 r){vec3 c=mix(vec3(.008,.009,.022),vec3(.050,.056,.115),smoothstep(-.5,.9,r.y));float a=atan(r.x,r.z);
 c+=vec3(1.,.985,.96)*box(r.y,.46,.80,.06)*(.50+.50*cos(a*2.+.6))*2.1+vec3(.9,.94,1.)*box(r.y,.16,.26,.03)*box(a,-.6,.9,.12)*.75;
 c+=vec3(.60,.30,1.)*box(a,-2.35,-1.60,.16)*box(r.y,-.12,.46,.12)*.70+vec3(.20,.70,1.)*box(a,1.05,1.65,.16)*box(r.y,-.10,.40,.12)*.60+vec3(1.,.50,.46)*box(a,2.45,2.95,.14)*box(r.y,.0,.30,.12)*.5;
 c+=vec3(.20,.20,.50)*exp(-abs(r.y)*10.)*.30;return c;}
float hsh(vec2 p){return fract(sin(dot(p,vec2(12.9898,78.233)))*43758.5453);}
vec3 fog(vec3 c,float d){return mix(vec3(.010,.010,.036),c,exp(-d*.0092));}
`;
const SOLID_F=V3+UNI+ENV+`
in vec3 vW,vN,vC,vL;in vec4 vK;in float vE;flat in int vG;flat in float vAs;out vec4 o;uniform float uMirror;
void main(){vec4 G=uG[vG];if(G.w<.995&&hsh(gl_FragCoord.xy)>G.w)discard;
 int k=int(vK.x+.5);float glow=vK.z,A=glow*(.55+G.x*.9);vec3 V=uEye-vW;float d=length(V);V/=d;vec3 N=normalize(vN);if(dot(N,V)<0.)N=-N;
 vec3 col=mix(vC,GOLD,G.y*step(.001,glow)),alt=mix(k2(vG),GOLD,G.y);float nv=max(dot(N,V),0.),fr=pow(1.-nv,4.);float ld=length(vW);vec3 L=-vW/max(ld,.01),S=normalize(vec3(-.45,.80,.38));
 float dif=max(dot(N,L)*.62+.38,0.),sun=max(dot(N,S),0.),att=uE*1.5/(1.+ld*.030);vec3 key=mix(vec3(.72,.80,1.),uLead,.30)*att;
 vec3 HL=normalize(L+V),HS=normalize(S+V);vec3 r=reflect(-V,N),c;float up=vL.y*.5+.5,ln=1.-smoothstep(.3,1.5,vE/max(fwidth(vE),1e-5));
 if(k==1||k==5){c=mix(col,alt,.25*(1.-nv))*(A*1.20+.04)+vec3(1)*A*pow(nv,3.)*.42;if(k==5)c*=.35+.65*smoothstep(-1.,1.,vL.y);}
 else if(k==2){vec2 q=vL.xy;c=vec3(.010,.012,.045)+env(r)*.20*(.25+fr);
   if(vL.z>.5){float zz=min(1.,vAs*1.6);vec2 qq=(q*vec2(vAs,1.)-vec2(0,.16))/zz;float R=length(qq),a=atan(qq.y,qq.x);vec3 wall=mix(vec3(.10,.07,.42),vec3(.42,.16,.62),q.y*.5+.5)*.55;c+=wall*glow*(.35+.65*exp(-R*1.6));
    float ray=pow(abs(cos(a*2.)),60.)*exp(-R*5.)+pow(abs(cos(a*2.+.785)),50.)*exp(-R*8.)*.6;float th=pow(abs(sin(a*9.+sin(R*9.)*1.6)),18.)*exp(-R*4.2)*smoothstep(.05,.2,R);
    c+=(mix(col,vec3(1),.2)*(exp(-R*5.)*.9+th*.9)+vec3(1)*(exp(-R*R*130.)+ray*.8))*glow;
    float bar=step(abs(q.x),.62)*smoothstep(.05,.035,abs(q.y+.72));c+=vec3(.50,.55,1.)*bar*.30*glow;float dt=smoothstep(.055,.035,length((q-vec2(.54,-.72))*vec2(vAs,1.)));c+=vec3(.45,.42,1.)*dt*glow;}
   c+=alt*fr*.35;}
 else if(k==6){ // a tower with lit windows: glass skin, dark floors, and more light the higher it goes
   vec3 an=step(vec3(.9995),abs(vL));if(an.y>.5&&abs(N.y)>.7)an.xz=vec2(0);vec2 q=an.x>.5?vec2(vL.z,vL.y):vec2(vL.x,vL.y);if(abs(N.y)>.7){c=col*.10+env(r)*.5+col*ln*.8;}
   else{float fl=vK.w,x=q.x*3.5+4.,y=(q.y*.5+.5)*fl;vec2 id=vec2(floor(x),floor(y)),f=abs(fract(vec2(x,y))-.5),w=fwidth(vec2(x,y));float win=(1.-smoothstep(.36,.36+w.x*1.5,f.x))*(1.-smoothstep(.33,.33+w.y*1.5,f.y));float on=step(.34,hsh(id+an.xz*7.+floor(vW.xz)));float tw=.75+.25*hsh(id*3.1+2.);
     vec3 wc=mix(col,mix(alt,vec3(1.,.96,.88),.35),hsh(id+9.));c=env(r)*(.20+.8*fr)*.9+col*.030;c+=wc*win*mix(.05,tw,on)*A*1.35;c+=col*(1.-win)*.05*A;c+=col*ln*.55*A+alt*fr*.35;}
   c+=key*pow(max(dot(N,HL),0.),80.)*.8;}
 else if(k==7){float t=.5+.5*sin(vL.y*13.+sin(vL.x*5.+vL.z*4.)*1.2);vec3 p=mix(col,col*mix(vec3(.55),alt,.12),t*vK.w);c=p*(.10+.95*dif*dif*att*.55+.75*sun*sun)+p*A*.35+alt*fr*.55*(.3+G.x)+vec3(1)*pow(max(dot(N,HS),0.),40.)*.10+env(r)*.06;}
 else if(k==0){ // coloured glass: dark and clear in the middle, its second colour at the edges, light gathered inside
   float inn=pow(max(dot(refract(-V,N,.70),L),0.),7.),thin=.5+.5*cos(6.283*(nv*1.35+.12));vec3 body=mix(col,alt,clamp(.15+.75*fr+.35*(1.-up),0.,1.));
   c=body*(.03+.20*dif*dif*att+.13*sun)+body*A*(.05+.50*nv*nv)*(.35+.65*up)+env(r)*(.10+.80*fr)+mix(col,vec3(1),.25)*inn*(A*.55+.08)+alt*thin*fr*.50;
   c+=(vec3(1)*pow(max(dot(N,HL),0.),120.)*1.2+vec3(1)*pow(max(dot(N,HS),0.),90.)*.6)*att+body*ln*(.10+A*.65);}
 else{ // metal: k 3 is bright and polished, k 4 dark and satin with a coloured edge light
   bool pol=k==3;vec3 F0=pol?mix(vec3(.62,.66,.80),col,.28):mix(vec3(.11,.12,.20),col,.16);float br=sin(vL.y*90.+vL.x*31.)*.012;vec3 rr=normalize(r+vec3(br));vec3 e0=env(rr),e1=pol?e0:(env(normalize(r+N*.35))+env(normalize(r+N.zxy*.18)))*.5;
   c=(pol?e0:e1)*(F0+(1.-F0)*fr)*(pol?1.05:.85)+F0*(key*dif*dif*.42+vec3(.96,.95,1.)*sun*(pol?.24:.34));c+=F0*key*pow(max(dot(N,HL),0.),pol?160.:34.)*(pol?2.2:.9);
   c+=col*ln*(pol?.05:.10+A*1.15)+col*A*(pol?.0:.05)+alt*fr*(pol?.10:.20);}
 c*=mix(1.,uD(vG),.92);if(uMirror>.5){vec4 P=uP[vG];if(uEye.y<P.y+.05||vW.y>P.y)discard;float t=(P.y-uEye.y)/(vW.y-uEye.y);vec3 h=mix(uEye,vW,t);if(length(h.xz-P.xz)>P.w-.03)discard;c*=.55*exp(-(P.y-vW.y)*.50);}
 o=vec4(min(fog(c,d),vec3(3.2)),1);}`;
// platforms: dark polished glass with engraved rings; the reflection shows through
const PLAT_V=V3+UNI+`layout(location=0)in vec2 p;out vec3 vW;out vec2 vU;flat out int vG;void main(){int g=gl_InstanceID;vG=g;vec4 P=uP[g];vU=p;vW=P.xyz+vec3(p.x,0,p.y)*max(P.w,0.);gl_Position=P.w>0.?uVP*vec4(vW,1):vec4(2,2,2,1);}`;
const PLAT_F=V3+UNI+ENV+`in vec3 vW;in vec2 vU;flat in int vG;out vec4 o;
void main(){float r=length(vU);if(r>1.)discard;vec4 G=uG[vG];if(G.w<.995&&hsh(gl_FragCoord.xy)>G.w)discard;vec3 V=uEye-vW;float d=length(V);V/=d;float fr=pow(1.-abs(V.y),4.),w=fwidth(r);
 vec3 k=mix(uK(vG),GOLD,G.y),k2_=mix(k2(vG),GOLD,G.y);float a=atan(vU.y,vU.x);
 float seg=a*12./6.28318,sw=fwidth(seg),slab=smoothstep(0.,sw*1.6,abs(fract(seg)-.5)-.0)*1.;float inlay=1.-smoothstep(w*.6,w*2.2,abs(r-.925)-.006),in2=1.-smoothstep(w*.5,w*1.8,abs(r-.60)-.002),in3=1.-smoothstep(w*.5,w*1.8,abs(r-.28)-.002);
 float joint=(1.-smoothstep(sw*.4,sw*1.6,abs(fract(seg)-.5)))*step(.60,r)*step(r,.925);float bev=smoothstep(.955,.985,r);
 float ld=length(vW);vec3 L=-vW/ld;float sp=pow(max(normalize(L+V).y,0.),260.)*uE;
 vec3 stone=mix(vec3(.020,.022,.060),k*.10,.45)*(1.+.25*hsh(floor(vec2(seg+.5,step(.6,r)*3.+step(.28,r)))));vec3 c=stone*(1.2+uE*.6)+mix(k,k2_,r)*(inlay*(.80+G.x*.75)+in2*.20+in3*.12-joint*.0+G.x*.085*exp(-r*2.2))+env(reflect(-V,vec3(0,1,0)))*(.022+.30*fr)+mix(k,vec3(.8,.86,1.),.4)*sp*.40;c*=1.-joint*.55;c+=mix(k,vec3(.7,.8,1.),.4)*bev*.10;
 float rp=0.;if(vG==9)rp=pow(max(sin(r*16.-uT*5.5),0.),10.)*exp(-r*1.4)*uLevel;c+=k*rp*.9;
 o=vec4(fog(c*mix(1.,uD(vG),.9),d),mix(.70,.45,fr));}`;
// ---- the living map: mountains drawn in glowing contour lines, a dark lake in the middle
const LAND_V=V3+UNI+`layout(location=0)in vec3 p;layout(location=1)in vec3 n;layout(location=2)in vec3 c;layout(location=3)in vec3 c2;layout(location=4)in vec2 m;out vec3 vW,vN,vC,vD;out vec4 vA;void main(){vW=p;vN=n;int g=int(m.x+.5);vec4 G=uG[g];float w=m.y;vA=vec4(w,G.x*w,G.y*w,mix(.66,uD(g),clamp(w*1.3,0.,1.)));vC=c;vD=c2;gl_Position=uVP*vec4(p,1);}`;
const LAND_F=V3+UNI+ENV+`in vec3 vW,vN,vC,vD;in vec4 vA;out vec4 o;uniform float uMap,uLake;
void main(){vec3 V=uEye-vW;float d=length(V);V/=d;vec3 N=normalize(vN);float wt=vA.x,dim=vA.w,gd=clamp(vA.z*1.4,0.,1.)*.9;vec3 k=mix(vC,GOLD,gd),a2=mix(vD,GOLD,gd);
 float h=vW.y-uLake,ld=length(vW);vec3 L=-vW/max(ld,.01),S=normalize(vec3(-.45,.80,.38)),c;float edge=smoothstep(47.,30.,length(vW.xz));
 if(h<.035){float t=uT*.55;vec2 q=vW.xz;vec3 wn=normalize(vec3(sin(q.x*1.7+t)*.5+sin(q.y*2.9-t*1.3)*.3+sin((q.x+q.y)*5.1+t*2.)*.14,26.,sin(q.y*1.9-t*.9)*.5+sin(q.x*3.1+t)*.3+sin((q.x-q.y)*4.7-t*1.7)*.14));vec3 r=reflect(-V,wn);float fr=pow(1.-max(V.y,0.),4.);
   vec3 md=normalize(-vW);float m=max(dot(r,md),0.);c=vec3(.004,.006,.020)+env(r)*(.014+.16*fr)+mix(vec3(.55,.50,1.),uLead,.5)*(pow(m,14.)*.16+pow(m,120.)*1.1)*uE;float rr=length(q);c+=mix(uLead,vec3(.4,.5,1.),.4)*pow(max(sin(rr*1.9-uT*1.5),0.),24.)*exp(-rr*.16)*(.05+uLevel*.5);}
 else{float q=h*2.1,f=fwidth(q),l=(1.-smoothstep(0.,1.3,abs(fract(q-.5)-.5)/max(f,1e-4)))*(1.-smoothstep(.40,1.1,f)),q5=h*.42,f5=fwidth(q5),m=(1.-smoothstep(.2,1.9,abs(fract(q5-.5)-.5)/max(f5,1e-4)))*(1.-smoothstep(.4,1.,f5));
   float dif=max(dot(N,L)*.62+.38,0.),sun=max(dot(N,S),0.),fr=pow(1.-max(dot(N,V),0.),3.),hi=clamp(h*.080,0.,1.);float st=smoothstep(.35,1.05,N.y);vec3 rock=mix(vec3(.014,.014,.040),k*.080,clamp(wt*.8+.10,0.,1.)),turf=mix(vec3(.030,.030,.080),mix(k,a2,hi)*.150,clamp(wt+.12,0.,1.));
   vec3 body=mix(rock,turf,st*.55);c=body*(.22+1.9*dif*dif*uE*1.25/(1.+ld*.035)+2.0*sun*sun)+mix(k,a2,.5)*fr*.030;vec3 lc=mix(mix(vec3(.28,.30,.86),k,clamp(wt*1.25,0.,1.)),a2,smoothstep(.30,1.,hi)*.70);float act=.78+vA.y*.9;
   c+=lc*(l*.24+m*.70)*(.40+.85*hi)*act*(1.+uMap*.8);}
 c*=dim;c=mix(vec3(.010,.010,.034)*(.4+.6*edge),c,edge);float mist=exp(-h*.75)*(1.-exp(-d*.016));c+=vec3(.022,.024,.080)*mist*edge*(.5+uE*.4)*dim;o=vec4(fog(c,d*.85),1);}`;
const PANEL_F=V3+UNI+ENV+`in vec3 vW,vN,vC,vL;in vec4 vK;in float vE;flat in int vG;out vec4 o;uniform vec4 uHit;
void main(){vec4 G=uG[vG];int k=int(vK.x+.5);vec3 col=mix(vC,GOLD,G.y);vec2 q=vL.xy;float g=vK.z,a=0.,d=length(uEye-vW);vec2 w=fwidth(q);
 if(k==0){vec2 s=vec2(length(dFdx(vW)),length(dFdy(vW)));vec2 e=(1.-abs(q))/w;float b=1.-smoothstep(.5,2.2,min(e.x,e.y));vec2 gq=q*vec2(9.,5.),gw=fwidth(gq);vec2 ga=abs(fract(gq)-.5)/gw;float gr=1.-smoothstep(0.,1.1,min(.5/gw.x-ga.x,.5/gw.y-ga.y));
  float f=vK.w,lv=q.y*.5+.5;float hd=length(vW-uHit.xyz),ht=uHit.w,rp=ht<1.6?exp(-abs(hd-ht*2.6)*5.)*(1.6-ht)*1.5+exp(-hd*3.)*max(0.,.7-ht)*2.:0.;
  a=b*.85+gr*.10+.035+smoothstep(.3,1.,q.y)*.05+rp*(.5+gr*1.5);if(f>0.)a+=lv<f?.20:0.,a+=(1.-smoothstep(0.,2.4,abs(lv-f)/fwidth(lv)))*1.1;a*=g*(.75+G.x*.5);}
 else if(k==1){float x=q.x*5.,bar=exp(-pow(abs(fract(x)-.5)*2.,2.)*22.);float r=.8+.2*sin(uT*2.2);vec2 e=(1.-abs(q))/w;float b=1.-smoothstep(.5,2.5,min(e.x,e.y));a=(bar*(.75+.25*sin(q.y*9.-uT*3.))+b*1.1+.13)*g*r;}
 else if(k==2){float r=length(q);a=(exp(-r*r*5.)-.0067)*g*step(r,1.);if(uP[vG].w>0.&&vG!=8&&vG!=9&&abs(vN.y)<.95)a*=smoothstep(0.,1.1,vW.y-uP[vG].y);}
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
 else if(k==3){br=.85+.15*sin(uT*1.5+m.z*40.);}
 vec4 s=uVP*vec4(q,1);if(uG[g].w<.05)s.w=0.;if(s.w<.4){gl_Position=vec4(2,2,2,1);return;}vC=mix(c,GOLD*1.1,uG[g].y)*br*uD(g)*smoothstep(.4,3.,s.w)*exp(-s.w*.0125);gl_Position=s;gl_PointSize=clamp(sz*uPx*.050/s.w,1.4,48.);}`;
const PT_F=V3+`in vec3 vC;out vec4 o;void main(){vec2 d=gl_PointCoord*2.-1.;float r=dot(d,d);if(r>1.)discard;o=vec4(vC*(exp(-r*7.)*1.25+exp(-r*2.4)*.22-.02),1);}`;
const TRI_V=V3+`out vec2 u;void main(){vec2 p=vec2((gl_VertexID<<1)&2,gl_VertexID&2);u=p;gl_Position=vec4(p*2.-1.,0,1);}`;
const SKY_F=V3+`in vec2 u;out vec4 o;uniform mat3 uB;uniform vec2 uTan,uSh;uniform vec3 uLead,uMd;uniform float uT,uE;
float h(vec3 p){p=fract(p*.3183+.1);p*=17.;return fract(p.x*p.y*p.z*(p.x+p.y+p.z));}
float n(vec3 x){vec3 i=floor(x),f=fract(x);f=f*f*(3.-2.*f);return mix(mix(mix(h(i),h(i+vec3(1,0,0)),f.x),mix(h(i+vec3(0,1,0)),h(i+vec3(1,1,0)),f.x),f.y),mix(mix(h(i+vec3(0,0,1)),h(i+vec3(1,0,1)),f.x),mix(h(i+vec3(0,1,1)),h(i+vec3(1,1,1)),f.x),f.y),f.z);}
void main(){vec2 q=u*2.-1.-uSh;vec3 r=normalize(uB*vec3(q*uTan,-1.));float a=n(r*2.6+4.),b=n(r*5.5+a*1.5+uT*.01),c=n(r*12.+b*2.);
 float m=smoothstep(.42,.95,a*.6+b*.42+c*.16);vec3 s=vec3(.004,.005,.018)+vec3(.030,.022,.095)*exp(-abs(r.y+.02)*3.4)+vec3(.20,.06,.24)*exp(-abs(r.y+.01)*13.)*(.45+.55*sin(atan(r.x,r.z)*2.+1.))*.55+vec3(.02,.13,.26)*exp(-abs(r.y-.02)*9.)*(.5+.5*cos(atan(r.x,r.z)*2.-.4))*.5;
 s+=mix(vec3(.34,.08,.52),vec3(.04,.20,.52),b)*m*.20*(.5+.7*a);vec3 sg=floor(r*150.);float sr=h(sg*.731);s+=vec3(.7,.78,1.)*step(.9975,sr)*smoothstep(-.02,.25,r.y)*(.25+.75*h(sg+3.))*.55;float d=max(dot(r,uMd),0.);s+=mix(vec3(.30,.26,1.),uLead,.6)*(pow(d,10.)*.085+pow(d,60.)*.10)*uE;o=vec4(s,1);}`;
const BLUR_F=V3+`in vec2 u;out vec4 o;uniform sampler2D s;uniform vec2 d;uniform float uTh;void main(){vec3 c=texture(s,u).rgb*.227;float w[4]=float[](.194,.121,.054,.016);for(int i=0;i<4;i++){vec2 k=d*float(i+1);c+=(texture(s,u+k).rgb+texture(s,u-k).rgb)*w[i];}if(uTh>0.){float m=max(c.r,max(c.g,c.b));c*=smoothstep(.02,uTh,m);}o=vec4(min(c,vec3(6)),1);}`;
const COMP_F=V3+`in vec2 u;out vec4 o;uniform sampler2D s,b1,b2,sk;uniform vec2 uRes,uC;uniform float uS,uE,uTurn,uRay,uWarp,uVeil,uVW;uniform vec3 uLead;
void main(){vec2 v=(u-.5);float vv=dot(v,v);vec2 k=v*uWarp*vv*.012;vec3 c=texture(s,u).rgb;if(uWarp>.02){c.r=texture(s,u-k).r;c.b=texture(s,u+k).b;}
 c+=texture(b1,u).rgb*.36+texture(b2,u).rgb*.50+texture(sk,u).rgb;
 vec2 p=(vec2(u.x,1.-u.y)*uRes-uC)/uS;float r=length(p),a=atan(p.y,p.x)+uTurn;float ray=pow(abs(cos(a*2.)),90.)*exp(-r*1.15)+pow(abs(cos(a*2.+.7854)),70.)*exp(-r*2.3)*.7;
 c+=(mix(uLead,vec3(1),.25)*(exp(-r*4.2)*.5+exp(-r*1.1)*.10)+vec3(.9,.95,1)*ray*.75+vec3(1)*exp(-r*r*60.)*1.3)*uE*uRay;
 c*=1.-vv*.75;c*=1.-uVeil*(1.-smoothstep(.1,1.,u.x/uVW));c*=1.05;float pk=max(c.r,max(c.g,c.b))+1e-4,pt=clamp((pk*(2.51*pk+.03))/(pk*(2.43*pk+.59)+.14),0.,1.);vec3 tm=clamp((c*(2.51*c+.03))/(c*(2.43*c+.59)+.14),0.,1.);c=mix(tm,c/pk*pt,.62);float gy=dot(c,vec3(.3,.59,.11));c=mix(vec3(gy),c,1.14);c=max(c,vec3(0));o=vec4(c+(fract(sin(dot(gl_FragCoord.xy,vec2(12.9898,78.233)))*43758.5)-.5)/255.,1);}`;
const AA_F=V3+`in vec2 u;out vec4 o;uniform sampler2D s;uniform vec2 d;float L(vec3 c){return dot(c,vec3(.3,.59,.11));}
void main(){vec3 m=texture(s,u).rgb;float a=L(texture(s,u+d*vec2(-1,-1)).rgb),b=L(texture(s,u+d*vec2(1,-1)).rgb),c=L(texture(s,u+d*vec2(-1,1)).rgb),e=L(texture(s,u+d).rgb),l=L(m),mn=min(l,min(min(a,b),min(c,e))),mx=max(l,max(max(a,b),max(c,e)));
 if(mx-mn<max(.03,mx*.11)){o=vec4(m,1);return;}vec2 v=vec2(-((a+b)-(c+e)),(a+c)-(b+e));float r=max((a+b+c+e)*.03125,.0078);v=clamp(v/(min(abs(v.x),abs(v.y))+r),-8.,8.)*d;
 vec3 A=.5*(texture(s,u+v*(-1./6.)).rgb+texture(s,u+v*(1./6.)).rgb),B=A*.5+.25*(texture(s,u-v*.5).rgb+texture(s,u+v*.5).rgb);float lb=L(B);o=vec4(lb<mn||lb>mx?A:B,1);}`;
