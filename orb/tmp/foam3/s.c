// A stream from above: the foam field's step (old and new) and its look, frames 30 a second. s <mode> <out.raw> <span m> <x0> <y0>
#include "base.h"
#include "look.h"
#include <string.h>
#define KE .5f
#define KM .1f
#include "tex.h"
#define FX 128
#define FY 48
#define TS .25f
static float (*Q[11])[5];static float LOD; // baked micro tile: r,bub (5.3 m) web (3.1 m)
static void tap1(int l,float x,float y,int a,int b,float*o){int n=1024>>l,m=n-1;float(*A)[5]=Q[l];float px=x*n-.5f,py=y*n-.5f;int ix=floorf(px),iy=floorf(py);float fx=px-ix,fy=py-iy;
 for(int c=a;c<b;c++)o[c]=mx(mx(A[(iy&m)*n+(ix&m)][c],A[(iy&m)*n+((ix+1)&m)][c],fx),mx(A[((iy+1)&m)*n+(ix&m)][c],A[((iy+1)&m)*n+((ix+1)&m)][c],fx),fy);}
static void tapl(float x,float y,int a,int b,float*o,float lod){float p[5],q[5];lod=cl(lod,0,9);int l=lod;tap1(l,x,y,a,b,p);tap1(l+1,x,y,a,b,q);for(int c=a;c<b;c++)o[c]=mx(p[c],q[c],lod-l);}
static void unused(float x,float y,int a,int b,float*o){float A[1][1][5];x-=floorf(x);y-=floorf(y);float px=x*1024-.5f,py=y*1024-.5f;int ix=floorf(px),iy=floorf(py);float fx=px-ix,fy=py-iy;
 for(int c=a;c<b;c++)o[c]=mx(mx(A[iy&1023][ix&1023][c],A[iy&1023][(ix+1)&1023][c],fx),mx(A[(iy+1)&1023][ix&1023][c],A[(iy+1)&1023][(ix+1)&1023][c],fx),fy);}
static void flow(float x,float y,float*u,float*v){float s=y/12;*u=1.1f*(1.25f-1.2f*(s-.5f)*(s-.5f)*2)+.25f*sinf(y*1.1f);*v=.22f*sinf(x*.35f);}
static float white(float x,float y){float d=hypotf(x-3,y-6);float a=1-sm(1.25f,3.25f,d);float e=hypotf((x-13.4f)/1.3f,(y-4)/.7f);float b=.8f*(1-sm(.6f,1.2f,e));return fmaxf(a,b);}
static float born(float x,float y,float uu,float vv,float t,float SC,float T,u s){float r=0,q=0;for(int i=0;i<2;i++){float z=t/T+.5f*i;int k=floorf(z);float f=z-k,w=1-fabsf(2*f-1),a=(f-.5f)*T;r+=w*gn((x-uu*a)/SC,(y-vv*a)/SC,4096,s+101u*(2*(k&1023)+i));q+=w*w;}return r/sqrtf(q);}
static float gn3(float x,float y,float t,u s){int k=floorf(t);float f=t-k;f=f*f*f*(f*(f*6-15)+10);// two noises crossfaded in time, kept as spread
 float a=gn(x,y,4096,s+101u*(k&1023)),b=gn(x,y,4096,s+101u*((k+1)&1023));return (a*(1-f)+b*f)/sqrtf(f*f+(1-f)*(1-f));}
typedef float F[FY][FX][2];static F f0,f1;
static float at(F f,int x,int y,int c){return (x<0||y<0||x>=FX||y>=FY)?0:f[y][x][c];}
static float bil(F f,float X,float Y,int c){int ix=floorf(X),iy=floorf(Y);float fx=X-ix,fy=Y-iy;return mx(mx(at(f,ix,iy,c),at(f,ix+1,iy,c),fx),mx(at(f,ix,iy+1,c),at(f,ix+1,iy+1,c),fx),fy);}
static float cub(F f,float X,float Y,int c){int ix=floorf(X),iy=floorf(Y);float t[2]={X-ix,Y-iy},w[2][4];for(int a=0;a<2;a++){float q=t[a];w[a][0]=q*(-.5f+q*(1-.5f*q));w[a][1]=1+q*q*(-2.5f+1.5f*q);w[a][2]=q*(.5f+q*(2-1.5f*q));w[a][3]=q*q*(-.5f+.5f*q);}
 float o=0,lo=9,hi=-9;for(int j=0;j<4;j++)for(int i=0;i<4;i++){float v=at(f,ix+i-1,iy+j-1,c);o+=w[0][i]*w[1][j]*v;if((i==1||i==2)&&(j==1||j==2)){lo=fminf(lo,v);hi=fmaxf(hi,v);}}return cl(o,lo,hi);}
