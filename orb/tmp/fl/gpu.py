def edit(p, reps):
    s=open(p).read()
    for a,b in reps:
        assert s.count(a)==1,(p,s.count(a),a); s=s.replace(a,b)
    open(p,'w').write(s)
edit('crates/og-render-data/shaders/scene_colliders.wgsl',[
('''// A list's record count (0 for none)''','''// Where the point of the collider of record `r` that was at `p` `seconds` ago
// is now (`ColliderMotion::carry` in particles/cpu.rs).
fn collider_carried(r: u32, p: vec3<f32>, seconds: f32) -> vec3<f32> {
  let at = bitcast<u32>(colliders[0].z) + r * 3u;
  let about = colliders[at].xyz;
  let linear = colliders[at + 1u].xyz;
  let angular = colliders[at + 2u].xyz;
  let d = p - (about - linear * seconds);
  let spin = length(angular);
  if (spin == 0.0) { return about + d; }
  let axis = angular / spin;
  let c = cos(spin * seconds);
  return about + d * c + cross(axis, d) * sin(spin * seconds) + axis * (dot(axis, d) * (1.0 - c));
}

// The farthest a surface that sweeps over a point in a step takes it (m), and
// how far off a surface a point is held there (`CARRY` and `skin` in
// particles/cpu.rs).
const COLLIDER_CARRY: f32 = 1.0;
fn collider_skin(at: vec3<f32>) -> f32 {
  let a = abs(at);
  return max(max(a.x, max(a.y, a.z)) * 4.7683716e-7, 1e-3);
}

// Where a point at `p` is after the colliders of `list` have moved for
// `seconds` and before it does itself: on the surface that swept over it
// (`carry` and `Prepared::passed` in particles/cpu.rs). One inside a solid all
// along, or behind an open sheet, is let go.
fn carried_by_colliders(p: vec3<f32>, list: u32, seconds: f32) -> vec3<f32> {
  let table = bitcast<u32>(colliders[0].z);
  if (table == 0u || seconds <= 0.0) { return p; }
  let l = collider_list(list);
  var most = 0.0;
  var out = p;
  var normal = vec3<f32>(0.0);
  for (var k = 0u; k < l.x; k++) {
    let r = bitcast<u32>(collider_word(l.y + k));
    let at = table + r * 3u;
    if (all(colliders[at + 1u].xyz == vec3<f32>(0.0)) && all(colliders[at + 2u].xyz == vec3<f32>(0.0))) { continue; }
    let start = collider_carried(r, p, seconds);
    if (push_collider(r, start, 0.0).inside) { continue; }
    let sw = sweep_collider(r, start, p);
    if (!sw.hit) { continue; }
    let to = start + (p - start) * sw.t;
    let far = length(to - p);
    if (far > most) {
      most = far;
      out = to;
      normal = sw.n;
    }
  }
  if (most == 0.0 || most > COLLIDER_CARRY) { return p; }
  return out + normal * collider_skin(out);
}

// A list's record count (0 for none)'''),
])
p='crates/og-render-data/shaders/particles_sim.wgsl'
s=open(p).read()
i=s.index("// `SUNK` in particles/cpu.rs."); j=s.index("struct Bounce {\n",i)
s=s[:i]+s[j:]
i=s.index("// A step from `before` to `pos` at `vel` against the colliders of `list`"); j=s.index("// A world step from `before` to `pos` at `vel` against the depth prepass")
s=s[:i]+'''// A step from `before` to `pos` at `vel` against the colliders of `list`
// (`collide` in particles/cpu.rs, the contract): the earliest collider the
// segment enters from outside bounces it (one it started inside lets it
// leave, the others still meet it), then it is held out of every collider.
fn bounce_off_colliders(list: u32, col: vec4<f32>, before: vec3<f32>, pos: vec3<f32>, vel: vec3<f32>, dt: f32) -> Bounce {
  let way = pos - before;
  let far = length(way);
  if (far <= 1.1920929e-7) { return Bounce(pos, vel, false, false); }
  let skin = collider_skin(before);
  // One that would end within the skin has come to the surface.
  let reach = (far + skin) / far;
  let end = before + way * reach;
  let l = collider_list(list);
  var best_t = 2.0;
  var best_n = vec3<f32>(0.0);
  var hit_any = false;
  for (var k = 0u; k < l.x; k++) {
    let r = bitcast<u32>(collider_word(l.y + k));
    let kind = bitcast<u32>(collider_record(r, 0u).x);
    if (push_collider(r, before, 0.0).inside) { continue; }
    var sw = sweep_collider(r, before, end);
    if (!sw.hit) {
      let h = push_collider(r, end, 0.0);
      if (h.hit) {
        var n = h.n;
        if (kind == 3u) { n = box_entry_normal(r, before); }
        sw = SweepHit(1.0, n, true);
      }
    }
    let t = min(sw.t * reach, 1.0);
    if (sw.hit && dot(vel, sw.n) < 0.0 && t < best_t) {
      best_t = t;
      best_n = sw.n;
      hit_any = true;
    }
  }
  if (!hit_any) { return Bounce(pos, vel, false, false); }
  let vn = dot(vel, best_n);
  let normal_part = best_n * vn;
  let v = (vel - normal_part) * (1.0 - col.z) - normal_part * col.y;
  var p = before + way * best_t + best_n * skin + v * (dt * (1.0 - best_t));
  for (var k = 0u; k < l.x; k++) {
    let h = push_collider(bitcast<u32>(collider_word(l.y + k)), p, 0.0);
    if (h.hit) { p = h.p + h.n * skin; }
  }
  return Bounce(p, v, true, (-vn) > IMPACT_SPEED);
}

'''+s[j:]
def r(a,b):
    global s
    assert s.count(a)==1,(s.count(a),a); s=s.replace(a,b)
