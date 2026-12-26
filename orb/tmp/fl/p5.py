p='/tmp/wl/crates/og-render-data/shaders/water_surface.wgsl'
s=open(p).read()
a="  var f = foam_look(in.rest, flow, water_is(FORM_RIVER), pw.footprint, foam_s);\n"
assert s.count(a)==1
s=s.replace(a,"  // (Its bubbles run on between the field's steps.)\n  var f = foam_look(in.rest - flow * water.foam.carry.w, flow, water_is(FORM_RIVER), pw.footprint, foam_s);\n")
open(p,'w').write(s)
