src=open('/tmp/water-diag/variants.py').read()
s=open('crates/og-render-data/shaders/fluid3d.wgsl').read()
C="color = vec4f(clear_color(in, d, here, slope, filled), 1.0) * edge;"
O="var toward_outline = select(saturate((0.75 - here.g) * 4.0), 1.0, filled);"
S="let surfaced = edge > 0.0 && d < NONE && d < scene;"
for x in (C,O,S): assert s.count(x)==1,x
R=[(1,C,"color = vec4f(select(vec3f(0.0, 2.0, 0.0), vec3f(4.0, 0.0, 4.0), filled), 1.0) * edge;"),(2,S,"let surfaced = false;"),(3,O,"var toward_outline = saturate((0.75 - here.g) * 4.0);")]
head=src.split("R=[")[0]; tail=src.split("]\n",1)[1]
exec(head+"\n"+tail)