r("// x: depth on, y: bounce, z: friction, w: colliders on","// x: 1 depth, 2 colliders, y: bounce, z: friction, w: the seconds its colliders have moved since the step before")
r("  if (col.w <= 0.5 && col.x <= 0.5) { return still; }","  if (col.x == 0.0) { return still; }")
r("  if (col.w > 0.5) {\n    b = bounce","  if (col.x == 2.0) {\n    b = bounce")
r("  if (!b.touched && all(b.pos == pos)) { return still; }","  if (!b.touched) { return still; }")
r('''(b.vel, 0.0)).xyz, b.touched, b.impact);
''','''(b.vel, 0.0)).xyz, true, b.impact);
''')
r('''fn integrate(ei: u32, p: Particle) -> Step {
''','''// `carried` in particles/cpu.rs: where a particle at `p` is after what it
// collides with has moved for `seconds`.
fn carried(ei: u32, p: vec3<f32>, seconds: f32) -> vec3<f32> {
  if (sim_entries[ei].collision.x != 2.0 || seconds <= 0.0) { return p; }
  let list = sim_entries[ei].info.z;
  if (sim_entries[ei].ranges2.z <= 0.5) { return carried_by_colliders(p, list, seconds); }
  let m = sim_entries[ei].transform;
  if (determinant(mat3x3<f32>(m[0].xyz, m[1].xyz, m[2].xyz)) == 0.0) { return p; }
  let at = (m * vec4<f32>(p, 1.0)).xyz;
  let to = carried_by_colliders(at, list, seconds);
  if (all(to == at)) { return p; }
  return (affine_inverse(m) * vec4<f32>(to, 1.0)).xyz;
}

fn integrate(ei: u32, p: Particle) -> Step {
''')
r('''      // One born within the step has come its way since (`arrive` in cpu.rs).
      var way = Step(p.pos_age.xyz - p.vel_life.xyz * p.pos_age.w, p.pos_age.xyz, p.vel_life.xyz, p.pos_age.w);
      if (!born) { way = integrate(ei, p); }
''','''      // One born within the step has come its way since (`arrive` in cpu.rs).
      let since = select(sim_entries[ei].ranges2.w, p.pos_age.w, born);
      let start = select(before_pos, before_pos - p.vel_life.xyz * since, born);
      let share = select(1.0, since / max(sim_entries[ei].ranges2.w, 1e-9), born);
      let from = carried(ei, start, sim_entries[ei].collision.w * share);
      p.pos_age = vec4<f32>(before_pos + (from - start), p.pos_age.w);
      var way = Step(from, p.pos_age.xyz, p.vel_life.xyz, since);
      if (!born) { way = integrate(ei, p); }
''')
open(p,'w').write(s)
edit('crates/og-render/src/particles/particles_gpu/prepare.rs',[
('''                let (lists, _) =
                    self.colliders
                        .write(device, queue, &scene.world.colliders, &[], &bounds);
''','''                let (lists, _) = self.colliders.write(
                    device,
                    queue,
                    &scene.world.colliders,
                    &scene.world.collider_motion,
                    &bounds,
                );
'''),
("                        g.collision[3] = 1.0;\n","                        g.collision[0] = 2.0;\n"),
])
edit('crates/og-render/src/systems/destruction/debris.rs',[
('''            let (lists, _) =
                gpu.colliders
                    .write(device, queue, &scene.world.colliders, &[], &bounds);
''','''            let (lists, _) = gpu.colliders.write(
                device,
                queue,
                &scene.world.colliders,
                &scene.world.collider_motion,
                &bounds,
            );
'''),
])
edit('crates/og-render-data/shaders/debris.wgsl',[
('''  for (var t = 0u; t < ticks; t++) {
    if ((flags &''','''  // What stands about it stands where it is now in every tick: on the first it
  // is taken along by what has swept over it (`carry` in particles/cpu.rs).
  if (!first_seen && ticks > 0u && (flags & GONE) == 0u) {
    var most = vec3<f32>(0.0);
    for (var k = 0u; k < n_points; k++) {
      let p = x + qrot(q, hull[i * POINTS + k].xyz * b.scale.xyz);
      let by = carried_by_colliders(p, list, params.step.y * f32(ticks)) - p;
      if (dot(by, by) > dot(most, most)) { most = by; }
    }
    if (any(most != vec3<f32>(0.0))) {
      x += most;
      flags = flags & (~ASLEEP);
      still = 0.0;
    }
  }
  for (var t = 0u; t < ticks; t++) {
    if ((flags &'''),
])
