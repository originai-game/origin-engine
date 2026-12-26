src=open('/tmp/water-diag/variants.py').read()
s=open('crates/og-render-data/shaders/fluid3d.wgsl').read()
A="pow(max(dot(n, h), 0.0), 200.0) * 2.0"
B="lit.specular * fluid.up.w * coverage;"
C="  let sun = StyleSun(brdf(s, n, v, l) * frame.light_color.rgb * shadow, 1.0);"
D="  let spray = white.x >= 2e-3 && d_w > 0.0 && d_w < scene;"
for x in (A,B,C,D): assert s.count(x)==1,x
R=[(1,A,A+" * 0.0"),(2,B,B.replace(";"," * 0.0;")),(3,C,C.replace("* shadow","* 0.0")),(4,D,"  let spray = false;")]
head=src.split("R=[")[0]; tail=src.split("]\n",1)[1]
exec(head+"\n"+tail)
