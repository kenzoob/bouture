//! Catalogues : effets GLSL, filtres, animations, transitions, styles de texte, courbes de vitesse, voix.
include!(concat!(env!("OUT_DIR"), "/transitions.rs"));

pub struct FxDef { pub id: &'static str, pub label: &'static str, pub cat: &'static str, pub passes: i32, pub code: &'static str }
const fn e(id: &'static str, label: &'static str, cat: &'static str, passes: i32, code: &'static str) -> FxDef { FxDef { id, label, cat, passes, code } }

/// Fonctions communes à tous les effets. uv (0,0) = haut gauche. `amt` 0..1, `size` 0..1, `time` déjà multiplié par la vitesse.
pub const FX_PRELUDE: &str = r#"#version 330 core
uniform sampler2D src; uniform sampler2D orig; uniform float time, amt, size, beat; uniform vec2 res; uniform int pass;
in vec2 uv; out vec4 o;
#define PI 3.14159265
vec4 tex(vec2 p){return texture(src,p);}
vec4 texm(vec2 p){return texture(src,abs(mod(p+1.0,2.0)-1.0));}
float rnd(vec2 p){return fract(sin(dot(p,vec2(12.9898,78.233)))*43758.5453);}
float rnd1(float p){return rnd(vec2(p,p*1.7));}
float noise(vec2 p){vec2 i=floor(p),f=fract(p);f=f*f*(3.0-2.0*f);return mix(mix(rnd(i),rnd(i+vec2(1,0)),f.x),mix(rnd(i+vec2(0,1)),rnd(i+vec2(1,1)),f.x),f.y);}
float fbm(vec2 p){float a=0.5,s=0.0;for(int i=0;i<5;i++){s+=a*noise(p);p=p*2.03+7.1;a*=0.5;}return s;}
float luma(vec3 c){return dot(c,vec3(.299,.587,.114));}
vec3 hsv(vec3 c){vec3 p=abs(fract(c.xxx+vec3(1.,2./3.,1./3.))*6.-3.);return c.z*mix(vec3(1.),clamp(p-1.,0.,1.),c.y);}
mat2 rot(float a){float s=sin(a),c=cos(a);return mat2(c,-s,s,c);}
vec4 gauss(sampler2D t,vec2 p,vec2 d){vec4 s=vec4(0);float w=0.;for(int i=-12;i<=12;i++){float g=exp(-float(i*i)/50.);s+=texture(t,p+d*float(i)/12.)*g;w+=g;}return s/w;}
vec4 spiral(vec2 p,float r){vec4 s=vec4(0);float a=0.;for(int i=0;i<40;i++){a+=2.39996;float q=sqrt(float(i)/40.)*r;s+=tex(p+vec2(cos(a),sin(a))*q*vec2(res.y/res.x,1.));}return s/40.;}
#define ASP (res.x/res.y)
"#;

