s=open('m.c').read()
s=s.replace('static float wall(','''static float lace(float x,float y,int p,u s,float w){float px=x*p,py=y*p;int ix=floorf(px),iy=floorf(py);float fx=px-ix,fy=py-iy,d1=9,d2=9,d3=9;
 for(int j=-1;j<=1;j++)for(int i=-1;i<=1;i++){u h=hc(wr(ix+i,p),wr(iy+j,p),s),k=pcg(h^0x2545f491u);float dx=i+.05f+.9f*un(h)-fx,dy=j+.05f+.9f*un(k)-fy,d=sqrtf(dx*dx+dy*dy);
  if(d<d1){d3=d2;d2=d1;d1=d;}else if(d<d2){d3=d2;d2=d;}else if(d<d3)d3=d;}
 float r=1/(1/fmaxf(d2-d1,1e-4f)+1/fmaxf(d3-d1,1e-4f));return 1-sm(0,w,r);}
static float look2(float r,float bub,float wa,float g,float h,float c,float lace,float age,float*webo){float fresh=expf(-age/1.5f),cover=c*mx(1,.55f,sm(1,6,age));
 float soft=mx(.1f,.15f,fresh),cut=1-.85f*cover+soft*(1-sm(0,.2f,cover));
 float eaten=r+KM-(KE*(1-bub))*(1-.8f*fresh);float den=mx(.55f,1,sm(cut,cut+.4f,r));
 float mass=sm(cut-soft,cut+soft,eaten)*mx(1,bub,.55f*(1-fresh));mass*=mx(den,1,.4f*fresh);
 float film=cl(lace-.8f*cover,0,1),web=0;if(film>0){web=sm(1-1.1f*film,1.15f-film,fmaxf(wa,.6f*g))*sm(.35f,.65f,h+.6f*film-.2f)*.6f;}
 *webo=web;return 1-(1-mass)*(1-web);}
static float wall(''')
s=s.replace('#include <string.h>','#include <string.h>\n#define KE .5f\n#define KM .1f')
s=s.replace('''o[2]=wall(ux,uy,31,41,.22f);o[3]=wall(ux,uy,79,43,.25f);''','''float vary=fbm(x2+.5f,y2,7,3,83);
  o[2]=lace(ux,uy,23,41,.2f+.25f*vary);o[3]=lace(ux,uy,61,43,.3f);''')
s=s.replace('float a=look(o[0],o[1],o[2],o[3],o[4],set[c][0],set[c][1],set[c][2],.004f,&e);unsigned','float a=v?look2(o[0],o[1],o[2],o[3],o[4],set[c][0],set[c][1],set[c][2],&e):look(o[0],o[1],o[2],o[3],o[4],set[c][0],set[c][1],set[c][2],.004f,&e);unsigned')
s=s.replace('m+=look(o[0],o[1],o[2],o[3],o[4],set[c][0],set[c][1],set[c][2],.004f,&e);','m+=v?look2(o[0],o[1],o[2],o[3],o[4],set[c][0],set[c][1],set[c][2],&e):look(o[0],o[1],o[2],o[3],o[4],set[c][0],set[c][1],set[c][2],.004f,&e);')
s=s.replace('"m.ppm"','"n.ppm"')
open('n.c','w').write(s)
