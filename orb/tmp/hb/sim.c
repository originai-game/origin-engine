// The shader's solver at full size. usage: sim
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <math.h>
#include <complex.h>
#define N 256
#define LOGN 8
typedef float complex cf;
static const float cell=.5f,G=9.81f,dt=1/60.f,damp=.07f,cap=1.2f;
static cf tw[N/2];static int rv[N];
static void init(){for(int i=0;i<N;i++){int r=0;for(int b=0;b<LOGN;b++)if(i>>b&1)r|=1<<(LOGN-1-b);rv[i]=r;}for(int i=0;i<N/2;i++)tw[i]=cexpf(-2*M_PI*I*i/N);}
static void fft(cf*a,int st,int inv){cf t[N];for(int i=0;i<N;i++)t[i]=a[rv[i]*st];for(int m=2;m<=N;m*=2)for(int i=0;i<N;i+=m)for(int k=0;k<m/2;k++){cf w=tw[k*N/m];if(inv)w=conjf(w);cf b=t[i+k+m/2]*w,c=t[i+k];t[i+k]=c+b;t[i+k+m/2]=c-b;}for(int i=0;i<N;i++)a[i*st]=t[i];}
static void fft2(cf*a,int inv){
#pragma omp parallel for
 for(int z=0;z<N;z++)fft(a+z*N,1,inv);
#pragma omp parallel for
 for(int x=0;x<N;x++)fft(a+x,N,inv);}
static float ss(float a,float b,float x){x=(x-a)/(b-a);x=x<0?0:x>1?1:x;return x*x*(3-2*x);}
#define A(f,x,z) ((x)<0||(z)<0||(x)>=N||(z)>=N?0.f:f[(z)*N+(x)])
typedef struct{float L,B,mean,speed;int mode;}Hull; // mode 0 old rectangle at clamp depth,1 bins
static float h[N*N],v[N*N],w[N*N],fo[N*N],h2[N*N],v2[N*N],f2[N*N];static cf U[N*N],V[N*N];
static float rect(float x,float z,float hx,float hz){float soft=fmaxf(1.5f*cell,.3f*fminf(hx,hz)),r=fminf(hx,hz)*.5f;float qx=fabsf(x)-hx+r,qz=fabsf(z)-hz+r;float o=hypotf(fmaxf(qx,0),fmaxf(qz,0))+fminf(fmaxf(qx,qz),0)-r;return 1-ss(-soft,soft,o);}
// head at (x,z) of a hull with a parabolic section and finer bow, from bins bilinearly; pitch phase shifts it
static float bins[64];static int nx,nz;
static void fill(Hull H,float amp,float shift){float b=fmaxf(.5f,sqrtf(H.L*H.B/48));nx=(int)fmaxf(1,floorf(H.L/b));nz=(int)fmaxf(1,floorf(H.B/b));while(nx*nz>48)nx--;float sum=0;for(int j=0;j<nz;j++)for(int i=0;i<nx;i++){float s=0;for(int a=0;a<4;a++)for(int c=0;c<4;c++){float x=(i+(a+.5f)/4)/nx*2-1,z=(j+(c+.5f)/4)/nz*2-1;float beam=x>.4f?1-powf((x-.4f)/.6f,2):1;float d=1-powf(z/fmaxf(beam,.05f),2);d=fmaxf(d,0)*(beam>0);d*=fmaxf(0,1+shift*x);s+=d;}bins[j*nx+i]=s;sum+=s;}
 for(int i=0;i<nx*nz;i++)bins[i]*=sum>0?amp*H.mean*nx*nz/sum:0;}
static float head(Hull H,float x,float z){float gx=(x/H.L+.5f)*nx-.5f,gz=(z/H.B+.5f)*nz-.5f;int i=floorf(gx),j=floorf(gz);float fx=gx-i,fz=gz-j,s=0;for(int a=0;a<2;a++)for(int c=0;c<2;c++){int p=i+a,q=j+c;if(p<0||q<0||p>=nx||q>=nz)continue;s+=bins[q*nx+p]*(a?fx:1-fx)*(c?fz:1-fz);}return fminf(s,1.5f);}
// limiter: mode 0 none; else conservative flux where slope of h+w is past lim
static int LIM;static float lim=.44f,rate=.2f;
static float flux(float*u,float*q,int x,int z,int dx,int dz,float*vf){ // from (x,z) to neighbour
 float a=A(u,x,z),b=A(u,x+dx,z+dz);float cr=(A(u,x+dz,z+dx)-A(u,x-dz,z-dx)+A(u,x+dx+dz,z+dz+dx)-A(u,x+dx-dz,z+dz-dx))/4/cell;
 float al=(a-b)/cell,g=hypotf(al,cr);float e=g>lim?(1-lim/g):0;*vf=e*rate*(A(q,x,z)-A(q,x+dx,z+dz));return e*rate*(a-b);}
