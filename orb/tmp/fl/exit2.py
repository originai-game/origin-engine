p='crates/og-render-data/src/particles/cpu.rs'
s=open(p).read()
def r(a,b):
    global s
    assert s.count(a)==1,(s.count(a),a); s=s.replace(a,b)
r("collider.exit(before, *vel)","collider.exit(before, clear)")
r('''    let near = colliders.near(before, *pos);
    for collider in colliders.each.iter().chain(&near) {
        if let Some(''','''    // Those a sunk one may be put out into as well.
    let reach = Vec3::splat(2.0 * SUNK);
    let near = colliders.near(before.min(*pos) - reach, before.max(*pos) + reach);
    let clear = |p: Vec3| {
        let mut all = colliders.each.iter().chain(&near);
        all.all(|c| c.hit(p, p).is_none())
    };
    for collider in colliders.each.iter().chain(&near) {
        if let Some(''')
i=s.index("    /// Where a particle at `p` inside this collider and going"); j=s.index("        match self {\n            PreparedCollider::Box {",i)
s=s[:i]+'''    /// Where a particle at `p` inside this collider leaves it, and the
    /// outward normal there: by the nearest face, or if that is a box's or a
    /// hull's and leads into another solid, as beside the seam of two that
    /// make one floor, by the nearest within [`SUNK`] that is `clear`
    /// (`exit_collider` in particles_sim.wgsl).
    fn exit(&self, p: Vec3, clear: impl Fn(Vec3) -> bool) -> Option<(Vec3, Vec3)> {
        let n = self.hit(p, p)?;
        let mut best = (self.push_out(p).unwrap_or(p), n);
        let mut least = SUNK;
        // A face by its outward normal and how deep `p` is under it.
        let mut face = |n: Vec3, deep: f32| {
            if deep < least && clear(p + n * (deep + CLEAR)) {
                least = deep;
                best = (p + n * deep, n);
            }
        };
'''+s[j:]
r('''const SUNK: f32 = 2.0 * SHELL;
''','''const SUNK: f32 = 2.0 * SHELL;
/// How far off a face (m) it has to be clear of other solids to lead out.
const CLEAR: f32 = 1e-3;
''')
open(p,'w').write(s)
p='crates/og-render-data/shaders/particles_sim.wgsl'
s=open(p).read()
r("exit_collider(r, before, vel)","exit_collider(r, before, list)")
i=s.index("// Where a particle at `p` inside the collider of record"); j=s.index("struct Bounce {\n",i)
s=s[:i]+'''// How far off a face (m) it has to be clear of other solids to lead out.
const CLEAR: f32 = 1e-3;

fn clear_of_colliders(p: vec3<f32>, list: u32) -> bool {
  let l = collider_list(list);
  for (var k = 0u; k < l.x; k++) {
    if (push_collider(bitcast<u32>(collider_word(l.y + k)), p, 0.0).inside) { return false; }
  }
  return true;
}

// Where a particle at `p` inside the collider of record `r` leaves it
// (`exit` in particles/cpu.rs): by the nearest face, or if that is a box's or
// a hull's and leads into another solid, by the nearest within SUNK that is
// clear.
fn exit_collider(r: u32, p: vec3<f32>, list: u32) -> Hit {
  var h = push_collider(r, p, 0.0);
  let head = collider_record(r, 0u);
  let kind = bitcast<u32>(head.x);
  if (!h.inside || (kind != 3u && kind != 6u)) { return h; }
  let m0 = collider_record(r, 1u); let m1 = collider_record(r, 2u); let m2 = collider_record(r, 3u);
  let p4 = vec4<f32>(p, 1.0);
  let l = vec3<f32>(dot(m0, p4), dot(m1, p4), dot(m2, p4));
  let count = select(bitcast<u32>(head.z), 3u, kind == 3u);
  var least = SUNK;
  for (var j = 0u; j < count; j++) {
    var n = vec3<f32>(0.0);
    var deep = 0.0;
    if (kind == 3u) {
      let axis = collider_record(r, 2u + j);
      let q = dot(p - m0.xyz, axis.xyz);
      n = axis.xyz * select(-1.0, 1.0, q >= 0.0);
      deep = axis.w - abs(q);
    } else {
      let at = bitcast<u32>(head.y) + j * 4u;
      let plane = vec4<f32>(collider_word(at), collider_word(at + 1u), collider_word(at + 2u), collider_word(at + 3u));
      let wn = m0.xyz * plane.x + m1.xyz * plane.y + m2.xyz * plane.z;
      let long = max(length(wn), 1e-12);
      n = wn / long;
      deep = (plane.w - dot(plane.xyz, l)) / long;
    }
    if (deep < least && clear_of_colliders(p + n * (deep + CLEAR), list)) {
      least = deep;
      h = Hit(p + n * deep, n, true, true);
    }
  }
  return h;
}

'''+s[j:]
open(p,'w').write(s)