pub static FX: &[FxDef] = &[
    // Flou et netteté
    e("blur", "Flou", "Flou", 2, "vec4 fx(vec2 p){float r=amt*size*.12;return gauss(src,p,pass==0?vec2(r/ASP,0):vec2(0,r));}"),
    e("blur_radial", "Flou radial", "Flou", 1, "vec4 fx(vec2 p){vec4 s=vec4(0);for(int i=0;i<28;i++){s+=tex(.5+(p-.5)*(1.-amt*size*.5*float(i)/28.));}return s/28.;}"),
    e("blur_spin", "Flou tournant", "Flou", 1, "vec4 fx(vec2 p){vec4 s=vec4(0);vec2 q=(p-.5)*vec2(ASP,1);for(int i=-12;i<=12;i++){s+=tex(rot(float(i)/12.*amt*size*.4)*q/vec2(ASP,1)+.5);}return s/25.;}"),
    e("blur_motion", "Flou de mouvement", "Flou", 1, "vec4 fx(vec2 p){vec4 s=vec4(0);for(int i=-14;i<=14;i++)s+=texm(p+vec2(float(i)/14.*amt*size*.2,0));return s/29.;}"),
    e("tiltshift", "Maquette", "Flou", 1, "vec4 fx(vec2 p){float k=smoothstep(.08,.45,abs(p.y-.5));vec4 c=spiral(p,k*amt*.03);c.rgb=mix(vec3(luma(c.rgb)),c.rgb,1.+.35*amt);return c;}"),
    e("bokeh", "Fond flou, centre net", "Flou", 1, "vec4 fx(vec2 p){float d=length((p-.5)*vec2(ASP,1));return spiral(p,smoothstep(size*.6,size*.6+.3,d)*amt*.04);}"),
    e("focus", "Mise au point", "Flou", 1, "vec4 fx(vec2 p){return spiral(p,amt*.05*pow(.5+.5*cos(time*2.),2.));}"),
    e("sharpen", "Netteté forte", "Flou", 1, "vec4 fx(vec2 p){vec2 d=1.5/res;vec4 c=tex(p);vec4 b=(tex(p+vec2(d.x,0))+tex(p-vec2(d.x,0))+tex(p+vec2(0,d.y))+tex(p-vec2(0,d.y)))*.25;return vec4(clamp(c.rgb+(c.rgb-b.rgb)*3.*amt,0.,1.),c.a);}"),
    // Lumière
    e("glow", "Halo doux", "Lumière", 3, "vec4 fx(vec2 p){float r=.02+size*.1;if(pass==0){vec4 c=tex(p);return c*smoothstep(.45,.95,luma(c.rgb));}if(pass==1)return gauss(src,p,vec2(r/ASP,0));vec4 g=gauss(src,p,vec2(0,r));vec4 c=texture(orig,p);return vec4(1.-(1.-c.rgb)*(1.-g.rgb*1.6*amt),c.a);}"),
    e("dream", "Rêve", "Lumière", 2, "vec4 fx(vec2 p){float r=.03+size*.06;vec4 g=gauss(src,p,pass==0?vec2(r/ASP,0):vec2(0,r));if(pass==0)return g;vec4 c=texture(orig,p);vec3 s=1.-(1.-c.rgb)*(1.-g.rgb);return vec4(mix(c.rgb,s*vec3(1.02,.96,1.),amt*.8),c.a);}"),
    e("flash", "Flash", "Lumière", 1, "vec4 fx(vec2 p){float k=pow(1.-fract(time*1.5),3.);return tex(p)+vec4(vec3(k*amt),0);}"),
    e("strobe", "Stroboscope", "Lumière", 1, "vec4 fx(vec2 p){vec4 c=tex(p);float k=step(.5,fract(time*6.));return mix(c,vec4(vec3(k),1),amt*.6*k);}"),
    e("blackflash", "Clignotement noir", "Lumière", 1, "vec4 fx(vec2 p){vec4 c=tex(p);c.rgb*=1.-amt*step(.6,fract(time*5.));return c;}"),
    e("leak", "Fuite de lumière", "Lumière", 1, "vec4 fx(vec2 p){vec4 c=tex(p);float n=fbm(p*vec2(1.5,1.)+vec2(time*.25,time*.1));float k=smoothstep(.45,.95,n+(1.-p.x)*.35)*amt;vec3 l=mix(vec3(1.,.35,.1),vec3(1.,.8,.35),n);return vec4(1.-(1.-c.rgb)*(1.-l*k),c.a);}"),
    e("rays", "Rayons", "Lumière", 1, "vec4 fx(vec2 p){vec4 c=tex(p);vec3 s=vec3(0);vec2 q=vec2(.5,-.1);for(int i=0;i<32;i++){vec3 t=tex(mix(p,q,float(i)/32.*.8*size*1.5)).rgb;s+=t*smoothstep(.6,1.,luma(t));}return vec4(c.rgb+s/32.*2.5*amt,c.a);}"),
    e("neon", "Contours néon", "Lumière", 1, "vec4 fx(vec2 p){vec2 d=(1.+size*3.)/res;vec3 a=tex(p+vec2(d.x,0)).rgb-tex(p-vec2(d.x,0)).rgb,b=tex(p+vec2(0,d.y)).rgb-tex(p-vec2(0,d.y)).rgb;float g=sqrt(dot(a,a)+dot(b,b));vec4 c=tex(p);vec3 n=hsv(vec3(fract(p.x*.6+p.y*.4+time*.2),.85,1.))*smoothstep(.1,.7,g)*2.;return vec4(mix(c.rgb,c.rgb*.15+n,amt),c.a);}"),
    e("spot", "Projecteur", "Lumière", 1, "vec4 fx(vec2 p){vec4 c=tex(p);vec2 q=(p-.5-vec2(sin(time)*.15,cos(time*.7)*.1))*vec2(ASP,1);c.rgb*=mix(1.,smoothstep(.1+size*.5,size*.3,length(q)),amt*.9);return c;}"),
    e("disco", "Disco", "Lumière", 1, "vec4 fx(vec2 p){vec4 c=tex(p);vec3 h=hsv(vec3(fract(floor(time*3.)*.27),.8,1.));return vec4(mix(c.rgb,c.rgb*h*1.5,amt),c.a);}"),
    // Glitch
    e("rgb", "Décalage RVB", "Glitch", 1, "vec4 fx(vec2 p){float d=amt*size*.05;vec4 c=tex(p);return vec4(tex(p+vec2(d,0)).r,c.g,tex(p-vec2(d,0)).b,c.a);}"),
    e("rgb_shake", "RVB secoué", "Glitch", 1, "vec4 fx(vec2 p){float t=floor(time*14.);vec2 d=(vec2(rnd1(t),rnd1(t+9.))-.5)*amt*size*.1;vec4 c=tex(p);return vec4(tex(p+d).r,c.g,tex(p-d).b,c.a);}"),
    e("glitch", "Glitch", "Glitch", 1, "vec4 fx(vec2 p){float t=floor(time*10.);float on=step(.35,rnd1(t));float y=floor(p.y*(8.+30.*(1.-size)));float s=step(.75,rnd(vec2(y,t)))*(rnd(vec2(t,y))-.5)*.35*amt*on;vec4 a=texm(p+vec2(s,0));return vec4(texm(p+vec2(s+.012*amt*on,0)).r,a.g,texm(p+vec2(s-.012*amt*on,0)).b,a.a);}"),
    e("blocks", "Glitch en blocs", "Glitch", 1, "vec4 fx(vec2 p){float t=floor(time*9.);vec2 b=floor(p*vec2(ASP,1)*(6.+10.*(1.-size)));float k=step(1.-.22*amt,rnd(b+t));vec2 d=(vec2(rnd(b+t+1.),rnd(b+t+2.))-.5)*.3*k;vec4 c=texm(p+d);if(k>0.&&rnd(b+t+5.)>.6)c.rgb=c.gbr;return c;}"),
    e("datamosh", "Pixels fondus", "Glitch", 1, "vec4 fx(vec2 p){vec2 b=floor(p*28.)/28.;vec2 d=(vec2(noise(b*6.+time),noise(b*6.-time+8.))-.5)*.25*amt;return texm(p+d*smoothstep(.4,.7,noise(b*4.+time*.5)));}"),
    e("scan", "Balayage", "Glitch", 1, "vec4 fx(vec2 p){float y=fract(time*.4);float d=p.y-y;float k=exp(-d*d*200.);vec4 c=texm(p+vec2(k*.08*amt*sin(p.y*90.),0));c.rgb+=k*.25*amt;return c;}"),
    e("interlace", "Entrelacé", "Glitch", 1, "vec4 fx(vec2 p){float l=mod(floor(p.y*res.y/(2.+size*6.)),2.);return texm(p+vec2((l-.5)*.04*amt*(.6+.4*sin(time*9.)),0));}"),
    e("signal", "Perte de signal", "Glitch", 1, "vec4 fx(vec2 p){float t=time;float b=smoothstep(.55,.9,noise(vec2(t*3.,1.)));float r=(p.y+fract(t*.7)*b);vec4 c=texm(vec2(p.x+(noise(vec2(p.y*40.,t*20.))-.5)*.2*amt*b,mix(p.y,fract(r),step(.8,b)*amt)));float n=rnd(p*res.y+t);return vec4(mix(c.rgb,vec3(n),b*.35*amt),c.a);}"),
    // Rétro
    e("vhs", "VHS", "Rétro", 1, "vec4 fx(vec2 p){float t=time;float w=(noise(vec2(p.y*3.,t*2.))-.5)*.012+(noise(vec2(p.y*200.,t*30.))-.5)*.004;vec2 q=p+vec2(w*amt,0);vec3 c;float d=.006*amt;c.r=tex(q+vec2(d,0)).r;c.g=tex(q).g;c.b=tex(q-vec2(d,0)).b;c+= (rnd(p*res+t)-.5)*.12*amt;c*=1.-.12*amt*sin(p.y*res.y*1.6);float b=step(.985,noise(vec2(p.y*14.+t*3.,t)));c+=b*.15*amt;c=mix(c,vec3(luma(c)),.2*amt);return vec4(c,tex(p).a);}"),
    e("crt", "Écran cathodique", "Rétro", 1, "vec4 fx(vec2 p){vec2 q=p*2.-1.;q*=1.+dot(q,q)*.08*amt;q=q*.5+.5;if(q.x<0.||q.y<0.||q.x>1.||q.y>1.)return vec4(0,0,0,1);vec4 c=tex(q);c.rgb*=1.-.3*amt*(.5+.5*sin(q.y*res.y*2.));vec3 m=vec3(mod(gl_FragCoord.x,3.)<1.?1.:.75,mod(gl_FragCoord.x,3.)>=1.&&mod(gl_FragCoord.x,3.)<2.?1.:.75,mod(gl_FragCoord.x,3.)>=2.?1.:.75);c.rgb*=mix(vec3(1),m*1.2,amt);return c;}"),
    e("film", "Vieux film", "Rétro", 1, "vec4 fx(vec2 p){float t=floor(time*16.);vec2 q=p+(vec2(rnd1(t),rnd1(t+3.))-.5)*.006*amt;vec4 c=tex(q);float g=luma(c.rgb);vec3 s=g*vec3(1.08,.96,.76);s+=(rnd(p*res+t)-.5)*.2;float x=rnd1(t+5.);s-=smoothstep(.0016,.0,abs(p.x-x))*.35*step(.6,rnd1(t+8.));float d=length((p-vec2(rnd1(t+11.),rnd1(t+12.)))*vec2(ASP,1));s-=smoothstep(.008,.0,d)*.6;s*=.92+.12*rnd1(t+2.);s*=1.-.8*pow(length(p-.5),2.);return vec4(mix(c.rgb,s,amt),c.a);}"),
    e("super8", "Super 8", "Rétro", 1, "vec4 fx(vec2 p){float t=floor(time*18.);vec4 c=tex(p+vec2(0,(rnd1(t)-.5)*.008*amt));vec3 s=pow(c.rgb,vec3(.9,1.,1.15))*vec3(1.1,1.,.82);s+=(noise(p*res*.6+t*7.)-.5)*.16;s*=1.-1.1*pow(length(p-.5),2.2);vec2 q=abs(p-.5)*2.;float m=1.-smoothstep(.93,.97,pow(pow(q.x,10.)+pow(q.y,10.),.1));return vec4(mix(c.rgb,s*m,amt),c.a);}"),
    e("pixel", "Pixels", "Rétro", 1, "vec4 fx(vec2 p){float n=mix(res.y,12.+(1.-size)*110.,amt);vec2 g=vec2(n*ASP,n);return tex((floor(p*g)+.5)/g);}"),
    e("gameboy", "Console rétro", "Rétro", 1, "vec4 fx(vec2 p){float n=144.;vec2 g=vec2(n*ASP,n);vec2 q=(floor(p*g)+.5)/g;vec4 c=tex(q);float l=luma(c.rgb);float d=mod(floor(p.x*g.x)+floor(p.y*g.y),2.)*.12-.06;l=floor((l+d)*4.)/3.;vec3 a=mix(vec3(.06,.22,.06),vec3(.61,.74,.06),clamp(l,0.,1.));return vec4(mix(tex(p).rgb,a,amt),c.a);}"),
    e("halftone", "Trame de points", "Rétro", 1, "vec4 fx(vec2 p){float n=40.+(1.-size)*140.;vec2 q=rot(.5)*(p*vec2(ASP,1))*n;vec2 c=(floor(q)+.5);vec4 s=tex(p);float l=luma(s.rgb);float k=smoothstep(.02,-.08,length(q-c)-(1.-l)*.75);return vec4(mix(s.rgb,mix(vec3(.98,.96,.9),vec3(.08),k),amt),s.a);}"),
    e("riso", "Impression riso", "Rétro", 1, "vec4 fx(vec2 p){vec4 s=tex(p);float a=luma(tex(p+vec2(.003,.002)).rgb),b=luma(s.rgb);vec3 c=vec3(.97,.95,.9);c*=mix(vec3(1.,.38,.35),vec3(1),smoothstep(.25,.75,a+(rnd(p*res)-.5)*.4));c*=mix(vec3(.1,.3,.65),vec3(1),smoothstep(.1,.5,b+(rnd(p*res+3.)-.5)*.4));return vec4(mix(s.rgb,c,amt),s.a);}"),
    e("camera", "Caméscope", "Rétro", 1, "vec4 fx(vec2 p){vec4 c=tex(p);vec2 q=(p-.5)*vec2(ASP,1);vec2 h=vec2(ASP,1)*.45;vec2 a=abs(q);float l=0.;float w=.004;if(a.x<h.x+w&&a.y<h.y+w&&(abs(a.x-h.x)<w&&a.y>h.y-.1||abs(a.y-h.y)<w&&a.x>h.x-.1))l=1.;if(abs(q.x)<.03&&abs(q.y)<.0025||abs(q.y)<.03&&abs(q.x)<.0025)l=.8;c.rgb=mix(c.rgb,vec3(1),l*amt);float r=length(q-vec2(-h.x+.06,-h.y+.06));c.rgb=mix(c.rgb,vec3(1,.1,.1),smoothstep(.016,.013,r)*step(.5,fract(time))*amt);return c;}"),
    // Déformation
    e("wave", "Vagues", "Déformation", 1, "vec4 fx(vec2 p){return texm(p+vec2(sin(p.y*(6.+size*20.)+time*4.),cos(p.x*(6.+size*20.)+time*3.))*.02*amt);}"),
    e("water", "Sous l'eau", "Déformation", 1, "vec4 fx(vec2 p){vec2 d=vec2(fbm(p*5.+time*.6),fbm(p*5.-time*.5+4.))-.5;vec4 c=texm(p+d*.08*amt);c.rgb=mix(c.rgb,c.rgb*vec3(.75,1.,1.15)+pow(fbm(p*9.+d*4.+time*.4),4.)*.6,amt*.7);return c;}"),
    e("heat", "Chaleur", "Déformation", 1, "vec4 fx(vec2 p){float n=noise(vec2(p.x*22.,p.y*14.+time*5.))-.5;return texm(p+vec2(n*.018,n*.01)*amt);}"),
    e("fisheye", "Très grand angle", "Déformation", 1, "vec4 fx(vec2 p){vec2 q=(p-.5)*2.;float r=length(q);return texm(q*(1.-.45*amt*(1.-r*r*.5))*.5+.5);}"),
    e("bulge", "Bulle", "Déformation", 1, "vec4 fx(vec2 p){vec2 q=(p-.5)*vec2(ASP,1);float r=length(q),R=.15+size*.4;if(r<R)q*=mix(1.,pow(r/R,.8*amt),1.);return texm(q/vec2(ASP,1)+.5);}"),
    e("swirl", "Tourbillon", "Déformation", 1, "vec4 fx(vec2 p){vec2 q=(p-.5)*vec2(ASP,1);float r=length(q);q=rot(amt*5.*smoothstep(.2+size*.5,0.,r)*sin(time))*q;return texm(q/vec2(ASP,1)+.5);}"),
    e("ripple", "Onde de choc", "Déformation", 1, "vec4 fx(vec2 p){vec2 q=(p-.5)*vec2(ASP,1);float r=length(q),w=fract(time*.7)*1.3;float d=r-w;return texm(p+normalize(q+1e-5)*sin(d*40.)*exp(-d*d*60.)*.05*amt);}"),
    e("mirror", "Miroir", "Déformation", 1, "vec4 fx(vec2 p){return mix(tex(p),tex(vec2(p.x<.5?p.x:1.-p.x,p.y)),step(.01,amt));}"),
    e("mirror4", "Miroir quadruple", "Déformation", 1, "vec4 fx(vec2 p){return tex(vec2(p.x<.5?p.x:1.-p.x,p.y<.5?p.y:1.-p.y));}"),
    e("kaleido", "Kaléidoscope", "Déformation", 1, "vec4 fx(vec2 p){vec2 q=(p-.5)*vec2(ASP,1);float a=atan(q.y,q.x)+time*.2,r=length(q);float n=PI/(3.+floor(size*6.));a=abs(mod(a,2.*n)-n);return mix(tex(p),texm(vec2(cos(a),sin(a))*r/vec2(ASP,1)+.5),amt);}"),
    e("tunnel", "Tunnel", "Déformation", 1, "vec4 fx(vec2 p){vec2 q=p-.5;float m=max(abs(q.x),abs(q.y))*2.;float k=fract(log(max(m,.001))/log(2.)*1.+time*.5);return mix(tex(p),tex(q/max(m,.001)*exp2(k-1.)*1.+.5),amt);}"),
    e("glass", "Verre dépoli", "Déformation", 1, "vec4 fx(vec2 p){vec2 c=floor(p*res/2.);return texm(p+(vec2(rnd(c),rnd(c+7.))-.5)*.08*amt*size);}"),
    e("fluted", "Verre cannelé", "Déformation", 1, "vec4 fx(vec2 p){float n=12.+(1.-size)*50.;float f=fract(p.x*n)-.5;return texm(p+vec2(f*f*f*.5*amt,0));}"),
    // Mouvement
    e("shake", "Tremblement", "Mouvement", 1, "vec4 fx(vec2 p){vec2 d=(vec2(noise(vec2(time*14.,1.)),noise(vec2(time*14.,9.)))-.5)*.09*amt*size*2.;return texm((p-.5)*(1.-.05*amt)+.5+d);}"),
    e("zoompulse", "Zoom au rythme", "Mouvement", 1, "vec4 fx(vec2 p){float k=pow(1.-fract(time*2.),2.);return tex((p-.5)/(1.+k*.25*amt*size*2.)+.5);}"),
    e("zoomlens", "Zoom punch", "Mouvement", 1, "vec4 fx(vec2 p){float k=pow(1.-fract(time*1.2),4.)*amt;vec4 s=vec4(0);for(int i=0;i<18;i++)s+=tex(.5+(p-.5)*(1.-k*.35*float(i)/18.));return s/18.;}"),
    e("sway", "Balancement", "Mouvement", 1, "vec4 fx(vec2 p){vec2 q=(p-.5)*vec2(ASP,1);q=rot(sin(time*2.)*.12*amt)*q*(1.-.14*amt);return texm(q/vec2(ASP,1)+.5);}"),
    e("handheld", "Caméra à la main", "Mouvement", 1, "vec4 fx(vec2 p){vec2 d=(vec2(fbm(vec2(time*.8,2.)),fbm(vec2(time*.8,8.)))-.5)*.12*amt;vec2 q=(p-.5)*(1.-.1*amt)*vec2(ASP,1);q=rot((fbm(vec2(time*.5,5.))-.5)*.08*amt)*q;return texm(q/vec2(ASP,1)+.5+d);}"),
    e("scroll", "Défilement", "Mouvement", 1, "vec4 fx(vec2 p){return tex(fract(p+vec2(0,time*.4*amt)));}"),
    e("ghost", "Fantôme", "Mouvement", 1, "vec4 fx(vec2 p){vec4 s=tex(p)*.5;for(int i=1;i<5;i++)s+=tex((p-.5)*(1.-float(i)*.04*amt*(1.+.5*sin(time*3.)))+.5)*.125;return s;}"),
    // Écran partagé
    e("split2v", "2 écrans côte à côte", "Écran partagé", 1, "vec4 fx(vec2 p){return tex(vec2(fract(p.x*2.)*.5+.25,p.y));}"),
    e("split2h", "2 écrans superposés", "Écran partagé", 1, "vec4 fx(vec2 p){return tex(vec2(p.x,fract(p.y*2.)*.5+.25));}"),
    e("split3v", "3 écrans côte à côte", "Écran partagé", 1, "vec4 fx(vec2 p){return tex(vec2(fract(p.x*3.)/3.+1./3.,p.y));}"),
    e("split3h", "3 écrans superposés", "Écran partagé", 1, "vec4 fx(vec2 p){return tex(vec2(p.x,fract(p.y*3.)/3.+1./3.));}"),
    e("split4", "4 écrans", "Écran partagé", 1, "vec4 fx(vec2 p){return tex(fract(p*2.));}"),
    e("split9", "9 écrans", "Écran partagé", 1, "vec4 fx(vec2 p){return tex(fract(p*3.));}"),
    e("frameblur", "Cadre flou", "Écran partagé", 1, "vec4 fx(vec2 p){vec2 q=(p-.5)/(1.-.35*size);if(max(abs(q.x),abs(q.y))<.5)return tex(q+.5);vec4 c=spiral(p,.05);c.rgb*=.7;return c;}"),
    // Cinéma
    e("letterbox", "Bandes cinéma", "Cinéma", 1, "vec4 fx(vec2 p){vec4 c=tex(p);float h=.06+size*.13;float k=step(h*amt,p.y)*step(p.y,1.-h*amt);return vec4(c.rgb*k,max(c.a,1.-k));}"),
    e("vignette", "Vignette", "Cinéma", 1, "vec4 fx(vec2 p){vec4 c=tex(p);c.rgb*=1.-amt*smoothstep(.25,.95-size*.4,length((p-.5)*vec2(1.1,1.)));return c;}"),
    e("grain", "Grain", "Cinéma", 1, "vec4 fx(vec2 p){vec4 c=tex(p);float s=1.+size*2.;c.rgb+=(rnd(floor(p*res/s)+floor(time*24.)*3.)-.5)*.35*amt;return c;}"),
    e("anamorphic", "Traînée anamorphique", "Cinéma", 1, "vec4 fx(vec2 p){vec4 c=tex(p);vec3 s=vec3(0);for(int i=-24;i<=24;i++){vec3 t=tex(p+vec2(float(i)*.012*(.3+size),0)).rgb;s+=t*smoothstep(.75,1.,luma(t))*(1.-abs(float(i))/24.);}return vec4(c.rgb+s/24.*vec3(.4,.65,1.2)*1.6*amt,c.a);}"),
    e("open", "Ouverture des bandes", "Cinéma", 1, "vec4 fx(vec2 p){vec4 c=tex(p);float k=1.-exp(-time*2.5);float b=step(abs(p.y-.5),.5*mix(1.-amt,1.,k));return vec4(c.rgb*b,1);}"),
    e("eyes", "Ouverture des yeux", "Cinéma", 1, "vec4 fx(vec2 p){float k=clamp(time*.8,0.,1.);k=k*k*(3.-2.*k);vec4 c=spiral(p,.03*(1.-k)*amt);float y=abs(p.y-.5);float e=k*.8*(1.-pow(abs(p.x-.5)*1.6,2.));c.rgb*=mix(1.,smoothstep(e,e-.12,y),amt);return c;}"),
    e("chroma", "Aberration chromatique", "Cinéma", 1, "vec4 fx(vec2 p){vec2 d=(p-.5)*length(p-.5)*.08*amt;vec4 c=tex(p);return vec4(tex(p+d).r,c.g,tex(p-d).b,c.a);}"),
    // Ambiance
    e("rain", "Pluie", "Ambiance", 1, "vec4 fx(vec2 p){vec4 c=tex(p);float k=0.;for(int i=0;i<3;i++){float s=40.+float(i)*40.;vec2 q=vec2(p.x*ASP+p.y*.12,p.y)*vec2(s,s*.12);q.y-=time*(9.+float(i)*3.)+rnd1(floor(q.x))*40.;k+=smoothstep(.46,.5,fract(q.x))*smoothstep(.54,.5,fract(q.x))*step(.82,rnd(floor(q)))*smoothstep(0.,1.,fract(q.y))*.5;}c.rgb=mix(c.rgb,c.rgb*vec3(.75,.82,.92),amt*.5)+k*amt;return c;}"),
    e("snow", "Neige", "Ambiance", 1, "vec4 fx(vec2 p){vec4 c=tex(p);float k=0.;for(int i=1;i<6;i++){float s=float(i)*5.;vec2 q=p*vec2(ASP,1)*s+vec2(sin(time*.6+float(i))*.6,-time*(1.6+float(i)*.25));vec2 g=floor(q);vec2 f=fract(q)-.2-.6*vec2(rnd(g+float(i)),rnd(g+3.));k+=smoothstep(.10+size*.08,.0,length(f))*step(.4,rnd(g+9.));}return vec4(c.rgb+k*.9*amt,c.a);}"),
    e("sparkle", "Étincelles", "Ambiance", 1, "vec4 fx(vec2 p){vec4 c=tex(p);vec3 k=vec3(0);for(int i=1;i<4;i++){vec2 q=p*vec2(ASP,1)*(5.+float(i)*4.);vec2 g=floor(q);vec2 f=fract(q)-.2-.6*vec2(rnd(g),rnd(g+4.));float a=pow(max(0.,sin(time*3.+rnd(g+8.)*30.)),8.);float s=.004/(abs(f.x*f.y)*40.+.02+dot(f,f)*2.);k+=s*a*step(.55,rnd(g+2.))*vec3(1.,.9,.65);}return vec4(c.rgb+k*6.*amt,c.a);}"),
    e("fog", "Brouillard", "Ambiance", 1, "vec4 fx(vec2 p){vec4 c=tex(p);float n=fbm(p*vec2(3.,4.)+vec2(time*.25,0));c.rgb=mix(c.rgb,vec3(.86,.88,.9),smoothstep(.25,.85,n)*amt*(.3+.7*p.y));return c;}"),
    e("fire", "Braises", "Ambiance", 1, "vec4 fx(vec2 p){vec4 c=tex(p);float n=fbm(vec2(p.x*5.*ASP,p.y*4.+time*2.));float k=smoothstep(.35,1.1,n*(p.y*1.8-.2));c.rgb+=vec3(1.4,.5,.1)*k*amt*1.5;vec2 q=p*vec2(ASP,1)*14.+vec2(sin(time+p.y*8.)*.5,time*3.);vec2 g=floor(q);c.rgb+=vec3(1.,.55,.15)*smoothstep(.12,0.,length(fract(q)-.5))*step(.93,rnd(g))*amt;return c;}"),
    e("confetti", "Confettis", "Ambiance", 1, "vec4 fx(vec2 p){vec4 c=tex(p);for(int i=1;i<5;i++){float s=4.+float(i)*3.;vec2 q=p*vec2(ASP,1)*s+vec2(sin(time+float(i)*2.)*.4,-time*(1.4+float(i)*.35));vec2 g=floor(q);vec2 f=fract(q)-.5;f=rot(time*3.*(rnd(g)-.5)+rnd(g)*6.)*f;f.y/=.35+.65*abs(cos(time*4.+rnd(g+1.)*6.));if(abs(f.x)<.14&&abs(f.y)<.09&&rnd(g+5.)>.6)c=mix(c,vec4(hsv(vec3(rnd(g+6.),.75,1.)),1),amt);}return c;}"),
    e("hearts", "Cœurs", "Ambiance", 1, "vec4 fx(vec2 p){vec4 c=tex(p);for(int i=1;i<5;i++){float s=3.+float(i)*2.;vec2 q=p*vec2(ASP,1)*s+vec2(sin(time+float(i))*.3,time*(.7+float(i)*.2));vec2 g=floor(q);vec2 f=(fract(q)-.5)*vec2(1,-1)*3.6;f.y+=.1;float h=pow(f.x*f.x+f.y*f.y-.35,3.)-f.x*f.x*f.y*f.y*f.y;if(h<0.&&rnd(g+5.)>.6)c=mix(c,vec4(1.,.25,.4,1),amt*.9);}return c;}"),
    e("stars", "Ciel étoilé", "Ambiance", 1, "vec4 fx(vec2 p){vec4 c=tex(p);vec2 q=p*vec2(ASP,1)*42.;vec2 g=floor(q);float s=smoothstep(.16,0.,length(fract(q)-.5))*step(.94,rnd(g))*(.5+.5*sin(time*3.+rnd(g)*20.));c.rgb+=s*amt*(1.-luma(c.rgb));return c;}"),
    // Artistique
    e("sketch", "Croquis", "Artistique", 1, "vec4 fx(vec2 p){vec2 d=1.3/res;float g=0.;for(int i=0;i<4;i++){float a=float(i)*PI/4.;vec2 v=vec2(cos(a),sin(a))*d;g+=abs(luma(tex(p+v).rgb)-luma(tex(p-v).rgb));}vec4 c=tex(p);float k=1.-smoothstep(.04,.45,g);k*=.93+.07*noise(p*res*.5);return vec4(mix(c.rgb,vec3(k),amt),c.a);}"),
    e("comic", "Bande dessinée", "Artistique", 1, "vec4 fx(vec2 p){vec4 c=tex(p);vec2 d=1.5/res;float g=length(tex(p+vec2(d.x,0)).rgb-tex(p-vec2(d.x,0)).rgb)+length(tex(p+vec2(0,d.y)).rgb-tex(p-vec2(0,d.y)).rgb);vec3 q=floor(c.rgb*5.+.5)/5.;q=mix(vec3(luma(q)),q,1.5);q*=1.-smoothstep(.35,.7,g);return vec4(mix(c.rgb,q,amt),c.a);}"),
    e("oil", "Peinture à l'huile", "Artistique", 1, "vec4 fx(vec2 p){vec3 m[4];vec3 s[4];for(int k=0;k<4;k++){m[k]=vec3(0);s[k]=vec3(0);}const int R=4;vec2 st=(1.+size*2.)/res;for(int j=0;j<=R;j++)for(int i=0;i<=R;i++){vec2 q=vec2(i,j)*st;vec3 a=tex(p+vec2(-q.x,-q.y)).rgb,b=tex(p+vec2(q.x,-q.y)).rgb,c=tex(p+q).rgb,d=tex(p+vec2(-q.x,q.y)).rgb;m[0]+=a;s[0]+=a*a;m[1]+=b;s[1]+=b*b;m[2]+=c;s[2]+=c*c;m[3]+=d;s[3]+=d*d;}float best=1e9;vec3 r=vec3(0);for(int k=0;k<4;k++){m[k]/=25.;s[k]=abs(s[k]/25.-m[k]*m[k]);float v=s[k].r+s[k].g+s[k].b;if(v<best){best=v;r=m[k];}}vec4 c=tex(p);return vec4(mix(c.rgb,r,amt),c.a);}"),
    e("poster", "Affiche", "Artistique", 1, "vec4 fx(vec2 p){vec4 c=tex(p);float n=2.+floor((1.-size)*6.);return vec4(mix(c.rgb,floor(c.rgb*n+.5)/n,amt),c.a);}"),
    e("invert", "Négatif", "Artistique", 1, "vec4 fx(vec2 p){vec4 c=tex(p);return vec4(mix(c.rgb,c.a-c.rgb,amt),c.a);}"),
    e("thermal", "Vision thermique", "Artistique", 1, "vec4 fx(vec2 p){vec4 c=tex(p);float l=luma(c.rgb);vec3 t=hsv(vec3((1.-l)*.7,1.,.4+l*.8));return vec4(mix(c.rgb,t,amt),c.a);}"),
    e("night", "Vision nocturne", "Artistique", 1, "vec4 fx(vec2 p){vec4 c=tex(p);float l=pow(luma(c.rgb),.7)+(rnd(p*res+time)-.5)*.2;vec3 n=vec3(.15,1.,.3)*l*(1.-pow(length(p-.5)*1.3,3.));return vec4(mix(c.rgb,n,amt),c.a);}"),
    e("duotone", "Deux tons", "Artistique", 1, "vec4 fx(vec2 p){vec4 c=tex(p);float l=smoothstep(.05,.9,luma(c.rgb));return vec4(mix(c.rgb,mix(vec3(.13,.05,.35),vec3(1.,.72,.35),l),amt),c.a);}"),
    e("solarize", "Solarisation", "Artistique", 1, "vec4 fx(vec2 p){vec4 c=tex(p);vec3 s=abs(c.rgb-.5)*2.;return vec4(mix(c.rgb,1.-s,amt),c.a);}"),
    e("rainbow", "Arc-en-ciel", "Artistique", 1, "vec4 fx(vec2 p){vec4 c=tex(p);vec3 r=hsv(vec3(fract(p.x+p.y*.5+time*.2),.8,1.));return vec4(mix(c.rgb,1.-(1.-c.rgb)*(1.-r*.6),amt),c.a);}"),
];
pub fn fx(id: &str) -> Option<&'static FxDef> { FX.iter().find(|f| f.id == id) }
pub fn fx_label(id: &str) -> &str { fx(id).map_or("Effet", |f| f.label) }

