src=open('/tmp/water-diag/variants.py').read()
p='crates/og-render-data/shaders/fluid3d.wgsl'; s=open(p).read()
a=s.index("  // Neither spray nor a jet has a thread's face."); b=s.index("  let kind = parcel_kind(in.sheet.z);\n  let loose")
s=s[:a]+"  // Neither spray nor detached packets have a continuous front face.\n"+s[b:].replace("let loose = kind.secondary || kind.jet;","let loose = kind.secondary || (kind.jet && in.white.x > 0.5);")
open(p,'w').write(s)
K="return vec3f(offset, width, 0.85 * (1.0 - width));"; K2="return vec3f(0.0, 1.0, 0.0);"
C="color = vec4f(clear_color(in, d, here, slope, filled), 1.0) * edge;"; C2="color = vec4f(4.0, 0.0, 4.0, 1.0) * edge;"
M="smoothstep(0.5, 1.0, in.white.x));"; M2="smoothstep(0.0, 0.5, in.white.x));"
G="if (kind.spray || (kind.jet && in.white.x > 0.5)) {"; G2="if (kind.spray || kind.jet) {"
for x in (K,C,M,G): assert s.count(x)==1,(s.count(x),x)
R=[(1,K,K2),(2,C,C2),(3,M,M2),(3,G,G2)]
head=src.split("R=[")[0]; tail=src.split("]\n",1)[1]
exec(head+"\n"+tail)
