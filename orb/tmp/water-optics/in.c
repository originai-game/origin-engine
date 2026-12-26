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
static double phase(double c){ return .8*hg(c,.9)+.2*.25/PI; }
// Fresnel reflectance, going from index ratio eta = n1/n2, cosine c in n1.
static double fres(double c,double eta){ double s2=eta*eta*(1-c*c); if(s2>=1) return 1; double t=sqrt(1-s2);
  double rs=(eta*c-t)/(eta*c+t), rp=(eta*t-c)/(eta*t+c); return .5*(rs*rs+rp*rp); }
typedef struct{double x,y,z;}V;
static V turn(V d,double c){ double s=sqrt(fmax(0,1-c*c)),f=2*PI*U(); V a=fabs(d.y)<.9?(V){0,1,0}:(V){1,0,0};
  V u={d.y*a.z-d.z*a.y,d.z*a.x-d.x*a.z,d.x*a.y-d.y*a.x}; double l=sqrt(u.x*u.x+u.y*u.y+u.z*u.z); u.x/=l;u.y/=l;u.z/=l;
  V w={d.y*u.z-d.z*u.y,d.z*u.x-d.x*u.z,d.x*u.y-d.y*u.x}; double p=s*cos(f),q=s*sin(f);
  return (V){d.x*c+u.x*p+w.x*q,d.y*c+u.y*p+w.y*q,d.z*c+u.z*p+w.z*q}; }
// Radiance over (1 - F(view)), sun of unit normal irradiance; sky of unit horizontal irradiance. D: depth of a black bed.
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
      double ct; if(U()<.2) ct=2*U()-1; else { double g=.9,q=(1-g*g)/(1-g+2*g*U()); ct=(1+g*g-q*q)/(2*g); }
      d=turn(d,ct); } }
  // Radiance leaves the water thinned by n^2.
  *sun=es/n; *sky=ek/n; // sky: n^2 gained going in, lost coming out
}
int main(){ const char*M[]={"ocean","lake","river","glacial"}; double A[]={.022,.10,.20,.05},B[]={.012,.035,.11,.26};
 for(int j=0;j<50;j++)U(); S=88172645463325252ull; 
 for(int m=0;m<4;m++)for(int t=0;t<3;t++)for(int u=0;u<6;u++){ double c=A[m]+B[m],Z=(double[]){.05,.5,1.5}[t]/(A[m]+.28*B[m]),uy=(double[]){-.95,-.5,0,.3,.6,.95}[u],s,k; double a1=A[m]+.28*B[m];
  double s2,k2; inside(A[m],B[m],.6,0,uy,Z,300000,&s,&k); inside(A[m],B[m],.6,PI,uy,Z,300000,&s2,&k2);
  double K=.45*c,sl=fmax(c-K*uy,.2*c),d=uy>0?Z/uy:1e9; double g=B[m]*exp(-K*Z)*(1-exp(-sl*d))/sl/PI;
  printf("%s,%g,%g,%g,%g,%.6g,%.6g,%.6g\n",M[m],A[m],B[m],uy,Z,s,s2,k);if(0)printf("%-8s %5.1f %.2f  toward %.5f away %.5f now %.5f | %.5f %.5f\n",M[m],uy,Z*a1,s,s2,g*.6,k,g); } }
