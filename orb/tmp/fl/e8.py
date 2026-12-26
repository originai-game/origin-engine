import re
W='/tmp/wl/crates/'; S=W+'og-render-data/shaders/'
def theirs(p):
    s=open(p).read()
    s=re.sub(r'<<<<<<< HEAD\n.*?=======\n(.*?)>>>>>>> [^\n]*\n',r'\1',s,flags=re.S)
    open(p,'w').write(s)
def sub(path, pairs):
    s=open(path).read()
    for a,b in pairs:
        assert s.count(a)==1,(path,s.count(a),a)
        s=s.replace(a,b)
    open(path,'w').write(s)
p=S+'water_waves.wgsl'; theirs(p)
sub(p,[("""// The deepest water (m) the swash still moves (run_up's fade, in the trains' highest group): only there does a seabed's
// `shore_at` read the beach's slope.
fn swash_deepest() -> f32 { return 2.6 * water.waves.trains.z; }

// The swash's run-up over the beach at `sp`.
fn run_up(sp: ShoreSample, h0: f32) -> f32 {
  return swash_run_up(sp.slope, sp.depth, h0, water.waves.trains.x);
""","""// The swash's run-up over the beach at `sp`, fading seaward over the inner surf zone: as deep as the beach is there,
// whatever rocks and hollows lie on it, so the water passes them at one level.
fn run_up(sp: ShoreSample, h0: f32) -> f32 {
  if (h0 <= 0.0) { return 0.0; }
  return swash_run_up(sp.slope, h0, water.waves.trains.x) * (1.0 - smoothstep(0.0, h0, sp.slope * sp.distance));
""")])
p=S+'water_swash.wgsl'; s=open(p).read()
i=s.index("// How high (m) the swash of trains")
s=s[:i]+"""// How high (m) the swash of trains `h0` metres high, of wavenumber `k`, runs up a beach of `slope`
// (og_env::shore::ShoreTrains::run_up, Hunt's).
fn swash_run_up(slope: f32, h0: f32, k: f32) -> f32 {
  if (h0 <= 0.0) { return 0.0; }
  let length0 = 2.0 * PI / max(k, 1e-6);
  return min(slope / sqrt(h0 / length0), 2.3) * h0;
}
"""
open(p,'w').write(s)
sub(S+'frame.wgsl',[("""  // Its shore trains (water""","""  // How much of its swash still rises at each (64x64 4-bit texels: 1 on the beach, fading seaward).
  shore_swash: array<vec4<u32>, 128>,
  // Its shore trains (water""")])
p=S+'weather_surface.wgsl'; s=open(p).read()
i=s.index("fn shore_mask_at("); j=s.index("// How soaked a shore's damp band is")
s=s[:i]+"""// The seabed sea's beach at one texel of its maps: x the square root of its slope (0 where the sea does not reach),
// y how much of the swash rises there.
fn shore_beach_at(ix: i32, iz: i32) -> vec2<f32> {
  let k = u32(clamp(iz, 0, 63) * 64 + clamp(ix, 0, 63));
  let slopes = frame.shore_mask[k >> 4u][(k >> 2u) & 3u] >> ((k & 3u) * 8u);
  let rises = frame.shore_swash[k >> 5u][(k >> 3u) & 3u] >> ((k & 7u) * 4u);
  return vec2<f32>(vec2<u32>(slopes & 255u, rises & 15u)) / vec2<f32>(255.0, 15.0);
}

// The same at `xz` of its rectangle, bilinear.
fn shore_beach(xz: vec2<f32>, area: vec4<f32>) -> vec2<f32> {
  let span = max(area.zw - area.xy, vec2<f32>(1e-4));
  let uv = clamp((xz - area.xy) / span, vec2<f32>(0.0), vec2<f32>(1.0)) * 63.0;
  let i = vec2<i32>(floor(uv));
  let f = uv - floor(uv);
  let a = mix(shore_beach_at(i.x, i.y), shore_beach_at(i.x + 1, i.y), f.x);
  let b = mix(shore_beach_at(i.x, i.y + 1), shore_beach_at(i.x + 1, i.y + 1), f.x);
  return mix(a, b, f.y);
}

"""+s[j:]
i=s.index("// How much of a beach of `slope` at `at`"); j=s.index("// How wet the water's shores leave `p` (")
s=s[:i]+"""// How much of a beach of `slope` at `at` (m from its seabed's first sample), `h` over its sea's rest level, the swash
// has bared now: its level is the one the water is drawn at (water_waves.wgsl swash_at), so the film begins where the
// water ends. `rises` is how much of the swash rises there, `film` how high the trains' mean group runs up it.
fn swash_bared(at: vec2<f32>, h: f32, slope: f32, rises: f32, film: f32) -> f32 {
  // Their highest group runs 1.3 times as high at most, and back down a fifth of that.
  if (h > 1.3 * film) { return 1.0; }
  if (h < -0.26 * film - SHORE_EDGE) { return 0.0; }
  let trains = frame.shore_trains;
  let wg = train_wander(at);
  let level = rises * swash_run_up(slope, 2.0 * trains.y * wg.y, trains.x) * swash_level(trains.z + wg.x);
  return smoothstep(-SHORE_EDGE, 0.0, h - level);
}

"""+s[j:]
open(p,'w').write(s)
sub(p,[("""    var slope = 0.0;
    let beach = e.w < 1.5;
    if (beach) {
      let root = shore_coastal(p.xz, a);
      slope = root * root;
      film = swash_run_up(slope, 0.0, 2.0 *""","""    var beach = vec2<f32>(0.0);
    let masked = e.w < 1.5;
    if (masked) {
      beach = shore_beach(p.xz, a);
      film = swash_run_up(beach.x * beach.x, 2.0 *"""),
("min(10.0 * root, 1.0)","min(10.0 * beach.x, 1.0)"),
("    if (beach) { bared = swash_bared(p.xz - a.xy, h, slope, film); } else","    if (masked) { bared = swash_bared(p.xz - a.xy, h, beach.x * beach.x, beach.y, film); } else"),
])
p=W+'og-render/src/systems/water/shore.rs'; theirs(p)
sub(p,[("use glam::{Vec2, Vec3, Vec3Swizzles};\nuse og_env::ocean::{Ocean","use glam::{Vec2, Vec3, Vec3Swizzles, Vec4Swizzles};\nuse og_env::ocean::{Ocean")])
open('/tmp/fl/e8ok','w').write('1')
