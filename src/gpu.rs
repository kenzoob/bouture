//! Rendu OpenGL : calques, réglages d'image, effets, transitions, modes de fusion.
//! Convention : la rangée 0 de toute texture est en haut (aucun retournement nulle part).
use crate::effects::{self, Anim};
use crate::media::{Bank, Frame};
use crate::model::*;
use crate::text;
use glow::HasContext;
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;

type Gl = Arc<glow::Context>;

pub struct Env<'a> {
    pub proj: &'a Project,
    pub bank: &'a mut Bank,
    pub text: &'a mut text::Engine,
    /// true : attendre l'image exacte (export, aperçu demandé par Claude).
    pub wait: bool,
    pub tag: u8,
}

struct Prog { p: glow::Program, loc: RefCell<HashMap<String, Option<glow::UniformLocation>>> }

pub struct Rt { pub tex: glow::Texture, fbo: glow::Framebuffer, pub w: i32, pub h: i32 }

struct Tex { tex: glow::Texture, w: i32, h: i32, key: u64, used: Instant }

/// Place d'un calque à l'écran (pixels du rendu), pour les poignées du lecteur.
#[derive(Clone, Copy, Debug)]
pub struct Bx { pub cx: f32, pub cy: f32, pub hw: f32, pub hh: f32, pub rot: f32 }

pub struct Gpu {
    pub gl: Gl,
    vao: glow::VertexArray,
    layer: Prog, blend: Prog, copy: Prog, gauss: Prog, portrait: Prog,
    fx: HashMap<&'static str, Option<Prog>>,
    trans: HashMap<usize, Option<Prog>>,
    pool: Vec<Rt>,
    texs: HashMap<(u8, u64), Tex>,
    luts: HashMap<String, Option<glow::Texture>>,
    curves: HashMap<u64, glow::Texture>,
    pub boxes: HashMap<u32, Bx>,
    pub errors: Vec<String>,
}

const VS: &str = "#version 330 core\nout vec2 uv; out vec2 uv_;\nvoid main(){vec2 p=vec2(gl_VertexID==1?3.:-1.,gl_VertexID==2?3.:-1.);uv=p*.5+.5;uv_=uv;gl_Position=vec4(p,0,1);}";

pub fn color_ids() -> impl Iterator<Item = &'static str> {
    PARAMS.iter().filter(|q| matches!(q.group, "color" | "light" | "detail" | "wheel" | "hsl")).map(|q| q.id)
}

const GRADE: &str = r#"
uniform sampler2D src; uniform sampler2D curve_; uniform sampler3D lut_;
uniform int has_color, has_curve, has_hsl; uniform float has_lut, time;
float luma(vec3 c){return dot(c,vec3(.299,.587,.114));}
float rnd(vec2 p){return fract(sin(dot(p,vec2(12.9898,78.233)))*43758.5453);}
vec3 S(vec2 u){vec4 q=texture(src,u);return q.a>.001?q.rgb/q.a:q.rgb;}
vec3 to_hsv(vec3 c){vec4 K=vec4(0.,-1./3.,2./3.,-1.);vec4 p=mix(vec4(c.bg,K.wz),vec4(c.gb,K.xy),step(c.b,c.g));vec4 q=mix(vec4(p.xyw,c.r),vec4(c.r,p.yzx),step(p.x,c.r));float d=q.x-min(q.w,q.y);return vec3(abs(q.z+(q.w-q.y)/(6.*d+1e-6)),d/(q.x+1e-6),q.x);}
vec3 to_rgb(vec3 c){vec3 p=abs(fract(c.xxx+vec3(1.,2./3.,1./3.))*6.-3.);return c.z*mix(vec3(1.),clamp(p-1.,0.,1.),c.y);}
vec3 grade(vec3 c,vec2 u){
 if(has_color==0)return c;
 vec2 sz=vec2(textureSize(src,0)),px=1./sz;
 if(k_skin>0.){
  float skinm=smoothstep(.0,.12,c.r-c.b)*smoothstep(-.02,.06,c.r-c.g)*step(.15,c.r);
  vec3 s=c;float w=1.,R=max(2.,sz.y*.008);
  for(int i=0;i<20;i++){float a=float(i)*2.39996,r=sqrt(float(i+1)/20.)*R;vec3 q=S(u+vec2(cos(a),sin(a))*r*px);float g=exp(-dot(q-c,q-c)*90.);s+=q*g;w+=g;}
  c=mix(c,s/w,k_skin*skinm);
 }
 if(k_clarity!=0.){vec3 b=vec3(0);for(int i=0;i<16;i++){float a=float(i)*2.39996,r=sqrt(float(i+1)/16.)*sz.y*.03;b+=S(u+vec2(cos(a),sin(a))*r*px);}b/=16.;float l=luma(c);c+=(l-luma(b))*k_clarity*.9*(1.-abs(l*2.-1.)*.6);}
 if(k_sharp>0.){vec3 b=(S(u+vec2(px.x,0))+S(u-vec2(px.x,0))+S(u+vec2(0,px.y))+S(u-vec2(0,px.y)))*.25;c+=(c-b)*k_sharp*2.5;}
 c=max(c,0.);
 c*=exp2(k_expo*2./2.2);
 c*=vec3(1.+.25*k_temp,1.+.02*k_temp,1.-.25*k_temp)*vec3(1.+.1*k_tint,1.-.14*k_tint,1.+.1*k_tint);
 c=pow(max(c,0.),vec3(exp2(-k_bright)));
 float l=luma(c);
 c+=k_shad*.3*(1.-smoothstep(0.,.6,l))*(.15+l*1.7)+k_high*.3*smoothstep(.4,1.,l)*(k_high>0.?1.:1.);
 c*=1.+k_white*.25*l; c+=k_black*.16*pow(1.-clamp(l,0.,1.),3.);
 c=(c-.5)*(1.+k_contrast*(k_contrast>0.?1.:.7))+.5;
 l=luma(c);
 float st=max(c.r,max(c.g,c.b))-min(c.r,min(c.g,c.b));
 c=mix(vec3(l),c,max(0.,(1.+k_sat)*(1.+k_vib*(1.-clamp(st,0.,1.))*.9)));
 c+=vec3(k_lift_r,k_lift_g,k_lift_b)*(1.-clamp(c,0.,1.));
 c*=1.+vec3(k_gain_r,k_gain_g,k_gain_b);
 c=pow(max(c,0.),1./(1.+1.2*vec3(k_gam_r,k_gam_g,k_gam_b)));
 if(k_hue!=0.){float a=k_hue*3.14159265,cs=cos(a),sn=sin(a);vec3 k=vec3(.57735);c=c*cs+cross(k,c)*sn+k*dot(k,c)*(1.-cs);}
 if(has_hsl==1){
  vec3 h=to_hsv(clamp(c,0.,1.));
  float ce[9]=float[9](0.,30.,60.,120.,180.,240.,275.,315.,360.);
  float H=h.x*360.;vec3 ad=vec3(0);
  for(int i=0;i<8;i++){if(H>=ce[i]&&H<=ce[i+1]){float f=(H-ce[i])/(ce[i+1]-ce[i]);f=smoothstep(0.,1.,f);int j=(i+1)%8;
   ad=mix(vec3(C[HSL0+i*3],C[HSL0+i*3+1],C[HSL0+i*3+2]),vec3(C[HSL0+j*3],C[HSL0+j*3+1],C[HSL0+j*3+2]),f);}}
  float w=smoothstep(.03,.2,h.y);
  h.x=fract(h.x+ad.x*w*.12);h.y=clamp(h.y*(1.+ad.y*w),0.,1.);h.z=max(0.,h.z*(1.+ad.z*w*.6));c=to_rgb(h);
 }
 c=clamp(c,0.,1.);
 if(has_curve==1){c=vec3(texture(curve_,vec2(c.r*.996+.002,.5)).r,texture(curve_,vec2(c.g*.996+.002,.5)).g,texture(curve_,vec2(c.b*.996+.002,.5)).b);}
 if(has_lut>0.){float n=float(textureSize(lut_,0).x);c=mix(c,texture(lut_,c*(n-1.)/n+.5/n).rgb,has_lut);}
 c=mix(c,c*.8+.12,k_fade);
 if(k_grain>0.)c+=(rnd(floor(u*sz)+fract(time)*61.)-.5)*k_grain*.35;
 if(k_vign!=0.){float d=length(u-.5)*1.414;c=k_vign>0.?c*(1.-k_vign*smoothstep(.35,1.05,d)*.95):mix(c,vec3(1),-k_vign*smoothstep(.35,1.05,d)*.95);}
 return clamp(c,0.,1.);
}
"#;

