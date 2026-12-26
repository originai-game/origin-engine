r='/home/user/workspace/repo/crates/og-render-data/shaders/'
p=r+'scene_colliders.wgsl'
s=open(p).read()
a="""    var best_d2 = eff_r * eff_r;
    var best_q = l;
    var best_face = vec3<f32>(0.0, 1.0, 0.0);
    var found = false;
"""
assert s.count(a)==1
s=s.replace(a,"""    var best_d2 = eff_r * eff_r;
    var best_q = l;
    // The nearest face's normal, and the cosine it sees `l` at. Faces
    // meeting at the nearest edge or corner are as near as one another:
    // the one seen most squarely tells the side.
    var best_face = vec3<f32>(0.0, 1.0, 0.0);
    var facing = 0.0;
    var found = false;
""")
a="      if (aabb_dist_sq(l, lo, hi) >= best_d2) { has_idx = false; continue; }\n"
assert s.count(a)==1
s=s.replace(a,"      if (aabb_dist_sq(l, lo, hi) > best_d2 * (1.0 + MESH_TIE)) { has_idx = false; continue; }\n")
a="""          if (d2 < best_d2) {
            best_d2 = d2;
            best_q = q;
            best_face = collider_unit(cross(b - a, c - a));
            found = true;
          }
"""
assert s.count(a)==1
s=s.replace(a,"""          if (d2 > best_d2 * (1.0 + MESH_TIE) || (!found && d2 >= best_d2)) { continue; }
          let face = collider_unit(cross(b - a, c - a));
          let sees = select(1.0, dot(d, face) / sqrt(max(d2, 1e-24)), d2 > 1e-12);
          if (d2 < best_d2 * (1.0 - MESH_TIE) || !found || abs(sees) > abs(facing)) {
            best_q = q;
            best_face = face;
            facing = sees;
            found = true;
          }
          best_d2 = min(best_d2, d2);
""")
a="""      let nl = select(best_face, collider_unit(d), dot(d, d) > 1e-12);
"""
assert s.count(a)==1
s=s.replace(a,"""      // Behind a face is inside, out through it. Past the rim of an open
      // sheet a point sees its face edge on, and is in the open.
      let away = select(best_face, collider_unit(d), dot(d, d) > 1e-12);
      let nl = select(away, -away, facing < -0.5);
""")
a="    // Local triangle mesh BVH: thin-shell thickness avoids zero-radius pass-through.\n"
assert s.count(a)==1
s=s.replace(a,"""    // Local triangle mesh BVH, solid behind its faces as physics' oriented
    // meshes are, but only as deep as it is searched: an open sheet has no
    // inside to tell a far point by. In front, a shell holds a point of no
    // radius off the face.
""")
s=s.replace("let eff_r = max(radius, 0.03) * inv_scale;","let eff_r = max(radius, MESH_SHELL) * inv_scale;")
a="const BVH_STACK: u32 = 32u;\n"
s=s.replace(a,a+"""// How far off a triangle mesh's faces a point is held at least (m), and the
// relative squared distance under which two faces are as near (particles/cpu.rs).
const MESH_SHELL: f32 = 0.03;
const MESH_TIE: f32 = 1e-5;
""",1)
a="""          let t = dot(e2, qv) * inv_det;
          if (t >= 0.0 && t <= best_t) {
            best_t = t;
            var nl = collider_unit(cross(e1, e2));
            if (dot(nl, rd) > 0.0) { nl = -nl; }
            best_n = nl;
"""
assert s.count(a)==1
s=s.replace(a,"""          let t = dot(e2, qv) * inv_det;
          if (t >= 0.0 && t <= best_t) {
            best_t = t;
            best_n = collider_unit(cross(e1, e2));
""")
a="          if (abs(det) < 1e-12) { continue; }\n"
assert s.count(a)==1
s=s.replace(a,"          // From behind (det under 0), the step leaves the solid.\n          if (det < 1e-12) { continue; }\n")
open(p,'w').write(s)
p=r+'particles_sim.wgsl'
s=open(p).read()
a="    if (kind != 7u && push_collider(r, before, 0.0).hit) { continue; }\n"
assert s.count(a)==1
s=s.replace(a,"""    // A mesh also pushes what rests in the shell before its faces: only
    // from behind them is it moved further than the shell.
    let inside = push_collider(r, before, 0.0);
    if (inside.hit && (kind != 7u || dot(inside.p - before, inside.n) > MESH_SHELL * 1.0001)) { continue; }
""")
open(p,'w').write(s)
