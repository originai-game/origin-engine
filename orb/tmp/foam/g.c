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
static float R[N][N],B[N][N],W[N][N],G[N][N],H[N][N],L[N][N];
typedef struct{float r,b,w,g,h;} T;
static T tap(int x,int y){x&=N-1;y&=N-1;T t={R[y][x],B[y][x],W[y][x],G[y][x],H[y][x]};return t;}
static T mixT(T a,T b,float w){T o={a.r*w+b.r*(1-w),a.b*w+b.b*(1-w),a.w*w+b.w*(1-w),a.g*w+b.g*(1-w),a.h*w+b.h*(1-w)};return o;}
static float look(T m,float c,float lace,float age,float*webo){float fresh=expf(-age/1.5f);float cover=c*mx(1,.55f,sm(1,6,age));
 float soft=.15f+.15f*(1-fresh),cut=1-.85f*cover+soft*(1-sm(0,.2f,cover)),den=mx(.55f,1,sm(cut,cut+.4f,m.r));
 float mass=sm(cut-soft,cut+soft,m.r)*mx(1,m.b,.7f*(1-fresh));mass*=mx(den,1,.4f*fresh);
 float film=cl(lace-.8f*cover,0,1),web=0;if(film>0){float wl=fmaxf(m.w,.6f*m.g);web=sm(1-1.1f*film,1.15f-film,wl)*sm(.35f,.65f,m.h+.6f*film-.2f)*.6f;}
 *webo=web;return 1-(1-mass)*(1-web);}
static float ig(float r){r=cl(r,.002f,.998f);float y=atanhf(2*r-1)/.7978846f,x=y;for(int i=0;i<3;i++)x-=(x+.044715f*x*x*x-y)/(1+.134145f*x*x);return x;}
static float vp(float a,float b,float w){return ns((ig(a)*w+ig(b)*(1-w))/sqrtf(w*w+(1-w)*(1-w)));}
int main(){
#pragma omp parallel for
 for(int j=0;j<N;j++)for(int i=0;i<N;i++){float x=(i+.5f)/N,y=(j+.5f)/N,o[3];
  float wx=fbm(x,y,3,3,11),wy=fbm(x+.31f,y+.67f,3,3,17);R[j][i]=ns(fbm(x+wx*.12f,y+wy*.12f,7,5,23)/.2f);
  vor(x,y,29,37,.06f,.45f,o);float b=sm(.8f,1.2f,o[2]);vor(x,y,61,53,.06f,.45f,o);B[j][i]=fminf(b,.4f+.6f*sm(.8f,1.2f,o[2]));
  vor(x,y,17,41,1,1,o);W[j][i]=1-sm(0,.18f,o[1]-o[0]);vor(x,y,41,43,1,1,o);G[j][i]=1-sm(0,.18f,o[1]-o[0]);H[j][i]=cl(fbm(x,y,3,4,47)*1.4f+.5f,0,1);
  L[j][i]=ns(fbm(x+.17f,y+.43f,5,3,71)/.2f);}
 float set[4][3]={{.45f,.8f,3},{.7f,.9f,1},{.25f,.4f,4},{.1f,.6f,6}};const char*nm[]={"blend then cut (now)","cut then blend","dissolve by a noise","even relief, web blend","even relief, web diss.","same, by the relief"};
 for(int s=0;s<4;s++){printf("cover %.2f film %.2f age %.0f\n",set[s][0],set[s][1],set[s][2]);
 for(int k=0;k<6;k++){printf("  %-22s",nm[k]);for(int q=0;q<=4;q++){float w=1-q*.125f;double m=0,m2=0,wb=0;long st=0;
  for(int j=0;j<N;j++)for(int i=0;i<N;i++){T a=tap(i,j),b=tap(i+N/2+137,j+N/2+61);float w1,w2,o,e;
   if(k==0){o=look(mixT(a,b,w),set[s][0],set[s][1],set[s][2],&e);}
   else if(k>=3){T c=mixT(a,b,w);c.r=vp(a.r,b.r,w);if(k>=4){float l=k==5?c.r:L[j][i];float t=sm(l-.08f,l+.08f,mx(-.08f,1.08f,w));T d=mixT(a,b,t);c.w=d.w;c.g=d.g;c.h=d.h;c.b=d.b;}o=look(c,set[s][0],set[s][1],set[s][2],&e);}
   else{float t=w;if(k==2)t=sm(L[j][i]-.08f,L[j][i]+.08f,mx(-.08f,1.08f,w));o=look(a,set[s][0],set[s][1],set[s][2],&w1)*t+look(b,set[s][0],set[s][1],set[s][2],&w2)*(1-t);e=w1*t+w2*(1-t);}
   m+=o;m2+=o*o;wb+=e;st+=o>.5;}
  double n=(double)N*N;m/=n;printf("  w%.3f mean %.3f sd %.3f solid %.3f web %.3f |",w,m,sqrt(m2/n-m*m),st/n,wb/n);}puts("");}}
}