const LAYER: &str = r#"
in vec2 uv; out vec4 o;
uniform vec2 res, ctr, hs, tilt, flip; uniform vec4 crop; uniform float rot, op, radius, border, shadow, wv, rgbs; uniform vec3 bcol, keyc;
uniform int is_text, mask, wipe, keyon; uniform float M[8]; uniform vec3 keyp;
float box(vec2 p,vec2 b,float r){vec2 q=abs(p)-b+r;return length(max(q,0.))+min(max(q.x,q.y),0.)-r;}
vec2 cc(vec3 c){return vec2(-.169*c.r-.331*c.g+.5*c.b,.5*c.r-.419*c.g-.081*c.b);}
float maskf(vec2 l){
 float mn=min(hs.x,hs.y);vec2 m=(l-vec2(M[0],-M[1])*hs)/mn;float a=radians(M[4]),c=cos(a),s=sin(a);m=vec2(m.x*c+m.y*s,-m.x*s+m.y*c);
 vec2 z=vec2(M[2],M[3]);float d;
 if(mask==1)d=m.y;else if(mask==2)d=abs(m.y)-z.y;
 else if(mask==3)d=(length(m/z)-1.)*min(z.x,z.y);
 else if(mask==4)d=box(m,z,M[6]*min(z.x,z.y));
 else if(mask==5){vec2 q=m/z;q.y=-q.y;q=q*1.15+vec2(0,.1);float t=q.x*q.x+q.y*q.y-1.;float v=t*t*t-q.x*q.x*q.y*q.y*q.y;d=sign(v)*pow(abs(v),.3333)*.33*min(z.x,z.y);}
 else{vec2 q=m/z;float an=atan(q.x,-q.y),k=6.2831853/5.;an=mod(an+k*.5,k)-k*.5;vec2 e=length(q)*vec2(cos(an),abs(sin(an)));vec2 A=vec2(1,0),B=.42*vec2(cos(k*.5),sin(k*.5));vec2 n=normalize(vec2(B.y-A.y,A.x-B.x));d=dot(e-A,n)*min(z.x,z.y);}
 float f=M[5]*.5+1.2/mn;float r=1.-smoothstep(-f,f,d);return M[7]>.5?1.-r:r;
}
void main(){
 vec2 p=uv*res-ctr;
 if(tilt!=vec2(0)){
  float D=1.5*res.y;float cy=cos(tilt.x),sy=sin(tilt.x),cx=cos(tilt.y),sx=sin(tilt.y);
  vec3 U=vec3(cy,0,sy),V=vec3(-sy*sx,cx,cy*sx);
  vec3 r=inverse(mat3(U,V,-vec3(p,D)))*vec3(0,0,-D);
  if(r.z<=0.){o=vec4(0);return;}
  p=r.xy;
 }
 float c=cos(rot),s=sin(rot);vec2 l=vec2(p.x*c+p.y*s,-p.x*s+p.y*c);
 float mn=min(hs.x,hs.y);
 float d=box(l,hs,radius*mn);float fw=max(fwidth(d),.5);
 vec2 q=l/hs*.5+.5;
 vec4 r=vec4(0);
 float cov=is_text==1?step(d,0.):clamp(.5-d/fw,0.,1.);
 if(cov>0.){
  vec2 k=q;if(flip.x>.5)k.x=1.-k.x;if(flip.y>.5)k.y=1.-k.y;
  vec2 u=mix(crop.xy,1.-crop.zw,clamp(k,0.,1.));
  vec4 t=texture(src,u);
  if(rgbs>0.){vec4 a=texture(src,u+vec2(rgbs*.03,0)),b=texture(src,u-vec2(rgbs*.03,0));t=vec4(a.r,t.g,b.b,max(t.a,max(a.a,b.a)));}
  vec3 col=t.a>.001?t.rgb/t.a:t.rgb;
  if(keyon==1){float x=distance(cc(col),cc(keyc));float a0=keyp.x*.5;float al=smoothstep(a0,a0+keyp.y*.4+.002,x);
   float sp=(1.-smoothstep(a0,a0+.35,x))*keyp.z;vec3 g=col;float m=keyc.g>=keyc.r&&keyc.g>=keyc.b?1.:0.;
   if(m>.5)g.g=min(g.g,max(g.r,g.b));else g.b=min(g.b,max(g.r,g.g));col=mix(col,g,clamp(sp*1.6,0.,1.));t.a*=al;}
  col=grade(col,u);
  r=vec4(col,1)*t.a*cov;
 }
 if(border>0.&&is_text==0){float bw=border*res.y;float bc=clamp(.5-(box(l,hs,radius*mn)-bw)/fw,0.,1.);r=r+vec4(bcol,1)*bc*(1.-r.a)*(1.-0.*cov);}
 if(mask>0)r*=maskf(l);
 if(shadow>0.&&is_text==0){float z=res.y*.05;float sd=box(l-vec2(.25,.5)*z,hs,radius*mn);float sa=shadow*.75*(1.-smoothstep(-z*.6,z,sd));r=r+vec4(0,0,0,sa)*(1.-r.a);}
 if(wipe>0){float w=wipe==1?q.x:wipe==2?1.-q.x:wipe==3?q.y:wipe==4?1.-q.y:length(l)/length(hs);r*=1.-smoothstep(wv*1.02-.02,wv*1.02,w);}
 o=r*op;
}
"#;

const BLEND: &str = r#"#version 330 core
in vec2 uv; out vec4 o; uniform sampler2D src, dst; uniform int mode;
float lu(vec3 c){return dot(c,vec3(.3,.59,.11));}
vec3 clip_(vec3 c){float l=lu(c),n=min(c.r,min(c.g,c.b)),x=max(c.r,max(c.g,c.b));if(n<0.)c=l+(c-l)*l/(l-n+1e-5);if(x>1.)c=l+(c-l)*(1.-l)/(x-l+1e-5);return c;}
vec3 setl(vec3 c,float l){return clip_(c+l-lu(c));}
float sat(vec3 c){return max(c.r,max(c.g,c.b))-min(c.r,min(c.g,c.b));}
vec3 sets(vec3 c,float s){float n=min(c.r,min(c.g,c.b)),x=max(c.r,max(c.g,c.b));return x>n?(c-n)/(x-n)*s:vec3(0);}
vec3 hard(vec3 b,vec3 s){return mix(2.*b*s,1.-2.*(1.-b)*(1.-s),step(.5,s));}
vec3 f(vec3 b,vec3 s){
 if(mode==1)return min(b,s);if(mode==2)return b*s;if(mode==3)return 1.-min(vec3(1),(1.-b)/max(s,1e-4));
 if(mode==4)return max(b,s);if(mode==5)return 1.-(1.-b)*(1.-s);if(mode==6)return min(vec3(1),b/max(1.-s,1e-4));
 if(mode==7)return min(vec3(1),b+s);if(mode==8)return hard(s,b);
 if(mode==9){vec3 d=mix(((16.*b-12.)*b+4.)*b,sqrt(b),step(.25,b));return mix(b-(1.-2.*s)*b*(1.-b),b+(2.*s-1.)*(d-b),step(.5,s));}
 if(mode==10)return hard(b,s);if(mode==11)return abs(b-s);if(mode==12)return b+s-2.*b*s;if(mode==13)return max(vec3(0),b-s);
 if(mode==14)return setl(sets(s,sat(b)),lu(b));if(mode==15)return setl(sets(b,sat(s)),lu(b));if(mode==16)return setl(s,lu(b));if(mode==17)return setl(b,lu(s));
 return s;}
void main(){vec4 s=texture(src,uv),d=texture(dst,uv);vec3 cs=s.a>0.?s.rgb/s.a:vec3(0),cb=d.a>0.?d.rgb/d.a:vec3(0);
 o=vec4(s.rgb*(1.-d.a)+d.rgb*(1.-s.a)+s.a*d.a*f(cb,cs),s.a+d.a*(1.-s.a));}
"#;
/// Copie avec cadrage : `m` = échelle (xy) et décalage (zw) des coordonnées.
const COPY: &str = "#version 330 core\nin vec2 uv; out vec4 o; uniform sampler2D src; uniform vec4 m; uniform float op;\nvoid main(){o=texture(src,(uv-.5)*m.xy+.5+m.zw)*op;}";
const GAUSS: &str = "#version 330 core\nin vec2 uv; out vec4 o; uniform sampler2D src; uniform vec2 d;\nvoid main(){vec4 s=vec4(0);float w=0.;for(int i=-12;i<=12;i++){float g=exp(-float(i*i)/50.);s+=texture(src,uv+d*float(i)/12.)*g;w+=g;}o=s/w;}";