/// Filtres : préréglages de couleur (identifiant, nom, catégorie, réglages).
pub static FILTERS: &[(&str, &str, &str, &str)] = &[
    ("clair", "Clair", "Naturel", "bright=.06 contrast=.06 vib=.15 shad=.12"),
    ("net", "Net", "Naturel", "clarity=.35 contrast=.1 sharp=.4"),
    ("doux", "Doux", "Naturel", "contrast=-.14 fade=.1 bright=.04 skin=.3"),
    ("peau", "Peau lumineuse", "Portrait", "skin=.55 bright=.06 temp=.05 shad=.1"),
    ("porcelaine", "Porcelaine", "Portrait", "skin=.6 bright=.1 sat=-.12 temp=-.05"),
    ("miel", "Miel", "Portrait", "temp=.22 skin=.35 sat=.06 bright=.03"),
    ("bronze", "Bronze", "Portrait", "temp=.26 contrast=.12 sat=.1 s1=.2"),
    ("rosee", "Rosée", "Portrait", "tint=.12 bright=.06 skin=.4 sat=-.05"),
    ("cine_teal", "Bleu-orangé", "Cinéma", "lift_r=-.05 lift_b=.07 gain_r=.07 gain_b=-.06 contrast=.14 sat=.05"),
    ("cine_froid", "Polar", "Cinéma", "temp=-.3 sat=-.22 contrast=.16 black=-.08"),
    ("cine_chaud", "Désert", "Cinéma", "temp=.32 sat=-.08 contrast=.12 lift_r=.03"),
    ("cine_vert", "Matrice", "Cinéma", "tint=-.32 contrast=.18 sat=-.18 lift_g=.04"),
    ("thriller", "Thriller", "Cinéma", "temp=-.18 tint=-.08 contrast=.24 sat=-.3 expo=-.08"),
    ("blockbuster", "Superproduction", "Cinéma", "contrast=.24 clarity=.3 gain_r=.06 lift_b=.06 vib=.2"),
    ("wes", "Pastel ciné", "Cinéma", "temp=.14 tint=.08 contrast=-.1 sat=.12 fade=.12"),
    ("noirfilm", "Film noir", "Noir et blanc", "sat=-1 contrast=.38 vign=.4 grain=.15"),
    ("nb", "Noir et blanc", "Noir et blanc", "sat=-1 contrast=.08"),
    ("nb_doux", "Gris perle", "Noir et blanc", "sat=-1 contrast=-.15 fade=.15 bright=.05"),
    ("nb_fort", "Encre", "Noir et blanc", "sat=-1 contrast=.5 black=-.15"),
    ("sepia", "Sépia", "Rétro", "sat=-1 gain_r=.12 gain_b=-.16 lift_r=.05 fade=.1"),
    ("retro70", "Années 70", "Rétro", "temp=.28 fade=.25 contrast=-.1 sat=-.1 grain=.12"),
    ("retro80", "Années 80", "Rétro", "tint=.2 sat=.22 contrast=.1 lift_b=.06"),
    ("retro90", "Années 90", "Rétro", "temp=-.08 fade=.18 sat=-.12 grain=.1 lift_g=.02"),
    ("polaroid", "Instantané", "Rétro", "fade=.3 temp=.12 contrast=-.05 lift_b=.05 gain_b=-.05 vign=.15"),
    ("kodak", "Pellicule dorée", "Rétro", "temp=.16 contrast=.1 fade=.08 s2=.2 sat=.08 grain=.08"),
    ("fuji", "Pellicule verte", "Rétro", "tint=-.1 temp=-.04 contrast=.06 fade=.1 s3=.2 grain=.08"),
    ("delave", "Délavé", "Rétro", "fade=.35 sat=-.3 contrast=-.1"),
    ("vintage", "Vintage", "Rétro", "temp=.2 fade=.22 sat=-.2 vign=.3 grain=.12"),
    ("vif", "Vif", "Couleur", "vib=.5 contrast=.12 sat=.12"),
    ("pop", "Pop", "Couleur", "sat=.45 contrast=.16 bright=.03"),
    ("neon", "Nuit néon", "Couleur", "lift_b=.12 tint=.24 sat=.3 contrast=.2 expo=-.06"),
    ("violet", "Violet", "Couleur", "tint=.34 lift_b=.1 temp=-.1"),
    ("aqua", "Lagon", "Couleur", "temp=-.24 tint=-.12 vib=.3 bright=.04"),
    ("corail", "Corail", "Couleur", "temp=.2 tint=.16 vib=.2"),
    ("menthe", "Menthe", "Couleur", "tint=-.22 temp=-.1 fade=.1 bright=.05"),
    ("soleil", "Coucher de soleil", "Paysage", "temp=.42 tint=.1 vib=.25 contrast=.06"),
    ("foret", "Forêt", "Paysage", "s3=.4 l3=-.12 temp=.05 contrast=.1"),
    ("ocean", "Océan", "Paysage", "s4=.35 s5=.35 temp=-.12 contrast=.08"),
    ("montagne", "Montagne", "Paysage", "clarity=.45 temp=-.1 high=-.25 shad=.2 vib=.2"),
    ("ville", "Ville de nuit", "Paysage", "contrast=.2 temp=-.16 s1=.3 black=-.1 clarity=.2"),
    ("savane", "Savane", "Paysage", "temp=.3 s2=.25 s3=-.25 contrast=.1"),
    ("gourmand", "Gourmand", "Cuisine", "temp=.14 sat=.18 s0=.15 s1=.2 clarity=.2 bright=.04"),
    ("frais", "Frais", "Cuisine", "temp=-.06 vib=.35 bright=.08 s3=.2"),
    ("cafe", "Café", "Cuisine", "temp=.24 sat=-.16 contrast=.12 fade=.1"),
    ("hdr", "HDR", "Style", "high=-.5 shad=.5 clarity=.5 vib=.25"),
    ("contraste", "Fort contraste", "Style", "contrast=.45 clarity=.2"),
    ("sombre", "Sombre", "Style", "expo=-.3 contrast=.15 sat=-.1 vign=.3"),
    ("lumineux", "Très lumineux", "Style", "expo=.25 high=-.1 shad=.15 fade=.05"),
];
pub fn filter(id: &str) -> Option<&'static (&'static str, &'static str, &'static str, &'static str)> { FILTERS.iter().find(|f| f.0 == id) }
pub fn filter_label(id: &str) -> &str { filter(id).map_or("Filtre", |f| f.1) }
pub fn filter_val(id: &str, key: &str) -> f32 {
    let Some(f) = filter(id) else { return 0.0 };
    f.3.split(' ').find_map(|kv| { let (k, v) = kv.split_once('=')?; if k == key { v.parse().ok() } else { None } }).unwrap_or(0.0)
}

