import re
W='/tmp/wl/crates/'; S=W+'og-render-data/shaders/'
def rd(p): return open(p).read()
def wr(p,s): open(p,'w').write(s)
def cut(s,a,b,new,incl=False):
    i=s.index(a); j=s.index(b,i)+(len(b) if incl else 0)
    return s[:i]+new+s[j:]
# waves: the one ShoreSample
p=S+'water_waves.wgsl'; s=rd(p)
s=s.replace("""// tanh(x) for x >= 0 that holds""","""// The seabed under a point (og_env::shore::Shore::sample): its depth under the rest level (m), the distance to the
// waterline (m, negative on land) and that distance's gradient; `on` false without a seabed or off it; how far inside
// its grid (0 at its edge, 1 from 8 texels in: the rest fades to the open sea); and the slope of the beach there.
struct ShoreSample {
  depth: f32,
  distance: f32,
  gradient: vec2<f32>,
  on: bool,
  inside: f32,
  slope: f32,
};

const NO_SHORE: ShoreSample = ShoreSample(1e4, 1e4, vec2<f32>(0.0), false, 0.0, 0.0);

// The gradient a seabed's texel holds as one number (water/shore.rs pack_gradient).
fn shore_gradient(z: f32) -> vec2<f32> {
  let y = floor(z / 4096.0);
  return vec2<f32>(z - 4096.0 * y, y) / 2047.0 - 1.0;
}

// The seabed at sample `g` of a grid of `size`, from the four texels round it (water/shore.rs shore_texture), `f` of the
// way from `a` to `b` along x and to `c` and `d` along z.
fn shore_between(g: vec2<f32>, size: vec2<f32>, a: vec4<f32>, b: vec4<f32>, c: vec4<f32>, d: vec4<f32>, f: vec2<f32>) -> ShoreSample {
  let v = mix(mix(a, b, f.x), mix(c, d, f.x), f.y);
  let toward = mix(mix(shore_gradient(a.z), shore_gradient(b.z), f.x), mix(shore_gradient(c.z), shore_gradient(d.z), f.x), f.y);
  let edge = min(min(g.x, g.y), min(size.x - 1.0 - g.x, size.y - 1.0 - g.y));
  return ShoreSample(v.x, v.y, toward, true, smoothstep(0.0, 8.0, edge), v.w);
}

// tanh(x) for x >= 0 that holds""",1)
s=cut(s,"// The deepest water (m) the swash still","fn swash_at(","""// Hunt's run-up over the beach, fading seaward over the inner surf zone: as deep as the beach is there, whatever
// rocks and hollows lie on it, so the water passes them at one level.
fn run_up(sp: ShoreSample, h0: f32) -> f32 {
  if (h0 <= 0.0) { return 0.0; }
  let length0 = 2.0 * PI / max(water.waves.trains.x, 1e-6);
  let xi = min(sp.slope / sqrt(h0 / length0), 2.3);
  return xi * h0 * (1.0 - smoothstep(0.0, h0, sp.slope * sp.distance));
}

""")
wr(p,s)
# foam step, clip fill
for f in ('water_foam_step.wgsl','water_clip_fill.wgsl'):
    p=S+f; s=rd(p)
    i=s.index("struct ShoreSample {"); j=s.index("fn shore_at(")
    s=s[:i]+s[j:]
    s=s.replace("  let off = ShoreSample(1e4, 1e4, vec2<f32>(0.0), false, 0.0, 0.0);\n","").replace("return off;","return NO_SHORE;")
    s=cut(s,"  let v = seabed_from(","\n}\n","""  let i = clamp(vec2<i32>(floor(g)), vec2<i32>(0), size - 2);
  let f = clamp(g - vec2<f32>(i), vec2<f32>(0.0), vec2<f32>(1.0));
  let a = textureLoad(seabed, i, 0);
  let b = textureLoad(seabed, i + vec2<i32>(1, 0), 0);
  let c = textureLoad(seabed, i + vec2<i32>(0, 1), 0);
  let d = textureLoad(seabed, i + vec2<i32>(1, 1), 0);
  return shore_between(g, vec2<f32>(size), a, b, c, d, f);""")
    wr(p,s)