/// Passe « portrait » : silhouette, fond, lumière, visage. Coordonnées de l'image, y vers le bas.
const PORTRAIT: &str = r#"#version 330 core
in vec2 uv; out vec4 o;
uniform sampler2D src, mat_, blur_;
uniform int mode, has_m, inv, cut, nf, hide;
uniform vec2 mpx; uniform float asp;
uniform float A[6]; uniform vec3 rl; uniform vec3 rlc, cutc, lipc, bluc, shac;
uniform float W[7]; uniform float Q[7]; uniform float F[16]; uniform float K[40];
float L(vec3 c){return dot(c,vec3(.299,.587,.114));}
vec3 S(vec2 u){vec4 q=texture(src,u);return q.a>.001?q.rgb/q.a:q.rgb;}
float R(vec2 u){return texture(mat_,u).r;}
float matte(vec2 u){
  float c=R(u),a=R(u+vec2(1.5,0)*mpx),b=R(u-vec2(1.5,0)*mpx),d=R(u+vec2(0,1.5)*mpx),e=R(u-vec2(0,1.5)*mpx);
  float lo=min(min(min(a,b),min(d,e)),c),hi=max(max(max(a,b),max(d,e)),c),m=c;
  if(hi-lo>.02||(c>.02&&c<.98)){
    vec3 p=S(u);float s=0.,w=0.;
    for(int i=-2;i<=2;i++)for(int j=-2;j<=2;j++){vec2 v=u+vec2(i,j)*mpx*.9;vec3 q=S(v)-p;float g=exp(-float(i*i+j*j)*.2)*exp(-dot(q,q)*70.)+1e-4;s+=g*R(v);w+=g;}
    m=s/w;
  }
  float k=.05+.4*A[0],th=.5-A[1]*.4;
  m=smoothstep(max(th-k,0.),min(th+k,1.),m);
  return inv==1?1.-m:m;
}
vec2 pt(int f,int i){return vec2(K[f*10+i*2]*asp,K[f*10+i*2+1]);}
float bump(float r2){float k=max(1.-r2,0.);return k*k;}
vec2 warp(vec2 p){
  for(int f=0;f<nf;f++){
    vec2 e1=pt(f,0),e2=pt(f,1),n=pt(f,2),m1=pt(f,3),m2=pt(f,4),X=normalize(e2-e1+vec2(1e-5,0)),Y=vec2(-X.y,X.x);
    float D=max(length(e2-e1),F[f*4+2]*asp*.35);vec2 E=(e1+e2)*.5,M=(m1+m2)*.5;float Lm=length(M-E);
    if(length(p-(E+M)*.5)>D*3.)continue;
    vec2 d=p-(E+M)*.5;float x=dot(d,X),y=dot(d,Y);
    float w=bump(x*x/(D*D*3.6)+(y-.25*D)*(y-.25*D)/(D*D*3.2))*smoothstep(.2*D,D,abs(x))*(.35+.65*smoothstep(-.7*D,.5*D,y));
    p+=X*x*w*W[0]*.42;
    for(int i=0;i<2;i++){d=p-(i==0?e1:e2);p-=d*bump(dot(d,d)/(D*D*.2))*W[1]*.3;}
    d=p-n;p+=X*dot(d,X)*bump(dot(d,d)/(D*D*.2))*W[2]*.4;
    d=p-(M+Y*Lm*.7);p-=Y*bump(dot(d,d)/(D*D*.8))*W[3]*D*.2;
    d=p-(E-Y*D*.9);p+=Y*bump(dot(d,d)/(D*D*1.2))*W[4]*D*.22;
    d=p-M;p-=d*bump(dot(d,d)/(D*D*.5))*W[5]*.32;
    d=p-m1;p-=(-Y*.085-X*.05)*D*W[6]*bump(dot(d,d)/(D*D*.16));
    d=p-m2;p-=(-Y*.085+X*.05)*D*W[6]*bump(dot(d,d)/(D*D*.16));
  }
  return p;
}
vec3 tint(vec3 c,vec3 t,float k){float l=L(c);vec3 q=clamp(t*mix(1.,(l+.03)/max(L(t),.12),.6),0.,1.);return mix(c,q,k);}
float ell(vec2 d,vec2 X,vec2 Y,float a,float b){float x=dot(d,X)/a,y=dot(d,Y)/b;return x*x+y*y;}
vec3 face(vec3 c,vec2 p){
  for(int f=0;f<nf;f++){
    vec2 e1=pt(f,0),e2=pt(f,1),n=pt(f,2),m1=pt(f,3),m2=pt(f,4),X=normalize(e2-e1+vec2(1e-5,0)),Y=vec2(-X.y,X.x);
    float D=max(length(e2-e1),F[f*4+2]*asp*.35),Wm=max(length(m2-m1),D*.6);vec2 E=(e1+e2)*.5,M=(m1+m2)*.5,C=(E+M)*.5;
    vec2 d=p-C;if(length(d)>D*3.)continue;
    vec2 ia=vec2(1./asp,1.);
    float eyes=max(bump(ell(p-e1,X,Y,.34*D,.2*D)),bump(ell(p-e2,X,Y,.34*D,.2*D)));
    float lips=ell(p-M,X,Y,.62*Wm,.31*Wm);
    if(Q[0]>0.){
      float w=smoothstep(1.,.75,ell(p-(C-Y*.1*D),X,Y,1.25*D,1.75*D))*(1.-smoothstep(0.,.3,eyes))*smoothstep(.8,1.2,lips);
      w*=smoothstep(.0,.05,c.r-c.b);
      if(w>.01){float l=L(c);vec3 s=c;float t=1.;
        for(int i=0;i<20;i++){float a=float(i)*2.39996,r=sqrt((float(i)+.5)/20.)*.13*D;vec3 q=S((p+vec2(cos(a),sin(a))*r)*ia);float g=exp(-pow((L(q)-l)*11.,2.));s+=q*g;t+=g;}
        s/=t;c=mix(c,s+(c-s)*.18,w*Q[0]);}
    }
    if(Q[1]>0.){float w=max(bump(ell(p-e1-Y*.27*D,X,Y,.4*D,.2*D)),bump(ell(p-e2-Y*.27*D,X,Y,.4*D,.2*D)))*(1.-smoothstep(.1,.5,eyes));c=mix(c,pow(c,vec3(.72))*1.02,w*Q[1]);}
    if(Q[3]>0.){float w=max(bump(ell(p-e1,X,Y,.24*D,.13*D)),bump(ell(p-e2,X,Y,.24*D,.13*D)));c=mix(c,clamp((c-.25)*1.35+.33,0.,1.),w*Q[3]*.9);}
    if(Q[2]>0.&&lips<1.){float s=max(c.r,max(c.g,c.b)),q=(s-min(c.r,min(c.g,c.b)))/max(s,.01);float w=smoothstep(1.,.5,lips)*smoothstep(.42,.25,q)*smoothstep(.3,.45,L(c));c=mix(c,min(vec3(L(c))*vec3(1.1,1.12,1.14),1.),w*Q[2]*.85);}
    if(Q[4]>0.&&lips<1.){vec3 r=(S((mix(e1,m1,.6)-X*.05*D)*ia)+S((mix(e2,m2,.6)+X*.05*D)*ia))*.5;
      float a=(r.r-r.g)/(r.r+r.g+r.b+.01),b=(c.r-c.g)/(c.r+c.g+c.b+.01);
      float w=smoothstep(1.,.6,lips)*smoothstep(a+.004,a+.05,b)*smoothstep(.02,.12,L(c));c=tint(c,lipc,w*Q[4]*.8);}
    if(Q[5]>0.){float w=max(bump(ell(p-mix(e1,m1,.5)+X*.2*D,X,Y,.62*D,.5*D)),bump(ell(p-mix(e2,m2,.5)-X*.2*D,X,Y,.62*D,.5*D)));c=tint(c,bluc,w*Q[5]*.5);}
    if(Q[6]>0.){float w=max(bump(ell(p-e1+Y*.17*D+X*.04*D,X,Y,.46*D,.25*D)),bump(ell(p-e2+Y*.17*D-X*.04*D,X,Y,.46*D,.25*D)));w*=1.-smoothstep(.55,.9,eyes)*.8;c=tint(c,shac,w*Q[6]*.8);}
    if(hide>0){
      float e=ell(p-(C-Y*.12*D),X,Y,1.45*D,1.95*D);
      if(hide==1&&e<1.){float s=.3*D;c=S((floor(p/s)+.5)*s*ia);}
      if(hide==2&&e<1.){vec3 s=vec3(0);for(int i=0;i<40;i++){float a=float(i)*2.39996,r=sqrt((float(i)+.5)/40.)*.75*D;s+=S((p+vec2(cos(a),sin(a))*r)*ia);}c=mix(c,s/40.,smoothstep(1.,.85,e));}
      if(hide==3){vec2 q=p-E;if(abs(dot(q,X))<1.15*D&&abs(dot(q,Y))<.32*D)c=vec3(.02);}
    }
  }
  return c;
}
void main(){
  if(mode==1){float k=1.-matte(uv);o=vec4(S(uv)*k,k);return;}
  vec2 u=uv;
  if(nf>0)u=warp(uv*vec2(asp,1.))/vec2(asp,1.);
  float al=texture(src,u).a;vec3 c=S(u);
  if(nf>0)c=face(c,u*vec2(asp,1.));
  float m=has_m==1?matte(u):1.;
  if(has_m==1&&(A[3]>0.||A[4]>0.||A[5]>0.)){
    vec3 b=c;
    if(A[3]>0.){vec4 g=texture(blur_,uv);b=mix(c,g.rgb/max(g.a,.004),smoothstep(0.,.12,A[3])*smoothstep(.0,.02,g.a));}
    b=mix(b,vec3(L(b)),A[5])*(1.-A[4]);c=mix(b,c,m);
  }
  if(rl.x>0.){
    vec2 d=(uv-vec2(rl.y*.5+.5,.5-rl.z*.5))*vec2(asp,1.);float li=exp(-dot(d,d)*3.2),k=has_m==1?mix(.45,1.,m):1.;
    vec3 g=mix(vec3(1.-.5*rl.x*(has_m==1?mix(1.25,.8,m):1.)),vec3(1.)+rlc*rl.x*k*1.1*(1.-.8*L(c)),li);
    c*=g;float h=max(c.r,max(c.g,c.b));if(h>.8){float n=.8+.2*(1.-exp(-(h-.8)*5.));c*=n/h;}
  }
  if(cut==1&&has_m==1){
    if(A[2]>0.){float q=m;for(int i=0;i<24;i++){float a=float(i)*.2618,r=A[2]*.035*(i%2==0?1.:.55);vec2 v=u+vec2(cos(a)/asp,sin(a))*r;q=max(q,smoothstep(.52,.68,inv==1?1.-R(v):R(v)));}
      c=mix(cutc,c,m);m=q;}
    al*=m;
  }
  c=clamp(c,0.,1.);o=vec4(c*al,al);
}"#;

