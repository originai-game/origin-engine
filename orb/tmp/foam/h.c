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

typedef struct{float v[5];} T; // r b w g h
static float R[N][N],B[N][N],W[N][N],G[N][N],H[N][N];static T*M[11];
static T lodtap(float x,float y,float lod){ // x,y in full texels
 int l0=(int)lod;float f=lod-l0;T o={{0}};for(int q=0;q<2;q++){int l=l0+q;if(l>10)l=10;float w=q?f:1-f;if(w<=0)continue;int n=N>>l;float px=x/(1<<l)-.5f,py=y/(1<<l)-.5f;int ix=floorf(px),iy=floorf(py);float fx=px-ix,fy=py-iy;
 for(int k=0;k<4;k++){int cx=(ix+(k&1))&(n-1),cy=(iy+(k>>1))&(n-1);float ww=w*((k&1)?fx:1-fx)*((k>>1)?fy:1-fy);for(int c=0;c<5;c++)o.v[c]+=ww*M[l][cy*n+cx].v[c];}}return o;}
static float probit(float q){q=cl(q,1e-6f,.5f);float t=sqrtf(-2*logf(q));return -(t-(2.515517f+t*(.802853f+t*.010328f))/(1+t*(1.432788f+t*(.189269f+t*.001308f))));}
static float ig(float r){return r<.5f?probit(r):-probit(1-r);}
static float pick(float r,float s){return sm(r-.08f,r+.08f,mx(-.08f,1.08f,s));}
static float look(float r,float bub,float wa,float g,float h,float c,float lace,float age,float fp,float*webo){float fresh=expf(-age/1.5f),cover=c*mx(1,.55f,sm(1,6,age));
 float sp=sm(.08f,.5f,fp),sw=sm(.03f,.15f,fp);
 float soft=.15f+.15f*(1-fresh),cut=1-.85f*cover+soft*(1-sm(0,.2f,cover)),den=mx(.55f,1,sm(cut,cut+.4f,r));
 float mass=sm(cut-soft,cut+soft,r)*mx(1,bub,.7f*(1-fresh));mass*=mx(den,1,.4f*fresh);mass=mx(mass,cover*mx(.9f,.7f,1-fresh),sp);
 float film=cl(lace-.8f*cover,0,1),web=0;if(film>0){web=sm(1-1.1f*film,1.15f-film,fmaxf(wa,.6f*g))*sm(.35f,.65f,h+.6f*film-.2f);web=mx(web,film*.45f,sw)*.6f;}
 *webo=web;return 1-(1-mass)*(1-web);}
int main(){
#pragma omp parallel for
 for(int j=0;j<N;j++)for(int i=0;i<N;i++){float x=(i+.5f)/N,y=(j+.5f)/N,o[3];
  float wx=fbm(x,y,3,3,11),wy=fbm(x+.31f,y+.67f,3,3,17);R[j][i]=ns(fbm(x+wx*.12f,y+wy*.12f,7,5,23)/.2f);
  vor(x,y,29,37,.06f,.45f,o);float b=sm(.8f,1.2f,o[2]);vor(x,y,61,53,.06f,.45f,o);B[j][i]=fminf(b,.4f+.6f*sm(.8f,1.2f,o[2]));
  vor(x,y,17,41,1,1,o);W[j][i]=1-sm(0,.18f,o[1]-o[0]);vor(x,y,41,43,1,1,o);G[j][i]=1-sm(0,.18f,o[1]-o[0]);H[j][i]=cl(fbm(x,y,3,4,47)*1.4f+.5f,0,1);
  }

 for(int l=0;l<11;l++){int n=N>>l;M[l]=malloc(sizeof(T)*n*n);for(int j=0;j<n;j++)for(int i=0;i<n;i++){T*o=&M[l][j*n+i];if(!l){*o=(T){{R[j][i],B[j][i],W[j][i],G[j][i],H[j][i]}};}else for(int c=0;c<5;c++){int m=2*n;o->v[c]=.25f*(M[l-1][2*j*m+2*i].v[c]+M[l-1][2*j*m+2*i+1].v[c]+M[l-1][(2*j+1)*m+2*i].v[c]+M[l-1][(2*j+1)*m+2*i+1].v[c]);}}}
 float set[4][3]={{.45f,.8f,3},{.7f,.9f,1},{.25f,.4f,4},{.1f,.6f,6}};float fps[]={.004f,.03f,.08f,.15f,.3f,.6f};float tc=5.3f,tw=3.1f;
 for(int s=0;s<4;s++)for(int d=0;d<6;d++){float fp=fps[d],lc=fmaxf(log2f(fp*N/tc),0),lw=fmaxf(log2f(fp*N/tw),0);printf("cover %.2f fp %.3fm lod %.1f/%.1f |",set[s][0],fp,lc,lw);
 for(int k=0;k<2;k++){for(int q=0;q<=4;q+=2){float w=1-q*.125f;double m=0,wb=0,m2=0;const int S=512;
#pragma omp parallel for reduction(+:m,wb,m2)
  for(int j=0;j<S;j++)for(int i=0;i<S;i++){float x=i*2+.7f,y=j*2+.7f,e;T a=lodtap(x,y,lc),b=lodtap(x+N/2,y+N/2,lc);/* the web's own tile */float x2=x*1.37f*tc/tw+91,y2=y*1.37f*tc/tw+17;T c=lodtap(x2,y2,lw),z=lodtap(x2+N/2,y2+N/2,lw);
   float r,bu,wa,g,h;if(k==0){r=mx(b.v[0],a.v[0],w);bu=mx(b.v[1],a.v[1],w);wa=mx(z.v[2],c.v[2],w);g=mx(z.v[3],c.v[3],w);h=mx(z.v[4],c.v[4],w);}
   else{r=ns((ig(a.v[0])*w+ig(b.v[0])*(1-w))/sqrtf(w*w+(1-w)*(1-w)));float t=pick(r,w);bu=mx(b.v[1],a.v[1],t);wa=mx(z.v[2],c.v[2],t);g=mx(z.v[3],c.v[3],t);h=mx(z.v[4],c.v[4],t);}
   float o=look(r,bu,wa,g,h,set[s][0],set[s][1],set[s][2],fp,&e);m+=o;m2+=o*o;wb+=e;}
  double nn=512.*512;m/=nn;printf(" %.3f(sd%.3f web%.3f)",m,sqrt(m2/nn-m*m),wb/nn);}printf(k?"\n":"  || new");}}
}
