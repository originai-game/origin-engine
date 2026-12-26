src=open('/tmp/water-diag/variants.py').read()
s=open('crates/og-render-data/shaders/fluid3d.wgsl').read()
L="let loose = kind.secondary || kind.jet;"; L2="let loose = kind.secondary || (kind.jet && in.white.x > 0.5);"
W="let white_light = WHITE_ALBEDO * (direct_w + around_w * cover_w);"; W2=W+" if (faced) { return vec4f(4.0, 0.0, 4.0, 1.0); }"
for x in (L,W): assert s.count(x)==1,x
R=[(1,L,L2),(2,L,L2),(2,W,W2),(3,W,W2)]
head=src.split("R=[")[0]; tail=src.split("]\n",1)[1]
exec(head+"\n"+tail)