static float TH,SF,BC,FR,WB;static float look3(float r,float bub,float wa,float g,float h,float c,float lace,float age,float*webo){float fresh=expf(-age/1.5f);
 // the patch is the cover's; the clumps fray its edge by a little, the bubbles eat into its thin rim
 float in=c+FR*(r-.5f)-(.35f*(1-bub))*(1-.8f*fresh);float mass=sm(TH-SF,TH+SF,in)*mx(1,bub,BC*(1-fresh));mass*=mx(.55f,1,sm(.3f,.8f,c+.3f*(r-.5f)));
 float film=cl(lace-.8f*c,0,1),web=0;if(film>0){web=sm(1-1.1f*film,1.15f-film,fmaxf(wa,.6f*g))*sm(.35f,.65f,h+.6f*film-.2f)*.6f*WB;}
 *webo=web;return 1-(1-mass)*(1-web);}
static float E(const char*k,float d){char*e=getenv(k);return e?atof(e):d;}
static float TH,SF,BC,FR;
static float sb(float r){return fmaxf(0,fmaxf(fminf(2*r,1),fminf(r,2)));}
static float LIM;
static float ph(float r){return LIM<.5f?sb(r):LIM<1.5f?fmaxf(0,fminf(fminf(2*r,.5f*(1+r)),2)):(r+fabsf(r))/(1+fabsf(r));}
static float fx1(float a,float b,float c,float d,float C){float e=c-b;e=fabsf(e)<1e-9f?1e-9f:e;float q=(C>0?b-a:d-c)/e;return (C>0?C*b:C*c)+.5f*fabsf(C)*(1-fabsf(C))*ph(q)*(c-b);}
static float flx(F f,int i,int j,int c,float dt){float u0,v0,u1,v1,o=0;float x=(i+.5f)*TS,y=(j+.5f)*TS;flow(x,y,&u0,&v0);
 for(int s=-1;s<=1;s+=2){flow(x+s*TS,y,&u1,&v1);float C=.5f*(u0+u1)*dt/TS;int k=s>0?i:i-1;o+=s*fx1(at(f,k-1,j,c),at(f,k,j,c),at(f,k+1,j,c),at(f,k+2,j,c),C);
  flow(x,y+s*TS,&u1,&v1);C=.5f*(v0+v1)*dt/TS;k=s>0?j:j-1;o+=s*fx1(at(f,i,k-1,c),at(f,i,k,c),at(f,i,k+1,c),at(f,i,k+2,c),C);}
 return fmaxf(f[j][i][c]-o,0);}
