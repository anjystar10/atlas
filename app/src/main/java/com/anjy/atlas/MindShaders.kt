package com.anjy.atlas

/**
 * The Atlas Mind's shaders (MindGl.kt draws with them), the same as the PC's (desktop/renderer/mindshaders.js). Lines and
 * points are light added together, then blurred twice for the glow; the last pass adds the star's rays and turns it all
 * into colour over a see-through ground. The phone's own, in [FINISH]: the
 * soft edge (uFade; the PC does it in CSS), and gold ink by day (uWarm: 1 when something needs the user), which the PC's
 * way of turning light into ink makes brown, with dark blue where the gold is brightest.
 */
internal object MindShaders {
    private const val COMMON = """#version 300 es
precision highp float;
uniform vec2 uRes,uC,uStretch;uniform float uS,uT,uLevel,uFlare;uniform mat3 uR;uniform vec3 uF,uSweep;uniform float uA[8],uG[8];
vec3 wob(vec3 p){float a=.05*smoothstep(1.,3.,length(p));return p+a*vec3(sin(p.y*2.1+uT*.7),sin(p.z*2.3+uT*.6),sin(p.x*1.9+uT*.8));}
float rip(vec3 n){return sin(n.x*5.+uT*3.1)*.5+sin(n.y*6.-uT*2.6)*.5+sin(n.z*5.+n.x*3.+uT*3.7)*.5;}
vec3 mem(vec3 p){vec3 n=normalize(p);return n*(1.+uLevel*.17*rip(n)+.018*sin(uT*1.3+n.y*3.));}
float rim(vec3 p){return .16+.84*pow(1.-abs((uR*normalize(p)).z),1.6);}
float cres(vec3 p){return pow(max(dot(normalize(p),uSweep),0.),7.)*uFlare;}
vec3 view(vec3 p){vec3 v=uR*p;v.xy*=mix(vec2(1),uStretch,smoothstep(1.,2.6,length(v)));return v-uF;}
vec3 proj(vec3 p){vec3 v=view(p);float k=7.5/max(7.5-v.z,.8);return vec3(uC+vec2(v.x,-v.y)*uS*k,k);}
vec4 clip(vec2 px){vec2 q=px/uRes*2.-1.;return vec4(q.x,-q.y,0,1);}
"""
    const val LINE_V = COMMON + """
layout(location=0)in vec2 q;layout(location=1)in vec3 a;layout(location=2)in vec3 b;layout(location=3)in vec3 c;layout(location=4)in vec4 m;layout(location=5)in vec2 w;
out vec3 vC;out vec4 vD;
void main(){int g=int(m.w+.5);vec3 A=g==7?mem(a):wob(a),B=g==7?mem(b):wob(b);vec3 s=proj(A),e=proj(B);vec2 d=e.xy-s.xy;d/=max(length(d),.001);vec2 n=vec2(-d.y,d.x);
 float k=mix(s.z,e.z,q.x),W=(w.x*uS*.0105+.55)*k*2.2;float t=mix(m.x,m.y,q.x);
 float act=uA[g],h=fract(uT*(.22+.25*act)+m.z),x=t-h;float pulse=exp(-x*x*900.)*1.9+(x<0.?exp(x*8.)*.42:0.);
 float br=w.y*(.42+act*1.15);if(g==7){vec3 mm=mix(A,B,q.x);br=w.y*(.5+uLevel*1.1)*rim(mm)+cres(mm)*2.4;}else br+=pulse*(.12+act*1.5)*(1.-.35*t);
 br*=smoothstep(.45,1.15,k)*(g==6?1.-t*.55:1.);
 vC=mix(mix(c,vec3(1.,.74,.3),uG[g]),vec3(1),g==7?clamp(cres(A),0.,.8):clamp(pulse*act*.45,0.,.7))*br;vD=vec4(q.y,0,0,0);
 gl_Position=clip(mix(s.xy,e.xy,q.x)+n*q.y*W);}"""
    const val LINE_F = """#version 300 es
precision highp float;
in vec3 vC;in vec4 vD;out vec4 o;void main(){o=vec4(vC*exp(-vD.x*vD.x*5.),1);}"""
    const val POINT_V = COMMON + """
layout(location=0)in vec3 p;layout(location=1)in vec3 c;layout(location=2)in vec4 m;out vec3 vC;out vec4 vD;
void main(){int g=int(m.y+.5),kind=int(m.w+.5);vec3 q=p;float br=1.,sz=m.x;
 if(kind==0){q*=1.+uLevel*.32+uFlare*.12+.05*sin(uT*2.+m.z*9.);br=.42+uA[6]*.34+uLevel*.34;}
 else if(kind==1){q=mem(p);float x=cres(q);br=(.62+uLevel*.9)*rim(q)+x*2.8;sz*=1.+x*1.6;}
 else if(kind==2){q=wob(p);float tw=.75+.25*sin(uT*(1.+m.z*2.)+m.z*40.);br=(.62+uA[g]*1.1)*tw;sz*=1.+uA[g]*.35;}
 else{q.y+=sin(uT*.1+m.z*30.)*.3;br=.3*(.6+.4*sin(uT*.8+m.z*50.));}
 vec3 s=proj(q);br*=smoothstep(.45,1.2,s.z);vC=mix(c,vec3(1.,.76,.32),uG[g])*br;vD=vec4(0);gl_Position=clip(s.xy);gl_PointSize=clamp(sz*(uS*.021+.9)*s.z,1.5,64.);}"""
    const val POINT_F = """#version 300 es
precision highp float;
in vec3 vC;in vec4 vD;out vec4 o;void main(){vec2 d=gl_PointCoord*2.-1.;float r=dot(d,d);if(r>1.)discard;o=vec4(vC*(exp(-r*7.)*1.25+exp(-r*2.4)*.22),1);}"""
    /** One triangle over the whole picture. */
    const val WHOLE_V = """#version 300 es
out vec2 u;void main(){vec2 p=vec2((gl_VertexID<<1)&2,gl_VertexID&2);u=p;gl_Position=vec4(p*2.-1.,0,1);}"""
    const val BLUR_F = """#version 300 es
precision highp float;precision mediump sampler2D;in vec2 u;out vec4 o;uniform sampler2D s;uniform vec2 d;void main(){vec3 c=texture(s,u).rgb*.227;float w[4]=float[](.194,.121,.054,.016);for(int i=0;i<4;i++){vec2 k=d*float(i+1);c+=(texture(s,u+k).rgb+texture(s,u-k).rgb)*w[i];}o=vec4(c,1);}"""
    const val FINISH = """#version 300 es
precision highp float;precision mediump sampler2D;in vec2 u;out vec4 o;uniform sampler2D s,b1,b2;uniform vec2 uRes,uC,uOff;uniform float uS,uE,uTurn;uniform vec3 uLead;uniform float uLight,uFade,uWarm;
void main(){vec3 c=texture(s,u).rgb+texture(b1,u).rgb*.85+texture(b2,u).rgb*1.05;vec2 p=(vec2(u.x,1.-u.y)*uRes-uC-uOff)/uS;float r=length(p),a=atan(p.y,p.x)+uTurn;
 float ray=pow(abs(cos(a*2.)),90.)*exp(-r*1.15)+pow(abs(cos(a*2.+.7854)),70.)*exp(-r*2.3)*.7;
 c+=mix(uLead,vec3(1),.25)*(exp(-r*4.2)*.5+exp(-r*1.1)*.12)*uE+vec3(.9,.95,1)*ray*uE*.75+vec3(1)*exp(-r*r*60.)*uE*1.3;
 vec3 h0=c/max(max(c.r,max(c.g,c.b)),.001);c=1.-exp(-c*1.25);float a1=max(c.r,max(c.g,c.b)),lo=min(c.r,min(c.g,c.b));vec3 hue=c/max(a1,.001);
 vec3 ink=mix(hue*hue*.62,vec3(.20,.16,.58),smoothstep(.55,.95,lo/max(a1,.001)));
 float gd=smoothstep(.2-.15*uWarm,.36-.2*uWarm,h0.g-h0.b)*smoothstep(.6,.85,h0.r)*(1.-smoothstep(.3,.42,h0.r-h0.g));
 gd=max(gd,uWarm*smoothstep(.65,.79,min(h0.g,h0.b)));ink=mix(ink,mix(vec3(1.,.79,.28),vec3(.91,.60,.05),a1),gd);
 float n=(fract(sin(dot(gl_FragCoord.xy,vec2(12.9898,78.233)))*43758.5)-.5)/255.;a1=clamp(a1+n,0.,1.);
 float edge=1.;if(uFade>1.5){float v=u.y;edge=smoothstep(0.,.14,v)*smoothstep(0.,.16,1.-v);}else if(uFade>.5){edge=1.-smoothstep(.5,1.,length(u*2.-1.));}
 vec4 q=uLight>.5?vec4(ink*a1,a1):vec4(min(c+n,vec3(a1)),a1);o=q*edge;}"""
}
