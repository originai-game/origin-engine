import re
p='crates/og-render-data/src/particles/cpu.rs'
s=open(p).read()
def r(a,b):
    global s
    assert s.count(a)==1,(s.count(a),a); s=s.replace(a,b)
r('''        if let Some(n) = collider.hit(before, before) {
            let out = collider.push_out(before).unwrap_or(before) - before;
''','''        if let Some((at, n)) = collider.exit(before, *vel) {
            let out = at - before;
''')
r('''/// A particle no deeper in a collider than this (m) has sunk into it: as deep
''','''impl PreparedCollider<'_> {
    /// Where a particle at `p` inside this collider and going at `vel` leaves
    /// it, and the outward normal there: by the nearest face, or of a box's or
    /// a hull's no farther than [`SUNK`] the one it goes against most. Beside
    /// a seam of two that make one floor the nearest leads into the seam
    /// (`exit_collider` in particles_sim.wgsl).
    fn exit(&self, p: Vec3, vel: Vec3) -> Option<(Vec3, Vec3)> {
        let n = self.hit(p, p)?;
        let mut best = (self.push_out(p).unwrap_or(p), n);
        // A face by its outward normal and how deep `p` is under it.
        let mut face = |n: Vec3, deep: f32| {
            if deep <= SUNK && vel.dot(n) < vel.dot(best.1) {
                best = (p + n * deep, n);
            }
        };
        match self {
            PreparedCollider::Box {
                inv,
                inv_t,
                half_extents,
                axes,
                ..
            } => {
                let l = inv.transform_point3(p);
                for k in 0..3 {
                    let side = if l[k] >= 0.0 { 1.0 } else { -1.0 };
                    let n = inv_t.transform_vector3(Vec3::AXES[k] * side);
                    let deep = (half_extents[k] - l[k].abs()) * axes[k];
                    face(n.normalize_or(Vec3::Y), deep);
                }
            }
            PreparedCollider::Solid {
                shape: SceneCollider::Convex { planes, .. },
                inv,
                inv_t,
                ..
            } => {
                let l = inv.transform_point3(p);
                for plane in planes.iter() {
                    let n = inv_t.transform_vector3(plane.truncate());
                    let long = n.length().max(1e-12);
                    face(n / long, (plane.w - plane.truncate().dot(l)) / long);
                }
            }
            _ => {}
        }
        Some(best)
    }
}

/// A particle no deeper in a collider than this (m) has sunk into it: as deep
''')
r('''            let met = collide(colliders, c, from, &mut at, &mut v, dt);
            if met.0 {
''','''            let to = at;
            let met = collide(colliders, c, from, &mut at, &mut v, dt);
            if met.0 || at != to {
''')
i=s.index("    if touched {\n        let dies"); j=s.index("    impact\n}",i)
s=s[:i]+'''    let dies = touched && e.collision.is_some_and(|c| c.die);
    p.pos_age = pos.extend(if dies { p.vel_life[3] } else { age }).to_array();
    p.vel_life = vel.extend(p.vel_life[3]).to_array();
'''+s[j:]
open(p,'w').write(s)
p='crates/og-render-data/shaders/particles_sim.wgsl'
s=open(p).read()
r('''    let sunk = push_collider(r, before, 0.0);
''','''    let sunk = exit_collider(r, before, vel);
''')
r('''  if (!b.touched) { return still; }
  let back = affine_inverse(m);
  return Bounce((back * vec4<f32>(b.pos, 1.0)).xyz, (back * vec4<f32>(b.vel, 0.0)).xyz, true, b.impact);
''','''  if (!b.touched && all(b.pos == w_pos)) { return still; }
  let back = affine_inverse(m);
  return Bounce((back * vec4<f32>(b.pos, 1.0)).xyz, (back * vec4<f32>(b.vel, 0.0)).xyz, b.touched, b.impact);
''')
r('''  if (!b.touched) { return StepOut(p, false); }
  var o = p;
  o.pos_age = vec4<f32>(b.pos, select(age, p.vel_life.w, sim_entries[ei].counts.w > 0.5));
''','''  var o = p;
  o.pos_age = vec4<f32>(b.pos, select(age, p.vel_life.w, b.touched && sim_entries[ei].counts.w > 0.5));
''')
r('''struct Bounce {
  pos''','''// Where a particle at `p` inside the collider of record `r` and going at
// `vel` leaves it (`exit` in particles/cpu.rs): by the nearest face, or of a
// box's or a hull's no farther than SUNK the one it goes against most.
fn exit_collider(r: u32, p: vec3<f32>, vel: vec3<f32>) -> Hit {
  var h = push_collider(r, p, 0.0);
  if (!h.inside) { return h; }
  let head = collider_record(r, 0u);
  let kind = bitcast<u32>(head.x);
  if (kind == 3u) {
    let d = p - collider_record(r, 1u).xyz;
    for (var k = 0u; k < 3u; k++) {
      let axis = collider_record(r, 2u + k);
      let q = dot(d, axis.xyz);
      let n = axis.xyz * select(-1.0, 1.0, q >= 0.0);
      let deep = axis.w - abs(q);
      if (deep <= SUNK && dot(vel, n) < dot(vel, h.n)) { h = Hit(p + n * deep, n, true, true); }
    }
  } else if (kind == 6u) {
    let m0 = collider_record(r, 1u); let m1 = collider_record(r, 2u); let m2 = collider_record(r, 3u);
    let p4 = vec4<f32>(p, 1.0);
    let l = vec3<f32>(dot(m0, p4), dot(m1, p4), dot(m2, p4));
    let count = bitcast<u32>(head.z);
    let base = bitcast<u32>(head.y);
    for (var j = 0u; j < count; j++) {
      let at = base + j * 4u;
      let plane = vec4<f32>(collider_word(at), collider_word(at + 1u), collider_word(at + 2u), collider_word(at + 3u));
      let wn = m0.xyz * plane.x + m1.xyz * plane.y + m2.xyz * plane.z;
      let long = max(length(wn), 1e-12);
      let deep = (plane.w - dot(plane.xyz, l)) / long;
      let n = wn / long;
      if (deep <= SUNK && dot(vel, n) < dot(vel, h.n)) { h = Hit(p + n * deep, n, true, true); }
    }
  }
  return h;
}

struct Bounce {
  pos''')
open(p,'w').write(s)
