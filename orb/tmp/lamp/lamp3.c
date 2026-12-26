// A point light of intensity 1 in endless water, seen D metres off by a view ray at an angle to it: path trace and closed forms.
#include <math.h>
#include <stdio.h>
#include <stdint.h>
#include <stdlib.h>
#define PI 3.14159265358979
static __thread uint64_t S;
static double U(){ S^=S<<13; S^=S>>7; S^=S<<17; return (S>>11)*(1.0/9007199254740992.0); }
static double hg(double c,double g){ double g2=g*g; return (1-g2)/(4*PI*pow(1+g2-2*g*c,1.5)); }
static double ph(double c){ return .8*hg(c,.9)+.2*.25/PI; }
typedef struct{double x,y,z;}V;
static double dot(V a,V b){return a.x*b.x+a.y*b.y+a.z*b.z;}
static V turn(V d,double c){ double s=sqrt(fmax(0,1-c*c)),f=2*PI*U(); V a=fabs(d.y)<.9?(V){0,1,0}:(V){1,0,0};
  V u={d.y*a.z-d.z*a.y,d.z*a.x-d.x*a.z,d.x*a.y-d.y*a.x}; double l=sqrt(dot(u,u)); u.x/=l;u.y/=l;u.z/=l;
  V w={d.y*u.z-d.z*u.y,d.z*u.x-d.x*u.z,d.x*u.y-d.y*u.x}; double p=s*cos(f),q=s*sin(f);
  return (V){d.x*c+u.x*p+w.x*q,d.y*c+u.y*p+w.y*q,d.z*c+u.z*p+w.z*q}; }
#define EPS 0.05
static double trace(double a,double b,double D,double th,int n){ double c=a+b,om=b/c,sum=0; V L={D,0,0};
  for(int i=0;i<n;i++){ V p={0,0,0},d={cos(th),sin(th),0}; double w=1;
    for(int k=0;k<3000;k++){
      // equiangular half the time, exponential the other half
      V to={L.x-p.x,L.y-p.y,L.z-p.z}; double m=dot(to,d),h=sqrt(fmax(dot(to,to)-m*m,1e-6)),a0=atan(-m/h),a1=PI/2,t;
      int first=k==0; if(!first||U()<.5) t=-log(1-U())/c; else t=m+h*tan(a0+U()*(a1-a0)); if(t<0)t=0; if(t>1e4)break;
      double pe=c*exp(-c*t),pq=h/((a1-a0)*(h*h+(t-m)*(t-m))); w*=first?exp(-c*t)*b/(.5*pe+.5*pq):b/c;
      p.x+=d.x*t;p.y+=d.y*t;p.z+=d.z*t; V q={L.x-p.x,L.y-p.y,L.z-p.z}; double r=sqrt(dot(q,q)); double rr=fmax(r,EPS);
      sum+=w*ph(dot(d,q)/fmax(r,1e-9))*exp(-c*r)/(rr*rr);
      if(w<1e-9)break; if(w<.1){ if(U()>.5)break; w*=2; }
      double ct; if(U()<.2) ct=2*U()-1; else { double g=.9,z=(1-g*g)/(1-g+2*g*U()); ct=(1+g*g-z*z)/(2*g); }
      d=turn(d,ct); } } (void)om; return sum/n; }
static void model(double a,double b,double D,double th,double*one,double*gro,double K){ double tn=1-.72,s=tn*b,t=a+s,c=a+b; double o=0,g=0;
  double k=sqrt(3*a*t*t/(2*a+s)); int N=20000; double far=12/t; for(int i=0;i<N;i++){ double u=(i+.5)/N,x=far*u*u,dx=far*2*u/N; double px=D-x*cos(th),py=-x*sin(th),r=sqrt(px*px+py*py),rr=fmax(r,EPS);
    double cs=(px*cos(th)+py*sin(th))/fmax(r,1e-9); double e=1/(rr*rr);
    double w=x+r,G=pow(.9,1+(K>0?1:0)*(c-t)*w); if(K<1) o+=b*e*exp(-t*w)*(.8*hg(cs,G)+.05/PI)*dx; else { double n=(c-t)*w,G2=pow(.9,2+.5*n); o+=b*e*(exp(-c*w)*ph(cs)+(exp(-t*w)-exp(-c*w))*(.8*hg(cs,G2)+.05/PI))*dx; } g+=s*e*r*3*s*t/(2*a+s)*exp(-k*r)/(4*PI)*exp(-t*x)*dx; }
  *one=o;*gro=o+g; (void)c; }
int main(){ const char*M[]={"ocean","coastal","lake","river","glacial","murky"};
 double A[6][3]={{.228,.0622,.0221},{.236,.076,.105},{.247,.108,.249},{.290,.183,.488},{.232,.075,.071},{.61,.84,3.4}};
 double B[6][3]={{.0028,.0035,.0063},{.314,.365,.514},{.27,.28,.31},{2.3,2.4,2.7},{2.9,3.0,3.3},{9.6,10,11.1}};
 double T[]={.05,.35,1.05}; printf("water D angle   truth   once/truth  with/truth\n");
 #pragma omp parallel for ordered schedule(dynamic)
 for(int m=0;m<6;m++){ S=88172645463325252ull+977*(m+1); for(int j=0;j<50;j++)U(); char buf[4096];int q=0;
  for(int di=0;di<2;di++)for(int t=0;t<3;t++){ double D=di?4:1.5; if(m==5)D/=5; double tr=trace(A[m][1],B[m][1],D,T[t],800000),o,g,g2,g3; model(A[m][1],B[m][1],D,T[t],&o,&g,0);model(A[m][1],B[m][1],D,T[t],&o,&g2,.5);model(A[m][1],B[m][1],D,T[t],&o,&g3,1);
   q+=sprintf(buf+q,"%-8s %.1f %5.1f %10.3g K0 %8.2f K.5 %8.2f K1 %8.2f\n",M[m],D,T[t]*57.3,tr,g/tr,g2/tr,g3/tr);} 
  #pragma omp ordered
  fputs(buf,stdout); } }