unsafe fn build(gl: &Gl, fs: &str) -> Result<Prog, String> {
    unsafe {
        let p = gl.create_program()?;
        let mut sh = vec![];
        for (ty, src) in [(glow::VERTEX_SHADER, VS), (glow::FRAGMENT_SHADER, fs)] {
            let s = gl.create_shader(ty)?;
            gl.shader_source(s, src);
            gl.compile_shader(s);
            if !gl.get_shader_compile_status(s) {
                let e = gl.get_shader_info_log(s);
                gl.delete_shader(s);
                for s in sh { gl.delete_shader(s); }
                gl.delete_program(p);
                return Err(e);
            }
            gl.attach_shader(p, s);
            sh.push(s);
        }
        gl.link_program(p);
        for s in sh { gl.detach_shader(p, s); gl.delete_shader(s); }
        if !gl.get_program_link_status(p) { let e = gl.get_program_info_log(p); gl.delete_program(p); return Err(e); }
        Ok(Prog { p, loc: Default::default() })
    }
}

/// Points de courbe -> 256 valeurs (interpolation cubique monotone).
pub fn curve_table(pts: &[[f32; 2]]) -> [f32; 256] {
    let mut out = [0.0; 256];
    if pts.len() < 2 { for (i, o) in out.iter_mut().enumerate() { *o = i as f32 / 255.0; } return out; }
    let n = pts.len();
    let d: Vec<f32> = pts.windows(2).map(|w| (w[1][1] - w[0][1]) / (w[1][0] - w[0][0]).max(1e-4)).collect();
    let mut m = vec![0.0f32; n];
    m[0] = d[0]; m[n - 1] = d[n - 2];
    for i in 1..n - 1 { m[i] = if d[i - 1] * d[i] <= 0.0 { 0.0 } else { 2.0 * d[i - 1] * d[i] / (d[i - 1] + d[i]) }; }
    for (i, o) in out.iter_mut().enumerate() {
        let x = i as f32 / 255.0;
        *o = if x <= pts[0][0] { pts[0][1] } else if x >= pts[n - 1][0] { pts[n - 1][1] } else {
            let j = pts.windows(2).position(|w| x <= w[1][0]).unwrap_or(0);
            let h = (pts[j + 1][0] - pts[j][0]).max(1e-4);
            let t = (x - pts[j][0]) / h;
            let (t2, t3) = (t * t, t * t * t);
            (2.0 * t3 - 3.0 * t2 + 1.0) * pts[j][1] + (t3 - 2.0 * t2 + t) * h * m[j] + (-2.0 * t3 + 3.0 * t2) * pts[j + 1][1] + (t3 - t2) * h * m[j + 1]
        }.clamp(0.0, 1.0);
    }
    out
}

/// Lecture d'un LUT .cube ou .3dl : (taille, RVB en flottants).
pub fn read_lut(path: &str) -> Option<(usize, Vec<f32>)> {
    let s = std::fs::read_to_string(path).ok()?;
    let mut n = 0;
    let mut v: Vec<f32> = vec![];
    let d3 = path.to_lowercase().ends_with(".3dl");
    for l in s.lines() {
        let l = l.trim();
        if let Some(r) = l.strip_prefix("LUT_3D_SIZE") { n = r.trim().parse().ok()?; continue; }
        if l.starts_with("LUT_1D") { return None; }
        let q: Vec<f32> = l.split_whitespace().map_while(|x| x.parse().ok()).collect();
        if q.len() == 3 { v.extend(q); }
    }
    if n == 0 { n = ((v.len() / 3) as f32).cbrt().round() as usize; }
    if n < 2 || v.len() != n * n * n * 3 { return None; }
    if d3 {
        // .3dl : bleu varie le plus vite, valeurs entières
        let mx = if v.iter().cloned().fold(0.0, f32::max) > 1023.0 { 4095.0 } else { 1023.0 };
        let mut w = vec![0.0; v.len()];
        for r in 0..n { for g in 0..n { for b in 0..n { for k in 0..3 { w[(b * n * n + g * n + r) * 3 + k] = v[(r * n * n + g * n + b) * 3 + k] / mx; } } } }
        v = w;
    }
    Some((n, v))
}

pub fn anim_at(c: &Clip, t: f64) -> Anim {
    let mut a = Anim::default();
    let (i, o, l) = (c.st("in"), c.st("out"), c.st("combo"));
    if !i.is_empty() { let d = (c.v("in_dur", t) as f64).min(c.dur); if t < d { a = a.mix(effects::anim_in(i, (t / d) as f32)); } }
    if !o.is_empty() { let d = (c.v("out_dur", t) as f64).min(c.dur); if t > c.dur - d { a = a.mix(effects::anim_in(o, ((c.dur - t) / d) as f32)); } }
    if !l.is_empty() { a = a.mix(effects::anim_loop(l, (t / c.v("combo_dur", t).max(0.05) as f64) as f32, (t / c.dur.max(0.01)) as f32)); }
    a
}

/// Ce qu'un clip fournit au calque : texture, taille d'affichage, prémultiplié.
struct Content { tex: glow::Texture, w: f32, h: f32, own: Option<Rt>, text_scale: f32 }