int main(int n,char**v){TH=E("TH",.32f);SF=E("SF",.1f);BC=E("BC",.55f);FR=E("FR",.22f);WB=E("WB",1);float AM=E("AM",.75);LIM=E("LIM",0);int mode=atoi(v[1]);float span=atof(v[3]),X0=atof(v[4]),Y0=atof(v[5]);float GAIN=n>6?atof(v[6]):1,SC=n>7?atof(v[7]):.9f,TT=n>8?atof(v[8]):.6f,ER=n>9?atof(v[9]):1,FINE=n>10?atof(v[10]):.35f,DU=n>11?atof(v[11]):.12f;
for(int l=0;l<11;l++)Q[l]=malloc((1024>>l)*(1024>>l)*20);
#pragma omp parallel for schedule(dynamic)
 for(int j=0;j<1024;j++)for(int i=0;i<1024;i++)tex(mode>0,(i+.5f)/1024,(j+.5f)/1024,(i+.5f)/1024,(j+.5f)/1024,Q[0][j*1024+i]);
 for(int l=1;l<11;l++){int n=1024>>l;for(int j=0;j<n;j++)for(int i=0;i<n;i++)for(int c=0;c<5;c++)Q[l][j*n+i][c]=.25f*(Q[l-1][2*j*2*n+2*i][c]+Q[l-1][2*j*2*n+2*i+1][c]+Q[l-1][(2*j+1)*2*n+2*i][c]+Q[l-1][(2*j+1)*2*n+2*i+1][c]);}
 const int W_=640,H_=360;unsigned char*im=malloc(W_*H_);FILE*o=fopen(v[2],"wb");static float age[FY][FX];float dt=1/30.f;double tot=0,totl=0,mo=0;int nt=0;
 for(int s=0;s<900+210;s++){float t=s*dt;double sum=0,sl=0;
#pragma omp parallel for reduction(+:sum,sl)
  for(int j=0;j<FY;j++)for(int i=0;i<FX;i++){float x=(i+.5f)*TS,y=(j+.5f)*TS,uu,vv;flow(x,y,&uu,&vv);float X=i-uu*dt/TS,Y=j-vv*dt/TS;float c,l;
   if(mode==0){c=bil(f0,X,Y,0);l=bil(f0,X,Y,1);}else{c=flx(f0,i,j,0,dt);l=flx(f0,i,j,1,dt);}
   float inj=.7f*white(x,y),dec=.22f;
   float cc;if(mode>=1){float g=born(x,y,uu,vv,t,SC,TT,7);float P=1+AM*(2*sm(-DU,DU,g)-1);float st=inj/(inj+.22f)*P,k=1-expf(-GAIN*inj*dt);
    dec*=mx(1+ER,1-.4f*ER,sm(0,.6f,c));cc=mx(c*expf(-dt*dec),st,k);cc=cl(cc,0,1.5f);}
   else{float rate=inj,loss=rate+dec,ret=c*expf(-dt*loss);cc=fminf(fmaxf(ret+rate/loss*(1-expf(-dt*loss)),inj),1.5f);}
   l=fminf(fmaxf(l*expf(-dt*.1f),mode?fminf(cc,inj/(inj+.22f)):cc),1.2f);f1[j][i][0]=cc;f1[j][i][1]=l;sum+=cc;sl+=l;}
  memcpy(f0,f1,sizeof f0);
  if(s<900)continue;tot+=sum*TS*TS;totl+=sl*TS*TS;nt++;double m=0;
#pragma omp parallel for reduction(+:m)
  for(int py=0;py<H_;py++)for(int px=0;px<W_;px++){float x=X0+(px+.5f)/W_*span,y=Y0+(py+.5f)/W_*span,uu,vv;flow(x,y,&uu,&vv);float c=bil(f0,x/TS-.5f,y/TS-.5f,0),l=bil(f0,x/TS-.5f,y/TS-.5f,1);
   float ag=cl((x-3)/1.2f,.3f,8);// how old, near enough
   float a1[5],b1[5],P=2,ph=t/P-floorf(t/P),pb=ph+.5f-floorf(ph+.5f),w=1-fabsf(2*ph-1);float tc=5.3f,tw=3.1f,fp=span/W_,lc=fmaxf(log2f(fp*1024/tc),0),lw=fmaxf(log2f(fp*1024/tw),0);float k=mode==0?1:FINE;
   float c0=mode==0?0:.5f;float sa=(ph-(mode?0.5f:0))*P,sb=(pb-(mode?.5f:0))*P;(void)c0;
   tapl((x-uu*sa)/(tc*k),(y-vv*sa)/(tc*k),0,1,a1,lc-log2f(k));tapl((x-uu*sb)/(tc*k)+.5f,(y-vv*sb)/(tc*k)+.5f,0,1,b1,lc-log2f(k));
   tapl((x-uu*sa)/tc,(y-vv*sa)/tc,1,2,a1,lc);tapl((x-uu*sb)/tc+.5f,(y-vv*sb)/tc+.5f,1,2,b1,lc);
   tapl((x-uu*sa)/tw,(y-vv*sa)/tw,2,5,a1,lw);tapl((x-uu*sb)/tw+.5f,(y-vv*sb)/tw+.5f,2,5,b1,lw);
   float r=ns((ig(a1[0])*w+ig(b1[0])*(1-w))/sqrtf(w*w+(1-w)*(1-w))),q=pick(r,w),e;for(int z=1;z<5;z++)a1[z]=mx(b1[z],a1[z],q);
   float al=mode==3?cl(c,0,1):mode?look3(r,a1[1],a1[2],a1[3],a1[4],cl(c,0,1),l,ag,&e):look(r,a1[1],a1[2],a1[3],a1[4],cl(c,0,1),l,ag,span/W_,&e);
   m+=al;im[py*W_+px]=40+cl(al,0,1)*200;}
  mo+=m/(W_*H_);fwrite(im,1,W_*H_,o);}
 printf("mode %d cover %.2f m2 lace %.2f m2 mean opacity %.3f\n",mode,tot/nt,totl/nt,mo/nt);}