/// État d'une animation à un instant donné.
#[derive(Clone, Copy, Debug)]
pub struct Anim { pub dx: f32, pub dy: f32, pub sx: f32, pub sy: f32, pub rot: f32, pub a: f32, pub blur: f32, pub tilt_x: f32, pub tilt_y: f32,
    /// Balayage : direction 0 aucune, 1 gauche→droite, 2 droite→gauche, 3 haut→bas, 4 bas→haut, 5 cercle.
    pub wipe: i32, pub wv: f32,
    /// Part des lettres visibles (machine à écrire).
    pub chars: f32, pub rgb: f32 }
impl Default for Anim {
    fn default() -> Self { Anim { dx: 0.0, dy: 0.0, sx: 1.0, sy: 1.0, rot: 0.0, a: 1.0, blur: 0.0, tilt_x: 0.0, tilt_y: 0.0, wipe: 0, wv: 1.0, chars: 1.0, rgb: 0.0 } }
}
impl Anim {
    pub fn mix(self, b: Anim) -> Anim {
        Anim { dx: self.dx + b.dx, dy: self.dy + b.dy, sx: self.sx * b.sx, sy: self.sy * b.sy, rot: self.rot + b.rot, a: self.a * b.a, blur: self.blur.max(b.blur),
            tilt_x: self.tilt_x + b.tilt_x, tilt_y: self.tilt_y + b.tilt_y, wipe: if self.wipe != 0 { self.wipe } else { b.wipe },
            wv: self.wv.min(b.wv), chars: self.chars.min(b.chars), rgb: self.rgb.max(b.rgb) }
    }
}
/// Entrées ; les sorties sont les mêmes jouées à l'envers.
pub static ANIM_IN: &[(&str, &str)] = &[
    ("fade", "Fondu"), ("up", "Glisser vers le haut"), ("down", "Glisser vers le bas"), ("left", "Glisser vers la gauche"), ("right", "Glisser vers la droite"),
    ("zoomin", "Zoom avant"), ("zoomout", "Zoom arrière"), ("pop", "Apparition élastique"), ("bounce", "Rebond"), ("spin", "Rotation"), ("spinzoom", "Rotation et zoom"),
    ("flipx", "Retournement horizontal"), ("flipy", "Retournement vertical"), ("swing", "Balancier"), ("drop", "Chute"), ("blur", "Flou"), ("blurzoom", "Flou et zoom"),
    ("wiper", "Balayage vers la droite"), ("wipel", "Balayage vers la gauche"), ("wiped", "Balayage vers le bas"), ("wipeu", "Balayage vers le haut"), ("iris", "Cercle"),
    ("stretchx", "Étirement horizontal"), ("stretchy", "Étirement vertical"), ("shake", "Secousse"), ("flash", "Clignotement"), ("glitch", "Glitch"),
    ("type", "Machine à écrire (texte)"), ("typeup", "Lettres montantes (texte)"), ("whip", "Fouet"), ("roll", "Roulade"),
];
pub static ANIM_LOOP: &[(&str, &str)] = &[
    ("pulse", "Pulsation"), ("heart", "Battement de cœur"), ("float", "Flottement"), ("sway", "Balancement"), ("rotate", "Rotation continue"), ("shake", "Tremblement"),
    ("blink", "Clignotement"), ("wobble", "Gélatine"), ("jump", "Sauts"), ("swing3d", "Pivot 3D"), ("zoomslow", "Zoom lent avant"), ("zoomslowout", "Zoom lent arrière"),
    ("panl", "Travelling gauche"), ("panr", "Travelling droite"), ("orbit", "Orbite"), ("rgb", "Vibration RVB"),
];
pub fn anim_label(id: &str) -> &str { ANIM_IN.iter().chain(ANIM_LOOP).find(|a| a.0 == id).map_or("Aucune", |a| a.1) }

