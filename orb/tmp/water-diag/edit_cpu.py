p='/home/user/workspace/repo/crates/og-render-data/src/particles/cpu.rs'
s=open(p).read()
# hit
i=s.index("            PreparedCollider::TriMesh {\n                inv,\n                inv_t,\n                positions,\n                indices,\n                nodes,\n                order,\n                inv_scale,")
j=s.index("    /// Analytic segment sweep from `from` to `to`")
s=s[:i]+"""            PreparedCollider::TriMesh { inv, inv_t, .. } => {
                let (_, n, behind) = self.surface(inv.transform_point3(p))?;
                // In front of a face, within the shell a particle rests on,
                // is not inside: only a step that ends there meets it.
                (behind || from != p)
                    .then(|| inv_t.transform_vector3(n).normalize_or(Vec3::Y))
            }
        }
    }

    /// The triangle mesh near `l` (its own space): the nearest point within
    /// [`SHELL`], the outward normal there and whether `l` is behind the
    /// face. A mesh is solid behind its faces, as physics' oriented meshes
    /// are, but no deeper than the shell: an open sheet has no inside to
    /// tell a far point by (`mesh_surface` in scene_colliders.wgsl).
    fn surface(&self, l: Vec3) -> Option<(Vec3, Vec3, bool)> {
        let PreparedCollider::TriMesh {
            positions,
            indices,
            nodes,
            order,
            inv_scale,
            ..
        } = self
        else {
            return None;
        };
        if nodes.is_empty() {
            return None;
        }
        // Faces meeting at the nearest edge or corner are as near as one
        // another: the one seen most squarely tells the side.
        const TIE: f32 = 1e-5;
        let reach = SHELL * *inv_scale;
        let mut best_d2 = reach * reach;
        let mut best: Option<(Vec3, Vec3, f32)> = None;
        let mut stack = og_core::bvh::TraversalStack::with_root(0);
        while let Some(idx) = stack.pop() {
            let node = nodes[idx as usize];
            if point_aabb_dist_sq(l, node.min, node.max) > best_d2 * (1.0 + TIE) {
                continue;
            }
            if node.count == 0 {
                stack.push(node.first);
                stack.push(idx + 1);
                continue;
            }
            let start = node.first as usize;
            for &tri in &order[start..start + node.count as usize] {
                let c = indices[tri as usize].map(|i| positions[i as usize]);
                let q = og_core::bvh::closest_on_triangle(&c, l).0;
                let d = l - q;
                let d2 = d.length_squared();
                if d2 > best_d2 * (1.0 + TIE) || (best.is_none() && d2 >= best_d2) {
                    continue;
                }
                let face = (c[1] - c[0]).cross(c[2] - c[0]).normalize_or(Vec3::Y);
                let facing = if d2 > 1e-12 { d.dot(face) / d2.sqrt() } else { 1.0 };
                if d2 < best_d2 * (1.0 - TIE)
                    || best.is_none_or(|(_, _, f)| facing.abs() > f.abs())
                {
                    let n = if d2 > 1e-12 { d / d2.sqrt() } else { face };
                    best = Some((q, n, facing));
                }
                best_d2 = best_d2.min(d2);
            }
        }
        let (q, n, facing) = best?;
        // Past the rim of an open sheet a point sees its face edge on.
        let behind = facing < -0.5;
        Some((q, if behind { -n } else { n }, behind))
    }

"""+s[j:]
# push_out
i=s.index("            PreparedCollider::TriMesh {\n                transform,\n                inv,\n                positions,")
j=s.index("/// The collision response of a step from `before` to `pos`")
s=s[:i]+"""            PreparedCollider::TriMesh {
                transform,
                inv,
                inv_scale,
                ..
            } => {
                let (q, n, _) = self.surface(inv.transform_point3(p))?;
                Some(transform.transform_point3(q + n * (SHELL * *inv_scale)))
            }
        }
    }
}

"""+s[j:]
# sweep: front faces only
a="""                                best_t = t;
                                let mut n = (c[1] - c[0]).cross(c[2] - c[0]).normalize_or(Vec3::Y);
                                if n.dot(rd) > 0.0 {
                                    n = -n;
                                }
                                best_n = Some(n);
"""
assert s.count(a)==1
s=s.replace(a,"""                                best_t = t;
                                best_n = Some(n);
""")
a="""                            if let Some((t, _, _)) = og_core::bvh::triangle(&c, ro, rd)
                                && t <= best_t
"""
assert s.count(a)==1
s=s.replace(a,"""                            // From behind, the step leaves the solid.
                            let n = (c[1] - c[0]).cross(c[2] - c[0]).normalize_or(Vec3::Y);
                            if n.dot(rd) >= 0.0 {
                                continue;
                            }
                            if let Some((t, _, _)) = og_core::bvh::triangle(&c, ro, rd)
                                && t <= best_t
""")
a="fn point_aabb_dist_sq("
s=s.replace(a,"""/// How far off a triangle mesh's faces a point is held, and how far behind
/// one it is still inside (m).
const SHELL: f32 = 0.03;

"""+a,1)
s=s.replace("""    /// A triangle mesh placed by `transform` with a local-space SAH BVH.
""","""    /// A triangle mesh placed by `transform` with a local-space SAH BVH:
    /// solid behind its faces (counter-clockwise from outside), open or
    /// closed.
""",1)
open(p,'w').write(s)
