// Backward Monte Carlo of the light a flat, plane-parallel body of water sends to an eye in the air.
// Prints, per medium and colour: truth (sun, sky), what water_optics.wgsl gives, and the candidate closed form.
#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <stdint.h>
#define PI 3.14159265358979
static const double N=1.333;
static __thread uint64_t S;
static double U(){ S^=S<<13; S^=S>>7; S^=S<<17; return (S>>11)*(1.0/9007199254740992.0); }
static double hg(double c,double g){ double g2=g*g; return (1-g2)/(4*PI*pow(1+g2-2*g*c,1.5)); }
static __thread double EV=.2; static double phase(double c){ return (1-EV)*hg(c,.9)+EV*.25/PI; }
// Fresnel reflectance, going from index ratio eta = n1/n2, cosine c in n1.
static double fres(double c,double eta){ double s2=eta*eta*(1-c*c); if(s2>=1) return 1; double t=sqrt(1-s2);
  double rs=(eta*c-t)/(eta*c+t), rp=(eta*t-c)/(eta*t+c); return .5*(rs*rs+rp*rp); }
typedef struct{double x,y,z;}V;
static V turn(V d,double c){ double s=sqrt(fmax(0,1-c*c)),f=2*PI*U(); V a=fabs(d.y)<.9?(V){0,1,0}:(V){1,0,0};
  V u={d.y*a.z-d.z*a.y,d.z*a.x-d.x*a.z,d.x*a.y-d.y*a.x}; double l=sqrt(u.x*u.x+u.y*u.y+u.z*u.z); u.x/=l;u.y/=l;u.z/=l;
  V w={d.y*u.z-d.z*u.y,d.z*u.x-d.x*u.z,d.x*u.y-d.y*u.x}; double p=s*cos(f),q=s*sin(f);
  return (V){d.x*c+u.x*p+w.x*q,d.y*c+u.y*p+w.y*q,d.z*c+u.z*p+w.z*q}; }
static void truth(double a,double b,double sy,double saz,double vy,double D,int n,double*sun,double*sky){
  double c=a+b, om=b/c; double es=0,ek=0;
  double sh=sqrt(1-sy*sy)/N, sly=sqrt(1-sh*sh); V L={sh*cos(saz),sly,sh*sin(saz)}; // to the sun, in the water
  double Ein=(1-fres(sy,1/N))*sy/sly;
  double vh=sqrt(1-vy*vy)/N; V d0={vh,-sqrt(1-vh*vh),0}; // the view ray going down, away from the eye at -x
  for(int i=0;i<n;i++){ V d=d0; double y=0,w=1;
    for(int k=0;k<2000;k++){ double t=-log(1-U())/c, ny=y+d.y*t;
      while(1){ if(ny>0){ double r=fres(d.y,N); ek+=w*(1-r)/PI; w*=r; d.y=-d.y; ny=-ny; if(w<1e-6)break; }
        if(ny<-D){ w=0; } break; }
      if(w<1e-6)break; y=ny; w*=om;
      double cs=d.x*L.x+d.y*L.y+d.z*L.z; es+=w*Ein*phase(cs)*exp(c*y/sly);
      if(w<.05){ if(U()>.25)break; w*=4; }
      double ct; if(U()<EV) ct=2*U()-1; else { double g=.9,q=(1-g*g)/(1-g+2*g*U()); ct=(1+g*g-q*q)/(2*g); }
      d=turn(d,ct); } }
  // Radiance leaves the water thinned by n^2.
  *sun=es/n/(N*N); *sky=ek/n; // sky: n^2 gained going in, lost coming out
}
static void inside(double a,double b,double sy,double saz,double uy,double Z,int n,double*sun,double*sky){
  double c=a+b, om=b/c; double es=0,ek=0;
  double sh=sqrt(1-sy*sy)/N, sly=sqrt(1-sh*sh); V L={sh*cos(saz),sly,sh*sin(saz)}; // to the sun, in the water
  double Ein=(1-fres(sy,1/N))*sy/sly;
  V d0={sqrt(1-uy*uy),uy,0};double D=1e5; // the view ray going down, away from the eye at -x
  for(int i=0;i<n;i++){ V d=d0; double y=-Z,w=1;int first=1;
    for(int k=0;k<2000;k++){ double t=-log(1-U())/c, ny=y+d.y*t;
      while(1){ if(ny>0){ if(first){w=0;break;} double r=fres(d.y,N); if(!first)ek+=w*(1-r)/PI*N*N; w*=r; d.y=-d.y; ny=-ny; if(w<1e-6)break; }
        if(ny<-D){ w=0; } break; }
      if(w<1e-6)break; y=ny; w*=om; first=0;
      double cs=d.x*L.x+d.y*L.y+d.z*L.z; es+=w*Ein*phase(cs)*exp(c*y/sly);
      if(w<.05){ if(U()>.25)break; w*=4; }
      double ct; if(U()<EV) ct=2*U()-1; else { double g=.9,q=(1-g*g)/(1-g+2*g*U()); ct=(1+g*g-q*q)/(2*g); }
      d=turn(d,ct); } }
  // Radiance leaves the water thinned by n^2.
  *sun=es/n; *sky=ek/n; // sky: n^2 gained going in, lost coming out
}


int main(){ for(int j=0;j<50;j++)U();
 double C[5][2]={{.022,.002},{.076,.365},{.108,.28},{.183,2.4},{.075,3.0}};
 #pragma omp parallel for ordered schedule(dynamic)
 for(int i=0;i<15;i++){ int k=i/3,g=i%3; S=88172645463325252ull+997*(i+1); for(int j=0;j<50;j++)U(); double a=C[k][0],b=C[k][1];EV=fmin(.0014/b,1);
  double sy[]={.87,.87,.35},vy[]={.8,.8,.25},cz[]={1,1,-1},D[]={1e4,1.5,1e4},p,q; truth(a,b,sy[g],cz[g]>0?0:PI,vy[g],D[g],500000,&p,&q);
  char o[400];int n=sprintf(o,"O [%g, %g, %g, %g, %.1f, %g, %.2e, %.2e],\n",a,b,sy[g],vy[g],cz[g],D[g],p,q);
  double t=a+.1*b+.9*fmin(b,.0014),Z=(double[]){1.5,.3,1.5}[g]/t,y=(double[]){.6,0,-.5}[g],s2,k1; Z=round(Z*100)/100; inside(a,b,.6,0,y,Z,500000,&p,&k1); inside(a,b,.6,PI,y,Z,500000,&s2,&q);
  n+=sprintf(o+n,"I [%g, %g, %g, %g, %.2e, %.2e, %.2e, 0.0],\n",a,b,y,Z,p,s2,(k1+q)/2);
  #pragma omp ordered
  {fputs(o,stdout);fflush(stdout);} } }