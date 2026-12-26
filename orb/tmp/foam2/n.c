#include "base.h"
#include "look.h"
#include <string.h>
#define KE .5f
#define KM .1f
// bubbles with a given power of sizes and warp
static void vorp(float x,float y,int p,u s,float sml,float lg,float pw,float*o){float px=x*p,py=y*p;int ix=floorf(px),iy=floorf(py);float fx=px-ix,fy=py-iy,d1=9,d2=9,r=9;
 for(int j=-1;j<=1;j++)for(int i=-1;i<=1;i++){u h=hc(wr(ix+i,p),wr(iy+j,p),s),k=pcg(h^0x2545f491u);float dx=i+.05f+.9f*un(h)-fx,dy=j+.05f+.9f*un(k)-fy,d=sqrtf(dx*dx+dy*dy);
  if(d<d1){d2=d1;d1=d;}else if(d<d2)d2=d;r=fminf(r,d/mx(sml,lg,powf(un(pcg(k)),pw)));}o[0]=d1;o[1]=d2;o[2]=r;}
static float bub(float x,float y,int p,u s,float pw){float o[3];vorp(x,y,p,s,.05f,.47f,pw,o);return sm(.8f,1.2f,o[2]);}
static float lace(float x,float y,int p,u s,float w){float px=x*p,py=y*p;int ix=floorf(px),iy=floorf(py);float fx=px-ix,fy=py-iy,d1=9,d2=9,d3=9;
 for(int j=-1;j<=1;j++)for(int i=-1;i<=1;i++){u h=hc(wr(ix+i,p),wr(iy+j,p),s),k=pcg(h^0x2545f491u);float dx=i+.05f+.9f*un(h)-fx,dy=j+.05f+.9f*un(k)-fy,d=sqrtf(dx*dx+dy*dy);
  if(d<d1){d3=d2;d2=d1;d1=d;}else if(d<d2){d3=d2;d2=d;}else if(d<d3)d3=d;}
 float r=1/(1/fmaxf(d2-d1,1e-4f)+1/fmaxf(d3-d1,1e-4f));return 1-sm(0,w,r);}
static float look2(float r,float bub,float wa,float g,float h,float c,float lace,float age,float*webo){float fresh=expf(-age/1.5f),cover=c*mx(1,.55f,sm(1,6,age));
 float soft=mx(.1f,.15f,fresh),cut=1-.85f*cover+soft*(1-sm(0,.2f,cover));
 float eaten=r+KM-(KE*(1-bub))*(1-.8f*fresh);float den=mx(.55f,1,sm(cut,cut+.4f,r));
 float mass=sm(cut-soft,cut+soft,eaten)*mx(1,bub,.55f*(1-fresh));mass*=mx(den,1,.4f*fresh);
 float film=cl(lace-.8f*cover,0,1),web=0;if(film>0){web=sm(1-1.1f*film,1.15f-film,fmaxf(wa,.6f*g))*sm(.35f,.65f,h+.6f*film-.2f)*.6f;}
 *webo=web;return 1-(1-mass)*(1-web);}
static float wall(float x,float y,int p,u s,float w){float o[3];vorp(x,y,p,s,1,1,1,o);return 1-sm(0,w,o[1]-o[0]);}
static void tex(int v,float x,float y,float x2,float y2,float*o){float a[3];
 float wx=fbm(x,y,3,3,11),wy=fbm(x+.31f,y+.67f,3,3,17);o[0]=ns(fbm(x+wx*.12f,y+wy*.12f,7,5,23)/.2f);
 if(!v){vor(x,y,29,37,.06f,.45f,a);float b=sm(.8f,1.2f,a[2]);vor(x,y,61,53,.06f,.45f,a);o[1]=fminf(b,.4f+.6f*sm(.8f,1.2f,a[2]));
  vor(x2,y2,17,41,1,1,a);o[2]=1-sm(0,.18f,a[1]-a[0]);vor(x2,y2,41,43,1,1,a);o[3]=1-sm(0,.18f,a[1]-a[0]);}
 else{ float qx=x+.012f*fbm(x,y,23,3,61),qy=y+.012f*fbm(x,y,23,3,67);
  float b=bub(qx,qy,41,37,2.5f),c=bub(qx,qy,97,53,1.5f),d=bub(x,y,193,71,1);o[1]=b*mx(.25f,1,c)*mx(.55f,1,d);
  float ux=x2+.03f*fbm(x2,y2,11,4,73),uy=y2+.03f*fbm(x2,y2,11,4,79);
  float vary=fbm(x2+.5f,y2,7,3,83);
  o[2]=lace(ux,uy,23,41,.2f+.25f*vary);o[3]=lace(ux,uy,61,43,.3f);}
 o[4]=cl(fbm(x2,y2,3,4,47)*1.4f+.5f,0,1);}
int main(){float set[4][3]={{.6f,.85f,1.5},{.45f,.8f,3},{.2f,.6f,4},{.05f,.45f,5}};const int S=560;const float span=2.2f;unsigned char*im=malloc(4*S*2*S*3);
#pragma omp parallel for schedule(dynamic)
 for(int y=0;y<2*S;y++)for(int x=0;x<4*S;x++){int c=x/S,v=y/S;float px=(x%S+.5f)/S*span+1.3f,py=(y%S+.5f)/S*span+.4f,o[5],e;tex(v,px/5.3f,py/5.3f,px/3.1f,py/3.1f,o);
  float a=v?look2(o[0],o[1],o[2],o[3],o[4],set[c][0],set[c][1],set[c][2],&e):look(o[0],o[1],o[2],o[3],o[4],set[c][0],set[c][1],set[c][2],.004f,&e);unsigned char*p=im+3*(y*4*S+x);p[0]=24+a*215;p[1]=48+a*192;p[2]=62+a*180;}
 FILE*f=fopen("n.ppm","wb");fprintf(f,"P6 %d %d 255\n",4*S,2*S);fwrite(im,1,4*S*2*S*3,f);fclose(f);
 // means over the tile, so the cover stays
 for(int c=0;c<4;c++)for(int v=0;v<2;v++){double m=0;
#pragma omp parallel for reduction(+:m)
  for(int j=0;j<700;j++)for(int i=0;i<700;i++){float o[5],e;tex(v,i/700.f,j/700.f,j/700.f,i/700.f,o);m+=v?look2(o[0],o[1],o[2],o[3],o[4],set[c][0],set[c][1],set[c][2],&e):look(o[0],o[1],o[2],o[3],o[4],set[c][0],set[c][1],set[c][2],.004f,&e);}printf("cover %.2f %s mean opacity %.3f\n",set[c][0],v?"new":"old",m/490000);}
}
