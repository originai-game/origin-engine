src=open('/tmp/water-diag/variants.py').read()
s=open('crates/og-render-data/shaders/fluid3d.wgsl').read()
v=open('crates/og-render-data/shaders/visual_fluid.wgsl').read()
G="  if (kind.spray || kind.jet) {\n"
D="      let delta = (at - offset) / span;"
SH="      var share = mix(strand.z, 0.42, in.white.x) / f32(PACKETS);"
for x in (G,D,SH): assert s.count(x)==1,(x,s.count(x))
import re
c=re.search(r"const CROWDING: f32 = [0-9.]+;",v).group(0); print(c)
EX="  if ((kind.spray || kind.jet) && in.white.x * in.white.y > 0.0 && scene - center_depth + reach > 0.0 && all(abs(at) < vec2f(1.0))) {\n"
NW="      let many = clamp(96.0 * in.white.x, 12.0, 48.0); if (kind.jet && f32(j) >= many) { break; }\n      var share = mix(strand.z, 0.42, in.white.x) * min(many - f32(j), 1.0) / many;"
R=[(1,G,"  if (kind.spray || (kind.jet && in.white.x > 0.5)) {\n"),(2,c,"const CROWDING: f32 = 96.0;"),(3,G,EX),(4,G,EX),(4,SH,NW),(5,G,"  if (false) {\n")]

A1="""  if (surfaced) {
    color = vec4f(clear_color(in, d, here, slope, filled), 1.0) * edge;
  }
"""
A2="""    let over = veil * max(ahead, white_sheet_at(in.pos.xy).y);
    color = over + color * (1.0 - over.a) + (veil - over) * (1.0 - edge);
"""
A3="fn clear_color(in: FullOut, d: f32, here: vec2f, slope: vec2f, filled: bool) -> vec3f {"
A4="  let background = unexposed(textureSampleLevel(scene_color, fluid_sampler, ruv, 0.0).rgb);"
B1="  var over = vec4f(0.0);\n  var under = vec4f(0.0);\n"
B2="""    over = veil * max(ahead, white_sheet_at(in.pos.xy).y);
    under = veil - over;
"""
A5="""    if (in_front) { nearest = d_w; }
  }
"""
B5=A5+"""  if (surfaced) { color = vec4f(clear_color(in, d, here, slope, filled, under), 1.0) * edge; }
  color = over + color * (1.0 - over.a) + under * (1.0 - edge);
"""
B3=A3.replace("filled: bool)","filled: bool, under: vec4f)")
B4="  let background = under.rgb + (1.0 - under.a) * unexposed(textureSampleLevel(scene_color, fluid_sampler, ruv, 0.0).rgb);"
for x in (A1,A2,A3,A4,A5): assert s.count(x)==1,(x,s.count(x))
R+=[(6,G,EX),(6,A1,B1),(6,A2,B2),(6,A3,B3),(6,A4,B4),(6,A5,B5)]
R=[(k,a.replace("\n","\\n"),b.replace("\n","\\n")) for k,a,b in R]
head=src.split("R=[")[0]; tail=src.split("]\n",1)[1]
exec(head+"\n"+tail)
