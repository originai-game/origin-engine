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
      double ct; if(U()<.2) ct=2*U()-1; else { double g=.9,q=(1-g*g)/(1-g+2*g*U()); ct=(1+g*g-q*q)/(2*g); }
      d=turn(d,ct); } }
  // Radiance leaves the water thinned by n^2.
  *sun=es/n/(N*N); *sky=ek/n; // sky: n^2 gained going in, lost coming out
}
static void now(double a,double b,double sy,double saz,double vy,double D,double*sun,double*sky){
  double c=a+b,sh=sqrt(1-sy*sy),vh=sqrt(1-vy*vy); double my=fmax(sqrt(1-vh*vh/N/N),.05),ly=fmax(sqrt(1-sh*sh/N/N),.05);
  double s=D/my; double ks=1+my/ly,kk=1+my; double cs=sh*cos(saz)*vh-sy*vy; // dot(l, -v)
  *sun=b*(1-exp(-c*s*ks))/(c*ks)*phase(cs);
  *sky=2*(.8*.0229+.2*.5)*b*(1-exp(-c*s*kk))/(c*kk);
}
int main(int argc,char**argv){ int n=argc>1?atoi(argv[1]):100000;
  const char*M[]={"ocean","coastal","lake","river","glacial","murky"};
  double A[6][3]={{.25,.065,.022},{.30,.09,.08},{.35,.10,.12},{.45,.20,.22},{.27,.07,.05},{.80,.55,.50}};
  double B[6][3]={{.004,.006,.012},{.05,.06,.06},{.03,.035,.035},{.10,.11,.10},{.18,.22,.26},{.35,.32,.25}};
  double sy[]={.87,.35},vy[]={.8,.25},az[]={0,PI},D[]={1e4,4,1.5,.4};
  printf("medium,ch,a,b,sun_y,view_y,az,depth,T_sun,T_sky,N_sun,N_sky\n");
  #pragma omp parallel for collapse(2) schedule(dynamic) ordered
  for(int m=0;m<6;m++)for(int k=0;k<3;k++){ S=88172645463325252ull+977*(m*3+k+1); for(int j=0;j<50;j++)U();
    char buf[32768];int o=0;
    for(int i=0;i<2;i++)for(int v=0;v<2;v++)for(int z=0;z<2;z++)for(int d=0;d<4;d++){ double s,q,s1,q1;
      truth(A[m][k],B[m][k],sy[i],az[z],vy[v],D[d],n,&s,&q); now(A[m][k],B[m][k],sy[i],az[z],vy[v],D[d],&s1,&q1);
      o+=sprintf(buf+o,"%s,%c,%g,%g,%g,%g,%d,%g,%.6g,%.6g,%.6g,%.6g\n",M[m],"rgb"[k],A[m][k],B[m][k],sy[i],vy[v],z,D[d],s,q,s1,q1);}
    #pragma omp ordered
    fputs(buf,stdout); }
}
