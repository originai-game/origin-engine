src=open('/tmp/water-diag/variants.py').read()
s=open('crates/og-render-data/shaders/fluid3d.wgsl').read(); v=open('crates/og-render-data/shaders/visual_fluid.wgsl').read()
L="let loose = kind.secondary || kind.jet;"; L2="let loose = kind.secondary || (kind.jet && in.white.x > 0.5);"
W="let white_light = WHITE_ALBEDO * (direct_w + around_w * cover_w);"; W2=W+" if (faced) { return vec4f(4.0, 0.0, 4.0, 1.0); }"
S="s.albedo = mix(color, fluid.scattered.rgb, fluid.scattered.w);"; S2="s.albedo = color;"
A="const BRINK_AIR: f32 = 0.08;"; A2="const BRINK_AIR: f32 = 0.0;"
for x,t in ((L,s),(W,s),(S,s),(A,v)): assert t.count(x)==1,x
R=[(1,A,A2),(2,A,A2),(2,S,S2),(3,A,A2),(3,L,L2),(3,W,W2)]
head=src.split("R=[")[0]; tail=src.split("]\n",1)[1]
exec(head+"\n"+tail)
