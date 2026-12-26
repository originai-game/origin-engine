# the shaders step 2 is measured with: f-mark (which pixels find it on the spot), f-full (all of them do), f-step1
s=open('/tmp/wl/crates/og-render-data/shaders/fluid3d.wgsl').read()
def r(a,b,t=s):
    assert t.count(a)==1,a; return t.replace(a,b)
open('/tmp/fl/f-full.wgsl','w').write(r("  if (sum.w < 0.05) { return within(pos, d); }","  if (sum.w < 1.0e9) { return within(pos, d); }"))
t=r("  if (sum.w < 0.05) { return within(pos, d); }","  if (sum.w < 0.05) { return vec3f(d, 0.0, -5.0); }")
open('/tmp/fl/f-mark.wgsl','w').write(r("  let white_light = WHITE_ALBEDO","  if (cover_w > 0.0) { return vec4f(select(vec3f(0.0, 1.0, 0.0), vec3f(1.0, 0.0, 1.0), lit.z < -4.0) * 1000.0, 1.0); }\n  let white_light = WHITE_ALBEDO",t))