/// `x` va de 0 (hors champ) à 1 (en place).
pub fn anim_in(id: &str, x: f32) -> Anim {
    use crate::model::Ease;
    let x = x.clamp(0.0, 1.0);
    let o = Ease::Out.f(x);
    let r = 1.0 - o;
    let f = (x * 2.5).min(1.0);
    let mut n = Anim::default();
    match id {
        "fade" => n.a = x,
        "up" => { n.dy = r * 0.6; n.a = f }
        "down" => { n.dy = -r * 0.6; n.a = f }
        "left" => { n.dx = r * 0.8; n.a = f }
        "right" => { n.dx = -r * 0.8; n.a = f }
        "zoomin" => { n.sx = 0.4 + 0.6 * o; n.sy = n.sx; n.a = f }
        "zoomout" => { n.sx = 1.0 + r * 0.8; n.sy = n.sx; n.a = f }
        "pop" => { let b = Ease::Back.f(x).max(0.0); n.sx = b; n.sy = b; n.a = (x * 6.0).min(1.0) }
        "bounce" => { n.dy = -(1.0 - Ease::Bounce.f(x)) * 0.8; n.a = (x * 5.0).min(1.0) }
        "spin" => { n.rot = -r * 180.0; n.a = f }
        "spinzoom" => { n.rot = -r * 360.0; n.sx = o.max(0.01); n.sy = n.sx; n.a = f }
        "flipx" => { n.tilt_y = r * 1.5; n.a = f }
        "flipy" => { n.tilt_x = r * 1.5; n.a = f }
        "swing" => { n.rot = (x * 9.0).cos() * r * 30.0; n.a = f }
        "drop" => { n.dy = -r * 1.2; n.sx = 1.0 + r * 0.3; n.sy = n.sx; n.a = f }
        "blur" => { n.blur = r; n.a = f }
        "blurzoom" => { n.blur = r; n.sx = 1.0 + r * 0.5; n.sy = n.sx; n.a = f }
        "wiper" => { n.wipe = 1; n.wv = o }
        "wipel" => { n.wipe = 2; n.wv = o }
        "wiped" => { n.wipe = 3; n.wv = o }
        "wipeu" => { n.wipe = 4; n.wv = o }
        "iris" => { n.wipe = 5; n.wv = o }
        "stretchx" => { n.sx = o.max(0.01); n.a = f }
        "stretchy" => { n.sy = o.max(0.01); n.a = f }
        "shake" => { n.dx = (x * 60.0).sin() * r * 0.08; n.dy = (x * 47.0).cos() * r * 0.06; n.a = f }
        "flash" => n.a = if x >= 1.0 || (x * 8.0) as i32 % 2 == 1 { 1.0 } else { 0.0 },
        "glitch" => { n.dx = if x < 1.0 { ((x * 14.0).floor() * 12.9).sin() * r * 0.15 } else { 0.0 }; n.rgb = r; n.a = f }
        "type" => n.chars = x,
        "typeup" => { n.chars = x; n.dy = r * 0.08 }
        "whip" => { n.dx = -r * 1.6; n.blur = r * 0.6; n.rot = r * 12.0 }
        "roll" => { n.dx = -r; n.rot = -r * 270.0; n.a = f }
        _ => {}
    }
    n
}
/// `c` : cycles écoulés, `u` : avancement 0..1 dans le clip.
pub fn anim_loop(id: &str, c: f32, u: f32) -> Anim {
    let w = c * std::f32::consts::TAU;
    let f = c.fract();
    let mut n = Anim::default();
    match id {
        "pulse" => { n.sx = 1.0 + 0.08 * w.sin(); n.sy = n.sx }
        "heart" => { let b = (-((f - 0.12) * 14.0).powi(2)).exp() + 0.7 * (-((f - 0.38) * 14.0).powi(2)).exp(); n.sx = 1.0 + 0.16 * b; n.sy = n.sx }
        "float" => { n.dy = 0.03 * w.sin(); n.dx = 0.015 * (w * 0.5).cos() }
        "sway" => n.rot = 6.0 * w.sin(),
        "rotate" => n.rot = f * 360.0,
        "shake" => { n.dx = 0.012 * (w * 9.0).sin(); n.dy = 0.012 * (w * 11.0).cos(); n.rot = 1.2 * (w * 7.0).sin() }
        "blink" => n.a = if f < 0.5 { 1.0 } else { 0.0 },
        "wobble" => { n.sx = 1.0 + 0.07 * w.sin(); n.sy = 1.0 - 0.07 * w.sin() }
        "jump" => { let j = (f * std::f32::consts::PI).sin(); n.dy = -0.12 * j; n.sy = 1.0 + 0.05 * j }
        "swing3d" => n.tilt_y = 0.6 * w.sin(),
        "zoomslow" => { n.sx = 1.0 + 0.2 * u; n.sy = n.sx }
        "zoomslowout" => { n.sx = 1.2 - 0.2 * u; n.sy = n.sx }
        "panl" => { n.sx = 1.2; n.sy = 1.2; n.dx = 0.09 - 0.18 * u }
        "panr" => { n.sx = 1.2; n.sy = 1.2; n.dx = -0.09 + 0.18 * u }
        "orbit" => { n.dx = 0.05 * w.cos(); n.dy = 0.05 * w.sin() }
        "rgb" => n.rgb = (0.5 + 0.5 * (w * 3.0).sin()) * 0.7,
        _ => {}
    }
    n
}