static void run(const char*nm,Hull H,int swell,int lm,int drop){LIM=lm;memset(h,0,sizeof h);memset(v,0,sizeof v);memset(fo,0,sizeof fo);memset(w,0,sizeof w);
 static float u[N*N];int cx=0;float wmin=0,wmax=0,wsl=0;double moved=0;int wo=0;float foamA=0;double vol0=0,vol1=0;
 int T=drop?90:900;for(int n=0;n<T;n++){float t=n*dt,px=H.speed*t;int c2=lroundf(px/cell),sh=c2-cx;cx=c2;float off=px-c2*cell;float amp=1,shift=0,oldD=H.mode?0:1.5f;
  if(swell){amp=fmaxf(0,1+1.3f*sinf(2*M_PI*t/5));shift=1.2f*sinf(2*M_PI*t/5+1.2f);oldD=fminf(1.5f,fmaxf(0,.95f+.95f*sinf(2*M_PI*t/5)));}
  if(drop){amp=fminf(1,t/.12f)*(t<.5f?1:0);oldD=fminf(1.5f,amp*H.mean);}
  if(H.mode)fill(H,amp,shift);
  #pragma omp parallel for
  for(int z=0;z<N;z++)for(int x=0;x<N;x++){float X=(x-(drop?128:170))*cell-off,Z=(z-127.5f)*cell;int i=z*N+x;w[i]=H.mode?head(H,X,Z):oldD*rect(X,Z,H.L/2,H.B/2);h2[i]=A(h,x+sh,z);v2[i]=A(v,x+sh,z);f2[i]=A(fo,x+sh,z);if(!n&&!drop)h2[i]=-w[i];if(drop&&!n)v2[i]+=.25f*-8*rect(X,Z,H.L/2,H.B/2);u[i]=h2[i]+w[i];U[i]=u[i];V[i]=v2[i];}
  double sb=0;for(int i=0;i<N*N;i++)sb+=h2[i];
  fft2(U,0);fft2(V,0);float dk=2*M_PI/(N*cell);
  #pragma omp parallel for
  for(int z=0;z<N;z++)for(int x=0;x<N;x++){int i=z*N+x;float k=hypotf(x<N/2?x:x-N,z<N/2?z:z-N)*dk,o=sqrtf(G*k),c=cosf(o*dt),s=o<1e-4f?dt:sinf(o*dt)/o,kp=expf(-(damp+.6f*k*k*cell*cell)*dt);cf a=U[i],b=V[i];U[i]=(a*c+b*s)*kp;V[i]=(b*c-a*(o*o*s))*kp;}
  fft2(U,1);fft2(V,1);
  double mv=0;
  #pragma omp parallel for reduction(+:mv)
  for(int z=0;z<N;z++)for(int x=0;x<N;x++){int i=z*N+x;float e=fminf(fminf(x,z),fminf(N-1-x,N-1-z))/(N-1.f),in=ss(0,.15f,e);float nh=crealf(U[i])/(N*N)-w[i],nv=crealf(V[i])/(N*N);float go=0;
   if(LIM){int D[4][2]={{1,0},{-1,0},{0,1},{0,-1}};for(int d=0;d<4;d++){float vf,f=flux(u,v2,x,z,D[d][0],D[d][1],&vf);nh-=f;nv-=vf;go+=fabsf(f);}}
   mv+=go*.5;h[i]=fmaxf(-2*cap,fminf(cap,nh))*(.96f+.04f*in);v[i]=nv*(.9f+.1f*in);
   float sl=hypotf(A(u,x+1,z)-A(u,x-1,z),A(u,x,z+1)-A(u,x,z-1))/(2*cell);float sp=(A(f2,x+1,z)+A(f2,x-1,z)+A(f2,x,z+1)+A(f2,x,z-1))/4;float br=LIM?ss(.3f,.5f,sl):ss(.3f,.5f,sl)*(h2[i]>=0);fo[i]=fminf(1,(f2[i]*.98f+sp*.02f)*powf(.5f,dt/.5f)+br*(1-ss(.02f,.2f,w[i]))*.08f)*in;}
  if(n>T/4||drop){moved+=mv*cell*cell;int ov=0;float fa=0;for(int z=20;z<N-20;z++)for(int x=30;x<N-20;x++){int i=z*N+x;if(w[i]>.05f)continue;float g=hypotf(A(h,x+1,z)-A(h,x-1,z),A(h,x,z+1)-A(h,x,z-1))/(2*cell);wmin=fminf(wmin,h[i]);wmax=fmaxf(wmax,h[i]);wsl=fmaxf(wsl,g);ov+=g>.5f;fa+=fo[i]*cell*cell;}wo=ov>wo?ov:wo;foamA=fmaxf(foamA,fa);}
  if(drop&&n==60){for(int i=0;i<N*N;i++)vol0+=h[i]*cell*cell;} }
 printf("%-34s min %5.2f max %5.2f slope %4.2f cells>.5 %4d foam m2 %5.1f moved m3/s %6.2f vol %.3f\n",nm,wmin,wmax,wsl,wo,foamA,moved/((T-(drop?0:T/4))*dt),vol0);}
int main(){init();Hull dn={4,1.6,.047,8,1},bo={14,4.3,.30,11,1},sp={80,13,2.9,9,1};Hull hs[3]={dn,bo,sp};const char*nn[3]={"dinghy","boat","ship"};char b[99];
 for(int k=0;k<3;k++)for(int s=0;s<2;s++)for(int m=0;m<3;m++){Hull H=hs[k];H.mode=m>0;if(!m&&k==0)H.mode=0;sprintf(b,"%s %s %s",nn[k],s?"swell":"flat",m==0?"old":m==1?"weight":"weight+limit");run(b,H,s,m==2,0);}
 Hull cr={1.5,1.5,.75,0,1};for(int m=0;m<3;m++){Hull H=cr;H.mode=m>0;sprintf(b,"drop 1.5m crate %s",m==0?"old":m==1?"weight":"weight+limit");run(b,H,0,m==2,1);} 
 Hull cb={5,5,2.5,0,1};for(int m=0;m<3;m++){Hull H=cb;H.mode=m>0;sprintf(b,"drop 5m block %s",m==0?"old":m==1?"weight":"weight+limit");run(b,H,0,m==2,1);} 
 for(float r=.1f;r<.26f;r+=.05f){rate=r;sprintf(b,"boat x5 weight, rate %.2f",r);Hull H=bo;H.mean=1.4;run(b,H,0,1,0);} }
