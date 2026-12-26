const s=require('fs').readFileSync('/tmp/fl/lab-u/src/valley.ts','utf8');const K=eval(s.match(/const KEYS=(\[\[.*?\]\]);/)[1]);
const L=[[0,.5700],[30,.6273],[60,.6698],[90,.7417],[120,.7743]];
const lv=k=>{let i=0;while(i<L.length-2&&L[i+1][0]<=k)i++;const[a,b]=[L[i],L[i+1]];return a[1]+(b[1]-a[1])*(k-a[0])/(b[0]-a[0])};
console.log('frame eye  level(phys, interpolated)  eye-level  nearBottom-level  waterline pass on (<0.0525)');
for(let k=48;k<=76;k+=2){const t=k/30;let i=0;while(i<K.length-2&&K[i+1][0]<=t)i++;const a=K[i],b=K[i+1],h=b[0]-a[0],q=(t-a[0])/h;
const at=n=>{const p=K[Math.max(i-1,0)][n],c=K[Math.min(i+2,K.length-1)][n];const s0=(b[n]-p)/(b[0]-K[Math.max(i-1,0)][0]||1)*h,s1=(c-a[n])/(K[Math.min(i+2,K.length-1)][0]-a[0]||1)*h;return (2*q**3-3*q*q+1)*a[n]+(q**3-2*q*q+q)*s0+(3*q*q-2*q**3)*b[n]+(q**3-q*q)*s1};
const e=.7362+at(2),d=e-lv(k);console.log(k,e.toFixed(3),lv(k).toFixed(3),d.toFixed(3),(d-.025*Math.tan(31*Math.PI/180)).toFixed(3),Math.abs(d)<.0525)}