pub static BLENDS: &[(&str, &str)] = &[
    ("normal", "Normal"), ("darken", "Assombrir"), ("multiply", "Produit"), ("burn", "Densité couleur +"), ("lighten", "Éclaircir"), ("screen", "Superposition"),
    ("dodge", "Densité couleur -"), ("add", "Ajouter"), ("overlay", "Incrustation"), ("soft", "Lumière tamisée"), ("hard", "Lumière crue"),
    ("diff", "Différence"), ("exclude", "Exclusion"), ("sub", "Soustraire"), ("hue", "Teinte"), ("sat", "Saturation"), ("color", "Couleur"), ("lum", "Luminosité"),
];
pub static MASKS: &[(&str, &str)] = &[("", "Aucun"), ("split", "Ligne"), ("mirror", "Miroir"), ("circle", "Cercle"), ("rect", "Rectangle"), ("heart", "Cœur"), ("star", "Étoile")];
pub static CURVES: &[(&str, &str, &[[f32; 2]])] = &[
    ("montage", "Montage", &[[0.0, 0.8], [0.2, 3.5], [0.4, 0.6], [0.6, 0.6], [0.8, 3.5], [1.0, 0.8]]),
    ("hero", "Héros", &[[0.0, 1.0], [0.3, 3.0], [0.42, 0.35], [0.62, 0.35], [0.74, 3.0], [1.0, 1.0]]),
    ("bullet", "Balle", &[[0.0, 5.0], [0.35, 5.0], [0.45, 0.4], [0.6, 0.4], [0.7, 5.0], [1.0, 5.0]]),
    ("jump", "Coupe rapide", &[[0.0, 1.0], [0.42, 1.0], [0.5, 6.0], [0.58, 1.0], [1.0, 1.0]]),
    ("flashin", "Démarrage éclair", &[[0.0, 6.0], [0.4, 1.4], [1.0, 1.0]]),
    ("flashout", "Fin éclair", &[[0.0, 1.0], [0.6, 1.4], [1.0, 6.0]]),
];
/// Voix : (id, nom, filtre ffmpeg avec {a} = intensité 0..1).
pub static VOICES: &[(&str, &str, &str)] = &[
    ("deep", "Grave", "rubberband=pitch=0.76"), ("chip", "Écureuil", "rubberband=pitch=1.6"), ("woman", "Plus aiguë", "rubberband=pitch=1.22"),
    ("giant", "Géant", "rubberband=pitch=0.6,bass=g=6"), ("robot", "Robot", "afftfilt=real='hypot(re,im)*sin(0)':imag='hypot(re,im)*cos(0)':win_size=512:overlap=0.75"),
    ("whisper", "Chuchotement", "afftfilt=real='hypot(re,im)*cos((random(0)*2-1)*2*3.14)':imag='hypot(re,im)*sin((random(1)*2-1)*2*3.14)':win_size=128:overlap=0.8"),
    ("phone", "Téléphone", "highpass=f=400,lowpass=f=3200,acrusher=bits=10:mix={a}:mode=log"), ("radio", "Vieille radio", "highpass=f=300,lowpass=f=4000,acrusher=bits=7:mix={a}:mode=log:samples=2"),
    ("mega", "Mégaphone", "highpass=f=600,lowpass=f=4500,volume=12dB,alimiter=limit=0.5,volume=5dB"), ("echo", "Écho", "aecho=0.8:0.85:320|640:{a}|0.3"),
    ("hall", "Grande salle", "aecho=0.8:0.8:37|59|83|127|181:{a}|0.5|0.42|0.34|0.25"), ("bath", "Salle de bain", "aecho=0.8:0.8:19|31|43:{a}|0.45|0.35"),
    ("cave", "Grotte", "aecho=0.8:0.9:90|180|290|430:{a}|0.55|0.45|0.35"), ("water", "Sous l'eau", "lowpass=f=600,vibrato=f=5:d=0.4"),
    ("vibrato", "Vibrato", "vibrato=f=7:d={a}"), ("tremolo", "Trémolo", "tremolo=f=6:d={a}"), ("chorus", "Chœur", "chorus=0.6:0.9:50|60|40:0.4|0.32|0.3:0.25|0.4|0.3:2|2.3|1.3"),
    ("flanger", "Flanger", "flanger=delay=5:depth=6:regen=40"), ("lofi", "Lo-fi", "lowpass=f=3800,acrusher=bits=8:mix={a}:mode=log:samples=3"), ("bass", "Basses fortes", "bass=g=12"),
    ("8d", "Son tournant", "apulsator=hz=0.12"),
];
pub static CHANNELS: &[(&str, &str, &str)] = &[("", "Stéréo", ""), ("mono", "Mono", "pan=stereo|c0=.5*c0+.5*c1|c1=.5*c0+.5*c1"), ("left", "Gauche partout", "pan=stereo|c0=c0|c1=c0"),
    ("right", "Droite partout", "pan=stereo|c0=c1|c1=c1"), ("swap", "Inverser les côtés", "pan=stereo|c0=c1|c1=c0")];

