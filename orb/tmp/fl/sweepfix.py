def sub(p,a,b,n=1):
    s=open(p).read(); assert s.count(a)==n,(p,a[:50],s.count(a)); open(p,'w').write(s.replace(a,b))
C='crates/og-render-data/shaders/scene_colliders.wgsl'
s=open(C).read()
s=s.rstrip('\n')+'''

// `push_out` of a point that came from `before`: through a face on the way,
// it is put back over that face, however thin the solid or far the step. On
// its own a point past a plank is in the open, and one deep behind a mesh's
// faces is in no solid (`push_collider`).
fn push_out_from(before: vec3<f32>, p_in: vec3<f32>, radius: f32, list: u32) -> Pushed {
  var out = Pushed(p_in, vec3<f32>(0.0), false, vec3<f32>(0.0));
  let l = collider_list(list);
  for (var k = 0u; k < l.x; k++) {
    let r = bitcast<u32>(collider_word(l.y + k));
    var h = push_collider(r, out.p, radius);
    let step = out.p - before;
    // Pushed back the way it came, it has crossed nothing.
    if (!h.hit || dot(h.n, step) > 0.0) {
      let entry = sweep_collider(r, before, out.p);
      if (entry.hit && dot(entry.n, step) < 0.0 && !push_collider(r, before, 0.0).inside) {
        let over = dot(before + step * entry.t - out.p, entry.n) + radius;
        h = Hit(out.p + entry.n * over, entry.n, true, true);
      }
    }
    if (h.hit) {
      out = Pushed(h.p, h.n, true, collider_velocity(r, h.p));
    }
  }
  return out;
}
'''
open(C,'w').write(s)
D='crates/og-render-data/shaders/debris.wgsl'
sub(D,"        let hit = push_out(p, 0.0, list);\n","        let hit = push_out_from(x_prev + qrot(q_prev, local), p, 0.0, list);\n")
V='crates/og-render-data/shaders/visual_body.wgsl'
sub(V,"        let h = push_out(p, radius, body[COLLIDER_LIST]);\n        if h.hit {","        let h = push_out_from(state[at_prev(i)].xyz, p, radius, body[COLLIDER_LIST]);\n        if h.hit {")
