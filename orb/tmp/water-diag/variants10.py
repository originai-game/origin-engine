src=open('/tmp/water-diag/variants.py').read()
s=open('crates/og-render-data/shaders/visual_fluid.wgsl').read()
A="density * closing * (max(closing, 0.0) + sound)"
assert s.count(A)==1
f=lambda e:f"density * (closing * max(closing, 0.0) + sound * clamp(closing, -{e} * sound, {e} * sound))"
R=[(1,A,f("0.02")),(2,A,f("0.05")),(3,A,f("0.1")),(4,A,"density * max(closing, 0.0) * closing")]
head=src.split("R=[")[0]; tail=src.split("]\n",1)[1]
exec(head+"\n"+tail)