p=S+'water_caustics.wgsl'; s=rd(p)
i=s.index("struct ShoreSample {"); j=s.index("fn shore_at("); s=s[:i]+s[j:]
s=s.replace("ShoreSample(1e4, 1e4, vec2<f32>(0.0), false, 0.0, 0.0)","NO_SHORE")
wr(p,s)
p=S+'water_surface.wgsl'; s=rd(p)
s=s.replace("""fn form_map_at(g: vec2<f32>) -> vec4<f32> { return form_map_from(g, 0); }

// The same of the map `first` rows down its texture.
fn form_map_from(g: vec2<f32>, first: i32) -> vec4<f32> {
  let size = vec2<i32>(water.form.map_size.xy);
  let at = clamp(vec2<i32>(floor(g)), vec2<i32>(0), size - 2);
  let f = clamp(g - vec2<f32>(at), vec2<f32>(0.0), vec2<f32>(1.0));
  let i = at + vec2<i32>(0, first);
""","""fn form_map_at(g: vec2<f32>) -> vec4<f32> {
  let size = vec2<i32>(water.form.map_size.xy);
  let i = clamp(vec2<i32>(floor(g)), vec2<i32>(0), size - 2);
  let f = clamp(g - vec2<f32>(i), vec2<f32>(0.0), vec2<f32>(1.0));
""")
i=s.index("// The seabed under frame point `p` (xz)"); j=s.index("// A river's flow at its ribbon's")
s=s[:i]+"""// The seabed under frame point `p` (xz).
fn shore_at(p: vec2<f32>) -> ShoreSample {
  if (abs(water.form.map.w - 1.0) > 0.5) { return NO_SHORE; }
  let g = (p - water.form.map.xy) / water.form.map.z;
  let size = vec2<i32>(water.form.map_size.xy);
  if (any(g < vec2<f32>(0.0)) || any(g > water.form.map_size.xy - 1.0)) { return NO_SHORE; }
  let i = clamp(vec2<i32>(floor(g)), vec2<i32>(0), size - 2);
  let f = clamp(g - vec2<f32>(i), vec2<f32>(0.0), vec2<f32>(1.0));
  let a = textureLoad(form_map, i, 0);
  let b = textureLoad(form_map, i + vec2<i32>(1, 0), 0);
  let c = textureLoad(form_map, i + vec2<i32>(0, 1), 0);
  let d = textureLoad(form_map, i + vec2<i32>(1, 1), 0);
  return shore_between(g, water.form.map_size.xy, a, b, c, d, f);
}

"""+s[j:]
wr(p,s)
p=W+'og-render/src/systems/water/shore.rs'; s=rd(p)
s=s.replace("        height: 2 * field.rows.max(1),","        height: field.rows.max(1),")
i=s.index("/// The seabed's texture: per sample"); j=s.index("pub(super) fn shore_texture(")
s=s[:i]+"""/// The seabed's texture: per sample its depth, distance, the distance's
/// gradient ([`pack_gradient`]) and the beach's slope, rgba32float (read with
/// textureLoad and filtered in water_waves.wgsl `shore_between`, as
/// `Shore::sample` filters them, so both read the same).
"""+s[j:]
i=s.index("        let slopes = field.slopes.iter()"); j=s.index("        crate::traffic::write_texture(",i)
s=s[:i]+"""        let texels: Vec<[f32; 4]> = (field.texels.iter().zip(&field.slopes))
            .map(|(v, &slope)| [v.x, v.y, pack_gradient(v.zw()), slope])
            .collect();
"""+s[j:]
s=s.replace("""use crate::frame::{RIVER_SHORES, SHORES};""","""/// A gradient, each of its parts within ±1 to 1/2047, as one whole number a
/// float holds exactly (water_waves.wgsl `shore_gradient`).
fn pack_gradient(g: Vec2) -> f32 {
    let of = |v: f32| ((v.clamp(-1.0, 1.0) + 1.0) * 2047.0).round();
    of(g.x) + 4096.0 * of(g.y)
}

use crate::frame::{RIVER_SHORES, SHORES};""",1)
s=s.replace("use glam::{Vec2, Vec3, Vec3Swizzles};","use glam::{Vec2, Vec3, Vec3Swizzles, Vec4Swizzles};")
wr(p,s)
p=W+'og-env/src/ocean.rs'; s=rd(p)
a="trains.run_up(height, sp.slope) * (1.0 - smoothstep(0.0, height, sp.depth));"
assert a in s
s=s.replace(a,"trains.run_up(height, sp.slope)\n * (1.0 - smoothstep(0.0, height, sp.slope * sp.distance));")
wr(p,s)
