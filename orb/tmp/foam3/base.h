// The foam's opacity on a uniform current, by the two phases' weight: water_foam.wgsl foam_micro/foam_look and
// water_foam_micro.wgsl, with three ways to join the phases.
#include <math.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#define N 1024
typedef uint32_t u; typedef struct{float x,y;} v2;
static u pcg(u v){u s=v*747796405u+2891336453u;u w=((s>>((s>>28)+4))^s)*277803737u;return (w>>22)^w;}
static float un(u h){return (h>>8)/16777216.f;}
static int wr(int i,int p){return ((i%p)+p)%p;}
static u hc(int x,int y,u s){return pcg(((u)x*73856093u)^((u)y*19349663u)^(s*0x9e3779b9u));}
static float sm(float a,float b,float x){float t=(x-a)/(b-a);t=t<0?0:t>1?1:t;return t*t*(3-2*t);}
static float cl(float x,float a,float b){return x<a?a:x>b?b:x;}
static float mx(float a,float b,float t){return a+(b-a)*t;}
static float gd(int x,int y,u s,float fx,float fy){float a=(hc(x,y,s)>>28)*6.2831853f/16;return cosf(a)*fx+sinf(a)*fy;}
static float gn(float px,float py,int p,u s){int ix=floorf(px),iy=floorf(py);float fx=px-ix,fy=py-iy;
 float ux=fx*fx*fx*(fx*(fx*6-15)+10),uy=fy*fy*fy*(fy*(fy*6-15)+10);int x0=wr(ix,p),x1=wr(ix+1,p),y0=wr(iy,p),y1=wr(iy+1,p);
 return mx(mx(gd(x0,y0,s,fx,fy),gd(x1,y0,s,fx-1,fy),ux),mx(gd(x0,y1,s,fx,fy-1),gd(x1,y1,s,fx-1,fy-1),ux),uy)*1.41421356f;}
static float fbm(float x,float y,int p,int o,u s){float r=0,a=.5f;for(int i=0;i<o;i++){r+=a*gn(x*p,y*p,p,s+i);p*=2;a*=.5f;}return r;}
static void vor(float x,float y,int p,u s,float sml,float lg,float*o){float px=x*p,py=y*p;int ix=floorf(px),iy=floorf(py);float fx=px-ix,fy=py-iy,d1=9,d2=9,r=9;
 for(int j=-1;j<=1;j++)for(int i=-1;i<=1;i++){u h=hc(wr(ix+i,p),wr(iy+j,p),s),k=pcg(h^0x2545f491u);float dx=i+.05f+.9f*un(h)-fx,dy=j+.05f+.9f*un(k)-fy,d=sqrtf(dx*dx+dy*dy);
  if(d<d1){d2=d1;d1=d;}else if(d<d2)d2=d;r=fminf(r,d/mx(sml,lg,un(pcg(k))));}o[0]=d1;o[1]=d2;o[2]=r;}
static float ns(float x){return .5f+.5f*tanhf(.7978846f*(x+.044715f*x*x*x));}

