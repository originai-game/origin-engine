src=open('/tmp/water-diag/variants.py').read()
J="let a = f32(j) * 2.399963 + 2.0 * PI * jitter;"; T="let t = (f32(j) + jitter) / 12.0;"
V="visibility += light_visibility(source, sample_p, l, INTEGRATED) / 12.0;"
s=open('crates/og-render-data/shaders/fluid3d.wgsl').read()
for x in (J,T,V): assert s.count(x)==1,x
J2="let a = f32(j) * 2.399963;"; T2="let t = (f32(j) + 0.5) / 12.0;"; V2=V.replace("INTEGRATED","OFF_SURFACE")
R=[(k,a,b) for k,prs in {1:[(J,J2)],2:[(J,J2),(T,T2),(V,V2)],3:[(J,J2),(V,V2)]}.items() for a,b in prs]
head=src.split("R=[")[0]; tail=src.split("]\n",1)[1]
exec(head+"\n"+tail)