/// Styles de texte : (id, nom, réglages numériques, réglages texte).
pub static TEXT_STYLES: &[(&str, &str, &str, &str)] = &[
    ("simple", "Simple", "", ""),
    ("contour", "Contour noir", "stroke=.35", "stroke_color=#000000"),
    ("jaune", "Jaune contour", "stroke=.4", "color=#ffd60a stroke_color=#000000"),
    ("boite", "Boîte noire", "bg=.85 bg_pad=.45", "bg_color=#000000"),
    ("boite_blanche", "Boîte blanche", "bg=1 bg_pad=.45", "bg_color=#ffffff color=#111111"),
    ("boite_jaune", "Boîte jaune", "bg=1 bg_round=.1", "bg_color=#ffd60a color=#111111"),
    ("pilule", "Pilule", "bg=1 bg_round=1 bg_pad=.6", "bg_color=#e5383b color=#ffffff"),
    ("ombre", "Ombre portée", "tshadow=.8 tsh_dist=.35 tsh_blur=.4", ""),
    ("ombre_dure", "Ombre dure", "tshadow=1 tsh_dist=.4 tsh_blur=0", "shadow_color=#e5383b"),
    ("neon", "Néon rose", "glow=.9", "color=#ffd9ec glow_color=#ff2e88"),
    ("neon_bleu", "Néon bleu", "glow=.9", "color=#dff6ff glow_color=#00a6fb"),
    ("neon_vert", "Néon vert", "glow=.9", "color=#e9ffe6 glow_color=#3bff5f"),
    ("creux", "Contour blanc", "stroke=.3", "color=#111111 stroke_color=#ffffff"),
    ("rouge", "Rouge choc", "stroke=.45", "color=#ff2e2e stroke_color=#ffffff"),
    ("pop", "Pop", "stroke=.5 tshadow=1 tsh_dist=.45 tsh_blur=0", "color=#ffffff stroke_color=#111111 shadow_color=#ff8fab"),
    ("titre", "Grand titre", "size=13 caps=1 ls=.04", "font=Bahnschrift"),
    ("elegant", "Élégant", "size=9 bold=0", "font=Georgia"),
    ("manuscrit", "Manuscrit", "size=10 bold=0", "font=Segoe_Script"),
    ("machine", "Machine", "bold=0 size=6", "font=Consolas"),
    ("impact", "Mème", "size=10 caps=1 stroke=.4", "font=Impact stroke_color=#000000"),
];
/// Modèles de texte animés : (nom, texte, style, entrée, sortie, boucle, réglages).
pub static TEXT_TEMPLATES: &[(&str, &str, &str, &str, &str, &str, &str)] = &[
    ("Titre qui claque", "TITRE", "titre", "pop", "zoomout", "", ""),
    ("Bandeau de nom", "Prénom Nom\nFonction", "boite", "right", "left", "", "x=-.5 y=-.65 size=5"),
    ("Accroche", "Regarde ça", "jaune", "bounce", "fade", "", "y=.5 size=10"),
    ("Chapitre", "Chapitre 1", "elegant", "blur", "blur", "", ""),
    ("Néon qui clignote", "OUVERT", "neon", "flash", "fade", "pulse", "size=12"),
    ("Citation", "« Votre citation »", "elegant", "typeup", "fade", "", "size=7"),
    ("Machine à écrire", "Il était une fois…", "machine", "type", "fade", "", ""),
    ("Abonne-toi", "Abonne-toi", "pilule", "pop", "pop", "heart", "y=-.6 size=6"),
    ("Prix", "5 000 FCFA", "boite_jaune", "spinzoom", "zoomout", "pulse", "size=11"),
    ("Fin", "Merci d'avoir regardé", "simple", "fade", "fade", "", "size=8"),
];
/// Styles de sous-titres : (nom, style de texte, couleur du mot actif, réglages).
pub static CAPTION_STYLES: &[(&str, &str, &str, &str)] = &[
    ("Classique", "ombre", "", "y=-.75 size=5"), ("Mot en jaune", "contour", "#ffd60a", "y=-.45 size=7 caps=1"), ("Mot en vert", "contour", "#4cff6a", "y=-.45 size=7"),
    ("Boîte", "boite", "", "y=-.75 size=5"), ("Mot en rouge", "boite_blanche", "#e5383b", "y=-.55 size=6"), ("Mot en rose", "neon", "#ff2e88", "y=-.45 size=7"),
];
pub static STICKERS: &[(&str, &str)] = &[
    ("Visages", "😀 😂 🤣 😍 🥰 😎 🤩 😜 🤔 😱 😭 😡 🥶 🤯 😴 🥳 😇 🤓 😏 🙄 😬 🤗 🤫 😳 🥺 😈 💀 👻 🤖 🤡"),
    ("Gestes", "👍 👎 👏 🙌 🙏 💪 👉 👈 👆 👇 ✌ 🤞 🤝 👌 🤙 👋 ✊ 👀 🧠 🫶"),
    ("Cœurs", "❤ 🧡 💛 💚 💙 💜 🖤 🤍 💔 💕 💖 💘 💯 💥 💫 ✨ ⭐ 🌟 🔥 ⚡"),
    ("Objets", "🎬 🎥 📷 🎤 🎧 🎵 📱 💻 📈 📉 💰 💵 💳 🛒 🎁 🏆 🥇 🎯 🚀 ✈ 🚗 🏠 ⏰ 📌 🔔 🔒 🔑 💡 📚 ✏"),
    ("Nature", "🌍 ☀ 🌙 ⛅ 🌧 ❄ 🌈 🌊 🌴 🌹 🌸 🍀 🐶 🐱 🦁 🐘 🦋 🐝 🦅 🐍"),
    ("Nourriture", "🍕 🍔 🍟 🍗 🍚 🥘 🍉 🍌 🥭 🍍 🍓 🍎 🍰 🍩 ☕ 🥤 🍺 🍾 🧃 🍽"),
    ("Symboles", "✅ ❌ ❓ ❗ ⚠ 🚫 ➡ ⬅ ⬆ ⬇ 🔄 ▶ ⏸ ⏹ 🔴 🟢 🔵 🟡 ⬛ ⬜ 🆕 🆓 🔝 🆗"),
    ("Drapeaux", "🇧🇯 🇹🇬 🇳🇬 🇬🇭 🇨🇮 🇸🇳 🇲🇱 🇧🇫 🇳🇪 🇬🇳 🇬🇼 🇬🇲 🇸🇱 🇱🇷 🇨🇲 🇬🇦 🇨🇬 🇨🇩 🇹🇩 🇨🇫 🇷🇼 🇪🇹 🇹🇿 🇲🇬 🇲🇺 🇸🇴 🇿🇦 🇲🇦 🇩🇿 🇹🇳 🇱🇾 🇸🇩 🇧🇼 🇫🇷 🇧🇪 🇩🇪 🇮🇹 🇪🇸 🇳🇱 🇱🇺 🇦🇹 🇨🇭 🇮🇪 🇵🇱 🇺🇦 🇷🇴 🇧🇬 🇭🇺 🇪🇪 🇱🇹 🇱🇻 🇷🇺 🇨🇿 🇸🇪 🇩🇰 🇫🇮 🇳🇴 🇮🇸 🇬🇷 🇬🇧 🇪🇺 🇺🇸 🇨🇦 🇧🇷 🇦🇷 🇨🇴 🇵🇪 🇨🇱 🇨🇺 🇯🇲 🇭🇹 🇵🇦 🇯🇵 🇨🇳 🇻🇳 🇮🇳 🇮🇩 🇹🇭 🇧🇩 🇹🇷 🇵🇰 🇦🇪 🇵🇸 🇰🇼 🇮🇱"),
];

