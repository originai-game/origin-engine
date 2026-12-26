// A point light of intensity 1 in endless water, seen D metres off by a view ray at an angle to it: path trace and closed forms.
#include <math.h>
#include <stdio.h>
#include <stdint.h>
#include <stdlib.h>
#define PI 3.14159265358979
static __thread uint64_t S;
static double U(){ S^=S<<13; S^=S>>7; S^=S<<17; return (S>>11)*(1.0/9007199254740992.0); }
static double hg(double c,double g){ double g2=g*g; return (1-g2)/(4*PI*pow(1+g2-2*g*c,1.5)); }
static __thread double EV; static double ph(double c){ return (1-EV)*hg(c,.9)+EV*.25/PI; }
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
      if(U()<.5) t=-log(1-U())/c; else t=m+h*tan(a0+U()*(a1-a0)); if(t<0)t=0; if(t>1e4)break;
      double pe=c*exp(-c*t),pq=h/((a1-a0)*(h*h+(t-m)*(t-m))); w*=exp(-c*t)*b/(.5*pe+.5*pq);
      p.x+=d.x*t;p.y+=d.y*t;p.z+=d.z*t; V q={L.x-p.x,L.y-p.y,L.z-p.z}; double r=sqrt(dot(q,q)); double rr=fmax(r,EPS);
      sum+=w*ph(dot(d,q)/fmax(r,1e-9))*exp(-c*r)/(rr*rr);
      if(w<1e-9)break; if(w<.1){ if(U()>.5)break; w*=2; }
      double ct; if(U()<EV) ct=2*U()-1; else { double g=.9,z=(1-g*g)/(1-g+2*g*U()); ct=(1+g*g-z*z)/(2*g); }
      d=turn(d,ct); } } (void)om; return sum/n; }

// o: once with the capped lobe; h: the present half-space term; g: Grosjean's
static void model(double a,double b,double D,double th,double*O,double*H,double*G){ double tn=EV+(1-EV)*.1,s=tn*b,t=a+s; double o=0,g=0,h=0;
  double al=s/t,he=sqrt(1-al),k=t*sqrt(3*(1-al)/(2-al)); int N=20000; double far=14/t; for(int i=0;i<N;i++){ double u=(i+.5)/N,x=far*u*u,dx=far*2*u/N; double px=D-x*cos(th),py=-x*sin(th),r=sqrt(px*px+py*py),rr=fmax(r,EPS);
    double cs=(px*cos(th)+py*sin(th))/fmax(r,1e-9),e=1/(rr*rr),n=fmax(.5*b*(1-EV)*(x+r),1),gg=pow(.9,n);
    double p=fmin(hg(cs,.9),hg(cs,gg)/n)*(1-EV)+EV*.25/PI; o+=b*e*exp(-t*(x+r))*p*dx;
    #define HH(u) ((1+2*(u))/(1+2*(u)*he))
    h+=s/(4*PI)*(HH(.5)*HH(.5)-1)*e*exp(-t*(x+r))*dx;
    g+=s/(4*PI)*e*exp(-t*x)*3*al*t*r/(2-al)*exp(-k*r)*dx; }
  *O=o;*H=o+h;*G=o+g; }
int main(){ const char*M[]={"ocean","coastal","lake","river","glacial","murky"};
 double A[6]={.0622,.076,.108,.183,.075,.84},B[6]={.0035,.365,.28,2.4,3.0,10};
 double T[]={.05,.35,1.05,2.6}; printf("water D angle truth(two halves) once H-term grosjean\n");
 #pragma omp parallel for ordered schedule(dynamic) collapse(2)
 for(int m=0;m<6;m++)for(int di=0;di<3;di++){ S=88172645463325252ull+977*(m*3+di+1); for(int j=0;j<50;j++)U(); EV=fmin(.0019/B[m],1); char buf[2048];int q=0;
  for(int t=0;t<4;t++){ double tk=A[m]+.1*B[m],D=(double[]){.3,1,2.5}[di]/tk; double t1=trace(A[m],B[m],D,T[t],1500000),t2=trace(A[m],B[m],D,T[t],1500000),tr=(t1+t2)/2,o,h,g; model(A[m],B[m],D,T[t],&o,&h,&g);
   q+=sprintf(buf+q,"%-8s %5.2f %5.0f  %9.2e ±%2.0f%%  %5.2f %5.2f %5.2f\n",M[m],D,T[t]*57.3,tr,50*fabs(t1-t2)/tr,o/tr,h/tr,g/tr);}
  #pragma omp ordered
  {fputs(buf,stdout);fflush(stdout);} } }
