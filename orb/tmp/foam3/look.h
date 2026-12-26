static float probit(float q){q=cl(q,1e-6f,.5f);float t=sqrtf(-2*logf(q));return -(t-(2.515517f+t*(.802853f+t*.010328f))/(1+t*(1.432788f+t*(.189269f+t*.001308f))));}
static float ig(float r){return r<.5f?probit(r):-probit(1-r);}
static float look(float r,float bub,float wa,float g,float h,float c,float lace,float age,float fp,float*webo){float fresh=expf(-age/1.5f),cover=c*mx(1,.55f,sm(1,6,age));
 float sp=sm(.08f,.5f,fp),sw=sm(.03f,.15f,fp);
 float soft=.15f+.15f*(1-fresh),cut=1-.85f*cover+soft*(1-sm(0,.2f,cover)),den=mx(.55f,1,sm(cut,cut+.4f,r));
 float mass=sm(cut-soft,cut+soft,r)*mx(1,bub,.7f*(1-fresh));mass*=mx(den,1,.4f*fresh);mass=mx(mass,cover*mx(.9f,.7f,1-fresh),sp);
 float film=cl(lace-.8f*cover,0,1),web=0;if(film>0){web=sm(1-1.1f*film,1.15f-film,fmaxf(wa,.6f*g))*sm(.35f,.65f,h+.6f*film-.2f);web=mx(web,film*.45f,sw)*.6f;}
 *webo=web;return 1-(1-mass)*(1-web);}
static float pick(float r,float s){return sm(r-.08f,r+.08f,mx(-.08f,1.08f,s));}
