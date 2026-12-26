import sys,re
v=sys.argv[1]; p='crates/og-render-data/shaders/water_surface.wgsl'; s=open(p).read()
def r(a,b):
    global s
    assert s.count(a)==1,(s.count(a),a); s=s.replace(a,b)
end='  return WaterShade(apply_fog(color, p), held * vec2<f32>(a * FOAM_REACTIVE, luma(exposed(lit_spec))));'
show=lambda e: r(end,'  return WaterShade(unexposed('+e+'), vec2<f32>(1.0));')
if v=='x1':
    r('  let s = water_shade(in, below);','  var s = water_shade(in, below);\n  s.color = unexposed(select(vec3<f32>(0.8, 0.0, 0.0), vec3<f32>(0.0, 0.3, 0.0), front) + vec3<f32>(0.0, 0.0, 0.5 * s.mark.r));')
if v=='x2': show('vec3<f32>(clamp(0.5 * ws.jacobian, 0.0, 1.0), select(0.0, 0.6, ws.jacobian < 0.0), clamp(ws.surf, 0.0, 1.0))')
if v=='x3': show('vec3<f32>(0.6 * foam_s.cover, 0.6 * f.opacity, clamp(pw.footprint, 0.0, 0.6))')
if v=='x4': r('  src.jacobian = ws.jacobian;','  src.jacobian = 1.0;')
open(p,'w').write(s)