/// Nom lisible et catégorie d'une transition tirés de ses étiquettes.
pub fn trans_info(i: usize) -> (String, &'static str) {
    let (id, src) = TRANSITIONS[i];
    let mut n = String::new();
    let mut prev = false;
    for c in id.chars() {
        if c == '_' || c == '-' { n.push(' '); prev = false; continue; }
        if c.is_uppercase() && prev { n.push(' '); n.extend(c.to_lowercase()); } else { n.push(c); }
        prev = c.is_lowercase();
    }
    let mut ch = n.chars();
    let n = ch.next().map(|c| c.to_uppercase().collect::<String>() + ch.as_str()).unwrap_or_default();
    let tags = src.lines().take(12).find(|l| l.contains("Tags")).unwrap_or("").to_lowercase();
    let key = format!("{tags} {}", id.to_lowercase());
    let has = |w: &[&str]| w.iter().any(|w| key.contains(w));
    let cat = if has(&["3d", "cube", "flip", "page", "fold"]) { "3D" }
        else if has(&["glitch", "retro", "game", "pixel", "tv", "crt"]) { "Rétro et glitch" }
        else if has(&["liquid", "water", "wave", "distort", "ripple", "morph", "warp"]) { "Déformation" }
        else if has(&["light", "glow", "burn", "flash", "fire"]) { "Lumière" }
        else if has(&["zoom", "rotate", "spin", "motion"]) { "Mouvement" }
        else if has(&["slide", "push", "split"]) { "Glissement" }
        else if has(&["wipe", "reveal", "directional", "circle", "radial", "shape"]) { "Balayage" }
        else if has(&["grid", "tiles", "squares", "stripes", "geometric", "pattern", "hex"]) { "Formes" }
        else if has(&["fade", "blend", "dissolve", "color", "blur"]) { "Fondu" }
        else { "Autres" };
    (n, cat)
}
pub static TRANS_CATS: &[&str] = &["Fondu", "Balayage", "Glissement", "Mouvement", "3D", "Lumière", "Déformation", "Formes", "Rétro et glitch", "Autres"];
pub fn trans(id: &str) -> Option<usize> { TRANSITIONS.iter().position(|t| t.0.eq_ignore_ascii_case(id)) }

/// Source GLSL complète d'une transition (330 core).
pub fn trans_src(i: usize) -> String {
    let mut s = String::from("#version 330 core\n#define texture2D texture\nin vec2 uv_; out vec4 o_;\nuniform sampler2D A_, B_; uniform float progress, ratio;\nvec4 getFromColor(vec2 p){return texture(A_,vec2(p.x,1.-p.y));}\nvec4 getToColor(vec2 p){return texture(B_,vec2(p.x,1.-p.y));}\n");
    for l in TRANSITIONS[i].1.lines() {
        let t = l.trim_start();
        if t.starts_with("#version") || t.starts_with("precision ") { continue; }
        if t.starts_with("uniform") && let Some((d, c)) = t.split_once(';') {
            let name = d.split_whitespace().nth(2).unwrap_or("");
            if matches!(name, "progress" | "ratio") { continue; }
            if let Some(q) = c.find('=') && !d.contains('=') && let v = c[q + 1..].trim() && !v.is_empty() {
                // coupe après la valeur : parenthèses équilibrées, sinon premier blanc
                let mut depth = 0;
                let mut end = v.len();
                for (i, ch) in v.char_indices() {
                    match ch { '(' => depth += 1, ')' => { depth -= 1; if depth == 0 { end = i + 1; break; } }
                        ';' | '*' | '/' => { end = i; break; }
                        ' ' | '\t' if depth == 0 && !v[i..].trim_start().starts_with('(') => { end = i; break; }
                        _ => {} }
                }
                s += &format!("{} = {};\n", d, &v[..end]);
                continue;
            }
        }
        s += l; s.push('\n');
    }
    s += "\nvoid main(){o_=transition(vec2(uv_.x,1.-uv_.y));}\n";
    s
}