impl Gpu {
    pub fn new(gl: Gl) -> Result<Gpu, String> {
        unsafe {
            let vao = gl.create_vertex_array()?;
            let ids: Vec<_> = color_ids().collect();
            let mut head = format!("#version 330 core\nuniform float C[{}];\n#define HSL0 {}\n", ids.len(), ids.iter().position(|i| *i == "h0").unwrap());
            for (i, id) in ids.iter().enumerate() { if !id.ends_with(|c: char| c.is_ascii_digit()) { head += &format!("#define k_{id} C[{i}]\n"); } }
            let layer = build(&gl, &format!("{head}{GRADE}{LAYER}")).map_err(|e| format!("calque : {e}"))?;
            let blend = build(&gl, BLEND).map_err(|e| format!("fusion : {e}"))?;
            let copy = build(&gl, COPY)?;
            let gauss = build(&gl, GAUSS)?;
            let portrait = build(&gl, PORTRAIT).map_err(|e| format!("portrait : {e}"))?;
            Ok(Gpu { gl, vao, layer, blend, copy, gauss, portrait, fx: Default::default(), trans: Default::default(), pool: vec![], texs: Default::default(), luts: Default::default(),
                curves: Default::default(), boxes: Default::default(), errors: vec![] })
        }
    }
    fn loc(&self, p: &Prog, n: &str) -> Option<glow::UniformLocation> {
        let mut m = p.loc.borrow_mut();
        if let Some(l) = m.get(n) { return l.clone(); }
        let l = unsafe { self.gl.get_uniform_location(p.p, n) };
        m.insert(n.into(), l.clone());
        l
    }
    fn f(&self, p: &Prog, n: &str, v: &[f32]) {
        let l = self.loc(p, n);
        let l = l.as_ref();
        unsafe { match v { [a] => self.gl.uniform_1_f32(l, *a), [a, b] => self.gl.uniform_2_f32(l, *a, *b), [a, b, c] => self.gl.uniform_3_f32(l, *a, *b, *c),
            [a, b, c, d] => self.gl.uniform_4_f32(l, *a, *b, *c, *d), _ => self.gl.uniform_1_f32_slice(l, v) } }
    }
    fn i(&self, p: &Prog, n: &str, v: i32) { let l = self.loc(p, n); unsafe { self.gl.uniform_1_i32(l.as_ref(), v) } }
    fn bind(&self, p: &Prog, n: &str, unit: u32, t: glow::Texture) {
        unsafe { self.gl.active_texture(glow::TEXTURE0 + unit); self.gl.bind_texture(glow::TEXTURE_2D, Some(t)); }
        self.i(p, n, unit as i32);
    }
    fn begin(&self, rt: &Rt, p: &Prog) {
        unsafe {
            self.gl.bind_framebuffer(glow::FRAMEBUFFER, Some(rt.fbo));
            self.gl.viewport(0, 0, rt.w, rt.h);
            self.gl.use_program(Some(p.p));
        }
    }
    fn draw(&self, over: bool) {
        unsafe {
            if over { self.gl.enable(glow::BLEND); self.gl.blend_equation(glow::FUNC_ADD); self.gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA); } else { self.gl.disable(glow::BLEND); }
            self.gl.draw_arrays(glow::TRIANGLES, 0, 3);
        }
    }
    unsafe fn new_tex(&self, filter: u32) -> glow::Texture {
        unsafe {
            let t = self.gl.create_texture().expect("texture");
            self.gl.bind_texture(glow::TEXTURE_2D, Some(t));
            for (k, v) in [(glow::TEXTURE_MIN_FILTER, filter), (glow::TEXTURE_MAG_FILTER, filter), (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE), (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE)] {
                self.gl.tex_parameter_i32(glow::TEXTURE_2D, k, v as i32);
            }
            t
        }
    }
    pub fn rt(&mut self, w: i32, h: i32) -> Rt {
        let (w, h) = (w.clamp(2, 8192), h.clamp(2, 8192));
        if let Some(i) = self.pool.iter().position(|r| r.w == w && r.h == h) { return self.pool.swap_remove(i); }
        unsafe {
            let tex = self.new_tex(glow::LINEAR);
            self.gl.tex_image_2d(glow::TEXTURE_2D, 0, glow::RGBA8 as i32, w, h, 0, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(None));
            let fbo = self.gl.create_framebuffer().expect("fbo");
            self.gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
            self.gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, Some(tex), 0);
            Rt { tex, fbo, w, h }
        }
    }
    pub fn put(&mut self, r: Rt) {
        self.pool.push(r);
        if self.pool.len() > 14 { let r = self.pool.remove(0); self.free(r); }
    }
    pub fn free(&self, r: Rt) { unsafe { self.gl.delete_framebuffer(r.fbo); self.gl.delete_texture(r.tex); } }
    fn clear(&self, r: &Rt, c: [f32; 4]) {
        unsafe { self.gl.bind_framebuffer(glow::FRAMEBUFFER, Some(r.fbo)); self.gl.viewport(0, 0, r.w, r.h); self.gl.clear_color(c[0], c[1], c[2], c[3]); self.gl.clear(glow::COLOR_BUFFER_BIT); }
    }
    /// État GL propre avant et après notre rendu (egui repose le sien à chaque dessin).
    pub fn enter(&self) {
        unsafe {
            self.gl.disable(glow::SCISSOR_TEST); self.gl.disable(glow::DEPTH_TEST); self.gl.disable(glow::CULL_FACE); self.gl.disable(glow::FRAMEBUFFER_SRGB);
            self.gl.color_mask(true, true, true, true);
            self.gl.bind_vertex_array(Some(self.vao));
            self.gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 1); self.gl.pixel_store_i32(glow::PACK_ALIGNMENT, 1);
            self.gl.pixel_store_i32(glow::UNPACK_ROW_LENGTH, 0);
        }
    }
    pub fn leave(&mut self) {
        unsafe {
            self.gl.bind_framebuffer(glow::FRAMEBUFFER, None); self.gl.bind_vertex_array(None); self.gl.use_program(None);
            self.gl.active_texture(glow::TEXTURE0); self.gl.disable(glow::BLEND);
        }
        let gl = self.gl.clone();
        self.texs.retain(|_, t| { let keep = t.used.elapsed().as_secs() < 6; if !keep { unsafe { gl.delete_texture(t.tex) } } keep });
    }
    /// Envoie des pixels prémultipliés dans la texture de cet emplacement (seulement si la clé a changé).
    pub fn upload(&mut self, slot: (u8, u64), f: &Frame) -> glow::Texture {
        let gl = self.gl.clone();
        if !self.texs.contains_key(&slot) {
            let tex = unsafe { self.new_tex(glow::LINEAR) };
            self.texs.insert(slot, Tex { tex, w: 0, h: 0, key: u64::MAX, used: Instant::now() });
        }
        let t = self.texs.get_mut(&slot).unwrap();
        t.used = Instant::now();
        if t.key != f.key || t.w != f.w as i32 || t.h != f.h as i32 {
            unsafe {
                gl.bind_texture(glow::TEXTURE_2D, Some(t.tex));
                if t.w != f.w as i32 || t.h != f.h as i32 {
                    gl.tex_image_2d(glow::TEXTURE_2D, 0, glow::RGBA8 as i32, f.w as i32, f.h as i32, 0, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(Some(&f.px)));
                } else {
                    gl.tex_sub_image_2d(glow::TEXTURE_2D, 0, 0, 0, f.w as i32, f.h as i32, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(Some(&f.px)));
                }
            }
            t.w = f.w as i32; t.h = f.h as i32; t.key = f.key;
        }
        t.tex
    }
    pub fn name(&self) -> String { unsafe { format!("{} · {}", self.gl.get_parameter_string(glow::RENDERER), self.gl.get_parameter_string(glow::VERSION)) } }
    pub fn read(&self, r: &Rt) -> Vec<u8> {
        let mut v = vec![0u8; (r.w * r.h * 4) as usize];
        unsafe {
            self.gl.bind_framebuffer(glow::FRAMEBUFFER, Some(r.fbo));
            self.gl.pixel_store_i32(glow::PACK_ALIGNMENT, 1);
            self.gl.read_pixels(0, 0, r.w, r.h, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelPackData::Slice(Some(&mut v)));
        }
        v
    }
    pub fn blit(&self, src: glow::Texture, dst: &Rt, m: [f32; 4], op: f32, over: bool) {
        self.begin(dst, &self.copy);
        self.bind(&self.copy, "src", 0, src);
        self.f(&self.copy, "m", &m);
        self.f(&self.copy, "op", &[op]);
        self.draw(over);
    }
    fn gauss(&mut self, src: glow::Texture, w: i32, h: i32, rx: f32, ry: f32) -> Rt {
        let a = self.rt(w, h);
        let b = self.rt(w, h);
        for (s, d, v) in [(src, &a, [rx, 0.0]), (a.tex, &b, [0.0, ry])] {
            self.begin(d, &self.gauss);
            self.bind(&self.gauss, "src", 0, s);
            self.f(&self.gauss, "d", &v);
            self.draw(false);
        }
        self.put(a);
        b
    }

    // ---- effets et transitions ----
    pub fn compile_fx(&mut self, id: &str) -> bool {
        let Some(d) = effects::fx(id) else { return false };
        if !self.fx.contains_key(d.id) {
            let r = unsafe { build(&self.gl, &format!("{}{}\nvoid main(){{o=fx(uv);}}", effects::FX_PRELUDE, d.code)) };
            if let Err(e) = &r { self.errors.push(format!("effet {} : {}", d.id, e.lines().next().unwrap_or(""))); }
            self.fx.insert(d.id, r.ok());
        }
        self.fx[d.id].is_some()
    }
    pub fn fx_ready(&self, id: &str) -> bool { self.fx.contains_key(id) }
    pub fn trans_ready(&self, i: usize) -> bool { self.trans.contains_key(&i) }
    /// Applique un effet ; rend une nouvelle cible.
    pub fn fx_pass(&mut self, id: &str, src: glow::Texture, w: i32, h: i32, t: f32, amt: f32, spd: f32, size: f32) -> Option<Rt> {
        if !self.compile_fx(id) { return None; }
        let d = effects::fx(id)?;
        let mut cur: Option<Rt> = None;
        for pass in 0..d.passes {
            let out = self.rt(w, h);
            let p = self.fx[d.id].as_ref().unwrap();
            self.begin(&out, p);
            self.bind(p, "src", 0, cur.as_ref().map_or(src, |c| c.tex));
            self.bind(p, "orig", 1, src);
            let time = t * spd;
            for (n, v) in [("time", time), ("amt", amt), ("size", size), ("beat", (1.0 - (time * 2.0).fract()).powi(3))] { self.f(p, n, &[v]); }
            self.f(p, "res", &[w as f32, h as f32]);
            self.i(p, "pass", pass);
            self.draw(false);
            if let Some(c) = cur.replace(out) { self.put(c); }
        }
        cur
    }
    pub fn compile_trans(&mut self, i: usize) -> bool {
        if !self.trans.contains_key(&i) {
            let r = unsafe { build(&self.gl, &effects::trans_src(i)) };
            if let Err(e) = &r { self.errors.push(format!("transition {} : {}", effects::TRANSITIONS[i].0, e.lines().next().unwrap_or(""))); }
            self.trans.insert(i, r.ok());
        }
        self.trans[&i].is_some()
    }
    pub fn trans_pass(&mut self, i: usize, a: glow::Texture, b: glow::Texture, w: i32, h: i32, x: f32) -> Rt {
        let out = self.rt(w, h);
        if self.compile_trans(i) {
            let p = self.trans[&i].as_ref().unwrap();
            self.begin(&out, p);
            self.bind(p, "A_", 0, a);
            self.bind(p, "B_", 1, b);
            self.f(p, "progress", &[x]);
            self.f(p, "ratio", &[w as f32 / h as f32]);
            self.draw(false);
        } else {
            self.blit(a, &out, [1.0, 1.0, 0.0, 0.0], 1.0, false);
            self.clear_alpha_mix(b, &out, x);
        }
        out
    }
    fn clear_alpha_mix(&self, b: glow::Texture, out: &Rt, x: f32) { self.blit(b, out, [1.0, 1.0, 0.0, 0.0], x, true); }

    // ---- réglages d'image ----
    fn lut(&mut self, path: &str) -> Option<glow::Texture> {
        if path.is_empty() { return None; }
        if !self.luts.contains_key(path) {
            let t = read_lut(path).map(|(n, v)| unsafe {
                let gl = &self.gl;
                let t = gl.create_texture().expect("texture");
                gl.bind_texture(glow::TEXTURE_3D, Some(t));
                for (k, v) in [(glow::TEXTURE_MIN_FILTER, glow::LINEAR), (glow::TEXTURE_MAG_FILTER, glow::LINEAR), (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE), (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE), (glow::TEXTURE_WRAP_R, glow::CLAMP_TO_EDGE)] {
                    gl.tex_parameter_i32(glow::TEXTURE_3D, k, v as i32);
                }
                let by: Vec<u8> = v.iter().flat_map(|f| f.to_ne_bytes()).collect();
                gl.tex_image_3d(glow::TEXTURE_3D, 0, glow::RGB16F as i32, n as i32, n as i32, n as i32, 0, glow::RGB, glow::FLOAT, glow::PixelUnpackData::Slice(Some(&by)));
                gl.bind_texture(glow::TEXTURE_3D, None);
                t
            });
            if t.is_none() { self.errors.push(format!("LUT illisible : {path}")); }
            self.luts.insert(path.into(), t);
        }
        self.luts[path]
    }
    fn curve_tex(&mut self, c: &[Vec<[f32; 2]>]) -> glow::Texture {
        use std::hash::{Hash, Hasher};
        let mut h = std::hash::DefaultHasher::new();
        for v in c { v.len().hash(&mut h); for p in v { p[0].to_bits().hash(&mut h); p[1].to_bits().hash(&mut h); } }
        let k = h.finish();
        if let Some(t) = self.curves.get(&k) { return *t; }
        if self.curves.len() > 40 { for (_, t) in self.curves.drain() { unsafe { self.gl.delete_texture(t) } } }
        let tb: Vec<_> = (0..4).map(|i| curve_table(c.get(i).map_or(&[], |v| v))).collect();
        let mut px = vec![255u8; 1024];
        for i in 0..256 { for k in 0..3 { let m = (tb[k + 1][i] * 255.0).round() as usize; px[i * 4 + k] = (tb[0][m.min(255)] * 255.0).round() as u8; } }
        let t = unsafe {
            let t = self.new_tex(glow::LINEAR);
            self.gl.tex_image_2d(glow::TEXTURE_2D, 0, glow::RGBA8 as i32, 256, 1, 0, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(Some(&px)));
            t
        };
        self.curves.insert(k, t);
        t
    }
    /// Pose tous les uniformes de couleur pour ce clip sur le programme « calque ».
    fn set_grade(&mut self, c: Option<(&Clip, f64, f32)>, t: f32) {
        let mut on = 0;
        if let Some((c, lt, k)) = c && c.color_active() {
            on = 1;
            let fid = c.st("filter");
            let fa = c.v("amt", lt) * k;
            let vals: Vec<f32> = color_ids().map(|id| c.v(id, lt) * k + if fid.is_empty() { 0.0 } else { effects::filter_val(fid, id) * fa }).collect();
            let h0 = color_ids().position(|i| i == "h0").unwrap();
            let hsl = vals[h0..].iter().any(|v| *v != 0.0);
            let lut = self.lut(c.st("lut"));
            let cv = if c.curves.is_empty() { None } else { Some(self.curve_tex(&c.curves)) };
            unsafe { self.gl.use_program(Some(self.layer.p)); }
            self.f(&self.layer, "C", &vals);
            self.i(&self.layer, "has_hsl", hsl as i32);
            self.i(&self.layer, "has_curve", cv.is_some() as i32);
            if let Some(t) = cv { self.bind(&self.layer, "curve_", 2, t); } else { self.i(&self.layer, "curve_", 2); }
            self.f(&self.layer, "has_lut", &[if lut.is_some() { c.v("lut_amt", lt) * k } else { 0.0 }]);
            if let Some(t) = lut { unsafe { self.gl.active_texture(glow::TEXTURE3); self.gl.bind_texture(glow::TEXTURE_3D, Some(t)); } }
        }
        unsafe { self.gl.use_program(Some(self.layer.p)); }
        self.i(&self.layer, "lut_", 3);
        self.i(&self.layer, "curve_", 2);
        self.i(&self.layer, "has_color", on);
        self.f(&self.layer, "time", &[t]);
    }
    fn plain_layer(&self, rt: &Rt, src: glow::Texture) {
        let p = &self.layer;
        self.begin(rt, p);
        self.bind(p, "src", 0, src);
        let (w, h) = (rt.w as f32, rt.h as f32);
        self.f(p, "res", &[w, h]); self.f(p, "ctr", &[w / 2.0, h / 2.0]); self.f(p, "hs", &[w / 2.0, h / 2.0]);
        self.f(p, "tilt", &[0.0, 0.0]); self.f(p, "flip", &[0.0, 0.0]); self.f(p, "crop", &[0.0; 4]);
        for n in ["rot", "radius", "border", "shadow", "rgbs"] { self.f(p, n, &[0.0]); }
        self.f(p, "op", &[1.0]); self.f(p, "wv", &[1.0]);
        for n in ["mask", "wipe", "keyon"] { self.i(p, n, 0); }
        self.i(p, "is_text", 1);
    }
    /// Vignette d'un filtre appliqué à une image.
    pub fn filter_thumb(&mut self, id: &str, src: glow::Texture, w: i32, h: i32) -> Rt {
        let mut c = Clip::new(0, Kind::Filter, 0.0, 1.0);
        c.set_str("filter", id);
        let out = self.rt(w, h);
        self.set_grade(Some((&c, 0.0, 1.0)), 0.0);
        self.plain_layer(&out, src);
        self.draw(false);
        out
    }

    // ---- calques ----
    fn content(&mut self, env: &mut Env, c: &Clip, t: f64, w: i32, h: i32, an: &Anim) -> Option<Content> {
        match c.kind {
            Kind::Video | Kind::Image => {
                let m = env.proj.media(c.media)?;
                let top = |id: &str| c.k.get(id).map_or(c.v(id, t), |k| k.iter().map(|k| k.v).fold(0.0, f32::max));
                let z = (top("scale") * top("sx").max(top("sy")) / (1.0 - (c.v("cl", t) + c.v("cr", t)).max(c.v("ct", t) + c.v("cb", t))).max(0.1)).clamp(1.0, 4.0).ceil();
                let f = env.bank.frame(c, m, t, (w as f32 * z) as u32, (h as f32 * z) as u32, env.wait)?;
                let tex = self.upload((env.tag, c.id as u64), &f);
                Some(Content { tex, w: f.w as f32, h: f.h as f32, own: None, text_scale: 0.0 })
            }
            Kind::Text => {
                let top = c.k.get("scale").map_or(c.v("scale", t), |k| k.iter().map(|k| k.v).fold(0.0, f32::max));
                let z = (top.clamp(1.0, 3.0) * 4.0).ceil() / 4.0;
                let f = env.text.raster(c, t, w, h, z, an.chars)?;
                let tex = self.upload((env.tag, c.id as u64), &f);
                Some(Content { tex, w: f.w as f32, h: f.h as f32, own: None, text_scale: z })
            }
            Kind::Compound => {
                let st = c.src_t(t);
                let keep = std::mem::take(&mut self.boxes);
                let r = self.render(env, &c.tracks, st, w, h, true);
                self.boxes = keep;
                Some(Content { tex: r.tex, w: w as f32, h: h as f32, own: Some(r), text_scale: 0.0 })
            }
            _ => None,
        }
    }
    /// Silhouette, fond, lumière et visage ; None si rien n'est réglé.
    fn portrait(&mut self, env: &mut Env, c: &Clip, t: f64, src: glow::Texture, w: i32, h: i32) -> Option<Rt> {
        if !matches!(c.kind, Kind::Video | Kind::Image) { return None; }
        let v = |id: &str| c.v(id, t);
        let a = [v("cut_soft"), v("cut_edge"), v("cut_line"), v("bokeh"), v("bgdim"), v("bggray")];
        let fw = ["f_slim", "f_eye", "f_nose", "f_chin", "f_fore", "f_mouth", "f_smile"].map(v);
        let fq = ["f_skin", "f_dark", "f_teeth", "f_bright", "f_lips", "f_blush", "f_shadow"].map(v);
        let hide = ["", "pixels", "flou", "barre"].iter().position(|x| *x == c.st("hide")).unwrap_or(0);
        let (cut, rl) = (v("cut") > 0.5, v("rl"));
        let back = cut || a[3..].iter().any(|x| *x > 0.001);
        let m = if back || rl > 0.001 { env.bank.ia.matte(c, t) } else { None };
        let fc = if hide > 0 || fw.iter().chain(&fq).any(|x| x.abs() > 0.001) { env.bank.ia.faces(c, t) } else { vec![] };
        if !(back && m.is_some()) && rl <= 0.001 && fc.is_empty() { return None; }
        let asp = w as f32 / h as f32;
        let mt = m.as_ref().map(|f| (self.upload((env.tag.wrapping_add(100), c.id as u64), f), f.w as f32, f.h as f32));
        let set = |g: &Gpu, mode: i32| {
            let p = &g.portrait;
            g.bind(p, "src", 0, src); g.bind(p, "mat_", 1, mt.map_or(src, |m| m.0)); g.bind(p, "blur_", 2, src);
            g.i(p, "mode", mode); g.i(p, "has_m", mt.is_some() as i32); g.i(p, "inv", (v("cut_inv") > 0.5) as i32); g.i(p, "cut", cut as i32);
            if let Some(m) = mt { g.f(p, "mpx", &[1.0 / m.1, 1.0 / m.2]); }
            g.f(p, "asp", &[asp]); g.f(p, "A", &a);
        };
        let blur = (a[3] > 0.001 && mt.is_some()).then(|| {
            let k = (540.0 / h.min(w) as f32).min(1.0);
            let (bw, bh) = (((w as f32 * k) as i32).max(2), ((h as f32 * k) as i32).max(2));
            let b = self.rt(bw, bh);
            self.begin(&b, &self.portrait); set(self, 1); self.draw(false);
            let r = a[3] * 0.09;
            let g = self.gauss(b.tex, bw, bh, r / asp.max(1.0), r * asp.min(1.0));
            self.put(b);
            g
        });
        let out = self.rt(w, h);
        let p = &self.portrait;
        self.begin(&out, p);
        set(self, 0);
        if let Some(b) = &blur { self.bind(p, "blur_", 2, b.tex); }
        self.f(p, "rl", &[rl, v("rlx"), v("rly")]);
        for (n, k) in [("rlc", "rl_color"), ("cutc", "cut_color"), ("lipc", "lips_color"), ("bluc", "blush_color"), ("shac", "shade_color")] { self.f(p, n, &hex(c.st(k))); }
        self.f(p, "W", &fw); self.f(p, "Q", &fq); self.i(p, "nf", fc.len() as i32); self.i(p, "hide", hide as i32);
        let (mut bx, mut kp) = ([0.0f32; 16], [0.0f32; 40]);
        for (i, f) in fc.iter().take(4).enumerate() { bx[i * 4..i * 4 + 4].copy_from_slice(&f[..4]); kp[i * 10..i * 10 + 10].copy_from_slice(&f[4..14]); }
        self.f(p, "F", &bx); self.f(p, "K", &kp);
        self.draw(false);
        unsafe { self.gl.active_texture(glow::TEXTURE0); }
        if let Some(b) = blur { self.put(b); }
        Some(out)
    }
    /// Dessine le calque du clip au temps local `t` par-dessus `dst`.
    fn layer(&mut self, env: &mut Env, c: &Clip, t: f64, dst: &Rt, bg: bool) {
        let (w, h) = (dst.w, dst.h);
        // invisible (autre caméra, fondu terminé) : rien à décoder
        if c.v("opacity", t) <= 0.001 { if bg { self.background(env, c, None, dst); } return; }
        let an = anim_at(c, t.clamp(0.0, c.dur));
        let Some(ct) = self.content(env, c, t, w, h, &an) else {
            if bg { self.background(env, c, None, dst); }
            return;
        };
        let (wf, hf) = (w as f32, h as f32);
        if bg { self.background(env, c, Some((ct.tex, ct.w, ct.h)), dst); }
        let is_text = c.kind == Kind::Text;
        let mut tex = ct.tex;
        let mut own = ct.own;
        if let Some(r) = self.portrait(env, c, t, tex, ct.w as i32, ct.h as i32) { tex = r.tex; if let Some(o) = own.replace(r) { self.put(o); } }
        let v = |id: &str| c.v(id, t);
        let crop = [v("cl"), v("ct"), v("cr"), v("cb")];
        let (kw, kh) = ((1.0 - crop[0] - crop[2]).max(0.02), (1.0 - crop[1] - crop[3]).max(0.02));
        let sc = v("scale");
        let fit = if is_text { sc / ct.text_scale } else { (wf / (ct.w * kw)).min(hf / (ct.h * kh)) * sc };
        let hs = [(ct.w * kw * fit * 0.5 * v("sx") * an.sx).abs().max(0.5), (ct.h * kh * fit * 0.5 * v("sy") * an.sy).abs().max(0.5)];
        let ctr = [wf / 2.0 + (v("x") + an.dx) * wf / 2.0, hf / 2.0 - v("y") * hf / 2.0 + an.dy * hf / 2.0];
        let rot = (v("rot") + an.rot).to_radians();
        self.boxes.insert(c.id, Bx { cx: ctr[0] / wf, cy: ctr[1] / hf, hw: hs[0] / wf, hh: hs[1] / hf, rot });
        if !c.fx.is_empty() || an.blur > 0.001 {
            // effets du clip : à la taille affichée, plafonnée à l'écran
            let k = (wf / ct.w).min(hf / ct.h).min(1.0);
            let (fw, fh) = ((ct.w * k).round() as i32, (ct.h * k).round() as i32);
            for f in &c.fx {
                let [amt, spd, size] = c.fxv(f, t);
                if let Some(r) = self.fx_pass(&f.id, tex, fw, fh, t as f32, amt, spd, size) { tex = r.tex; if let Some(o) = own.replace(r) { self.put(o); } }
            }
            if an.blur > 0.001 {
                let r = self.gauss(tex, fw, fh, an.blur * 0.08 * fh as f32 / fw as f32, an.blur * 0.08);
                tex = r.tex;
                if let Some(o) = own.replace(r) { self.put(o); }
            }
        }
        self.set_grade(Some((c, t, 1.0)), t as f32);
        let mode = effects::BLENDS.iter().position(|b| b.0 == c.st("blend")).unwrap_or(0);
        let lay = if mode > 0 { let r = self.rt(w, h); self.clear(&r, [0.0; 4]); Some(r) } else { None };
        let p = &self.layer;
        self.begin(lay.as_ref().unwrap_or(dst), p);
        self.bind(p, "src", 0, tex);
        self.f(p, "res", &[wf, hf]); self.f(p, "ctr", &ctr); self.f(p, "hs", &hs);
        self.f(p, "tilt", &[(v("tiltx") + an.tilt_x) * 1.2, (v("tilty") + an.tilt_y) * 1.2]);
        self.f(p, "flip", &[v("flipx"), v("flipy")]); self.f(p, "crop", &crop);
        self.f(p, "rot", &[rot]); self.f(p, "op", &[v("opacity") * an.a.clamp(0.0, 1.0)]);
        self.f(p, "radius", &[v("radius")]); self.f(p, "border", &[v("border")]); self.f(p, "shadow", &[v("shadow")]);
        self.f(p, "bcol", &hex(c.st("border_color")));
        self.f(p, "wv", &[an.wv]); self.i(p, "wipe", an.wipe); self.f(p, "rgbs", &[an.rgb]);
        self.i(p, "is_text", is_text as i32);
        self.i(p, "mask", effects::MASKS.iter().position(|m| m.0 == c.st("mask")).unwrap_or(0) as i32);
        self.f(p, "M", &[v("mx"), v("my"), v("mw"), v("mh"), v("mrot"), v("mfeather"), v("mround"), v("minv")]);
        self.i(p, "keyon", (v("key") > 0.5) as i32); self.f(p, "keyc", &hex(c.st("key_color")));
        self.f(p, "keyp", &[v("key_sim"), v("key_soft"), v("key_spill")]);
        self.draw(true);
        if let Some(l) = lay {
            let old = self.rt(w, h);
            self.blit(dst.tex, &old, [1.0, 1.0, 0.0, 0.0], 1.0, false);
            let p = &self.blend;
            self.begin(dst, p);
            self.bind(p, "src", 0, l.tex); self.bind(p, "dst", 1, old.tex); self.i(p, "mode", mode as i32);
            self.draw(false);
            self.put(l); self.put(old);
        }
        if let Some(o) = own { self.put(o); }
    }
    fn background(&mut self, env: &mut Env, c: &Clip, src: Option<(glow::Texture, f32, f32)>, dst: &Rt) {
        let bg = if c.st("canvas_bg").is_empty() { env.proj.bg.clone() } else { c.st("canvas_bg").to_string() };
        let (w, h) = (dst.w as f32, dst.h as f32);
        let cover = |iw: f32, ih: f32| { let k = (w / iw).max(h / ih); [w / (iw * k), h / (ih * k), 0.0, 0.0] };
        if let Some(k) = bg.strip_prefix("blur") {
            let Some((t, iw, ih)) = src else { return self.clear(dst, [0.0, 0.0, 0.0, 1.0]) };
            let r: f32 = k.trim_start_matches(':').parse().unwrap_or(2.0);
            let (sw, sh) = if w > h { (200, (200.0 * h / w) as i32) } else { ((200.0 * w / h) as i32, 200) };
            let s = self.rt(sw, sh);
            self.clear(&s, [0.0, 0.0, 0.0, 1.0]);
            self.blit(t, &s, cover(iw, ih), 1.0, true);
            let b = self.gauss(s.tex, sw, sh, 0.03 * r * h / w.max(h), 0.03 * r * w / w.max(h));
            self.blit(b.tex, dst, [1.0, 1.0, 0.0, 0.0], 1.0, false);
            self.put(s); self.put(b);
        } else if bg.starts_with('#') || bg.is_empty() {
            let c = hex(if bg.is_empty() { "#000000" } else { &bg });
            self.clear(dst, [c[0], c[1], c[2], 1.0]);
        } else {
            self.clear(dst, [0.0, 0.0, 0.0, 1.0]);
            if let Some(f) = env.bank.image(&bg, env.wait) {
                use std::hash::{Hash, Hasher};
                let mut hs = std::hash::DefaultHasher::new();
                bg.hash(&mut hs);
                let t = self.upload((200 + env.tag, hs.finish()), &f);
                self.blit(t, dst, cover(f.w as f32, f.h as f32), 1.0, true);
            }
        }
    }
    /// Rend une pile de pistes au temps `t`. À l'appelant de rendre la cible avec `put`.
    pub fn render(&mut self, env: &mut Env, tracks: &[Track], t: f64, w: i32, h: i32, transparent: bool) -> Rt {
        let mut acc = self.rt(w, h);
        if transparent { self.clear(&acc, [0.0; 4]); } else {
            let c = if env.proj.bg.starts_with('#') { hex(&env.proj.bg) } else { [0.0; 3] };
            self.clear(&acc, [c[0], c[1], c[2], 1.0]);
        }
        for tr in tracks {
            if tr.kind == TrackKind::Audio || tr.hide { continue; }
            let main = tr.kind == TrackKind::Main && !transparent;
            // transition en cours ?
            let mut done = false;
            for i in 0..tr.clips.len() {
                let a = &tr.clips[i];
                let (Some(tn), Some(b)) = (&a.trans, tr.clips.get(i + 1)) else { continue };
                if a.off || b.off || !a.visual() || !b.visual() || (b.start - a.end()).abs() > 0.05 { continue; }
                let d = tn.dur.min(a.dur).min(b.dur).max(0.05);
                let cut = b.start;
                if t < cut - d / 2.0 || t >= cut + d / 2.0 { continue; }
                let Some(ix) = effects::trans(&tn.id) else { continue };
                let x = ((t - (cut - d / 2.0)) / d) as f32;
                let (ra, rb) = (self.rt(w, h), self.rt(w, h));
                for (c, r) in [(a, &ra), (b, &rb)] {
                    if !main { self.clear(r, [0.0; 4]); }
                    self.layer(env, c, t - c.start, r, main);
                }
                let o = self.trans_pass(ix, ra.tex, rb.tex, w, h, x);
                self.blit(o.tex, &acc, [1.0, 1.0, 0.0, 0.0], 1.0, true);
                self.put(ra); self.put(rb); self.put(o);
                done = true;
                break;
            }
            if done { continue; }
            for c in &tr.clips {
                if c.off || t < c.start - 1e-6 || t >= c.end() - 1e-6 { continue; }
                let lt = t - c.start;
                match c.kind {
                    Kind::Fx => {
                        if let Some(r) = self.fx_pass(c.st("fx"), acc.tex, w, h, lt as f32, c.v("amt", lt), c.v("fspd", lt), c.v("fsize", lt)) { let o = std::mem::replace(&mut acc, r); self.put(o); }
                    }
                    Kind::Filter | Kind::Adjust => {
                        let r = self.rt(w, h);
                        self.set_grade(Some((c, lt, c.v("opacity", lt))), t as f32);
                        self.plain_layer(&r, acc.tex);
                        self.draw(false);
                        let o = std::mem::replace(&mut acc, r);
                        self.put(o);
                    }
                    Kind::Audio => {}
                    _ => self.layer(env, c, lt, &acc, main),
                }
            }
        }
        acc
    }
}
