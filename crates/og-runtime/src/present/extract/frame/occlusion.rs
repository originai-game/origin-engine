//! The drawn eye, including the virtual-camera blend, decides what obscures
//! the subject. Never rewrite a shared material or a simulation visibility bit.
use super::*;
use crate::host::wire::record;
use crate::present::camera_presentation::shot_blend;
use crate::present::geometry::mesh_bounds;
use og_core::math::closest_on_segment;

/// What a frame's passes over the finished list put on an instance: its
/// sightlines, what lies on it of itself (`weathered::apply`) and what an
/// effect does to it (`crate::present::vfx`'s `Bodies`).
pub(crate) type Touch = (u8, u16, u32);

struct Subject {
    entity: u64,
    shot: u64,
    target: Vec3,
    fade: bool,
    radius: f32,
    hide: f32,
}

pub(super) fn apply(
    world: &World,
    rs: &mut RenderState,
    h: &mut Hierarchy,
    keys: &[(u64, u32)],
    touched: &mut Vec<(u32, Touch)>,
) {
    let layouts = &rs.draw.views;
    let orbit = read_rows::<record::OrbitCamera>(world, layouts.orbit.as_ref());
    let follow = read_rows::<record::FollowCamera>(world, layouts.follow.as_ref());
    let subjects = orbit
        .into_iter()
        .filter(|(_, c)| c.primed && (c.occlude_fade || c.hide_within > 0.0))
        .map(|(entity, c)| Subject {
            entity,
            shot: c.vcam,
            target: c.eased,
            fade: c.occlude_fade,
            radius: c.occlude_radius,
            hide: c.hide_within,
        })
        .chain(
            follow
                .into_iter()
                .filter(|(_, c)| c.primed && (c.occlude_fade || c.hide_within > 0.0))
                .map(|(entity, c)| Subject {
                    entity,
                    shot: c.vcam,
                    target: h.world_of(entity).w_axis.truncate() + c.look_offset + c.focus_offset,
                    fade: c.occlude_fade,
                    radius: c.occlude_radius,
                    hide: c.hide_within,
                }),
        )
        .collect::<Vec<_>>();
    if subjects.is_empty() {
        return;
    }
    let posed: IdMap<u32, u64> = rs.atmo.palettes.iter().map(|(e, p)| (*p, *e)).collect();
    let (brain, blend) = shot_blend(world);
    let eye = rs.scene.frame.camera.position;
    for s in subjects {
        let (slot, weight) = match &brain {
            Some(b) if b.live != 0 && s.shot == b.live => (0, blend),
            Some(b) if b.from != 0 && s.shot == b.from => (1, 1.0 - blend),
            Some(b) if b.live != 0 => continue,
            _ if s.shot == 0 => (0, 1.0),
            _ => continue,
        };
        let lines = &mut rs.scene.frame.sightlines;
        if weight <= 0.0 || lines[slot][3] > 0.0 {
            continue;
        }
        lines[slot] = (s.target - eye).extend(weight.min(1.0)).to_array();
        lines[2][slot] = s.radius;
        lines[2][2] = 1.0;
        let near = eye.distance(s.target) < s.hide;
        let ray = if s.fade {
            geometry::Sightline::new(eye, s.target)
        } else {
            None
        };
        if near {
            let hidden: std::collections::HashSet<_> = rs
                .atmo
                .palettes
                .iter()
                .filter_map(|(&entity, &palette)| h.descends(entity, s.entity).then_some(palette))
                .collect();
            for inst in &mut rs.scene.objects.skinned_instances {
                if inst.baked.is_none() && hidden.contains(&inst.palette) {
                    inst.fx.sightlines |= 4;
                }
            }
        }
        if s.fade {
            for i in 0..rs.scene.objects.skinned_instances.len() {
                let inst = &rs.scene.objects.skinned_instances[i];
                let (mesh, transform) = (inst.mesh, inst.transform);
                if inst.baked.is_none()
                    && let Some(&e) = posed.get(&inst.palette)
                    && h.descends(e, s.entity)
                {
                    continue;
                }
                let Some(bounds) = mesh_bounds(rs, mesh) else {
                    continue;
                };
                let share = figure_share(eye, s.target, s.radius, transform, bounds) * weight;
                let fx = &mut rs.scene.objects.skinned_instances[i].fx;
                fx.reveal = fx.reveal.min(1.0 - FIGURE_FADE * share.min(1.0));
            }
            fade_crowds(rs, eye, s.target, s.radius, weight);
        }
        if !near && ray.is_none() {
            continue;
        }
        for (i, &(entity, _)) in keys.iter().enumerate() {
            let inst = rs.scene.objects.instances[i];
            let subject = h.descends(entity, s.entity);
            let mask = if subject && near {
                4
            } else if let Some(ray) = &ray
                && !subject
                && ray.hits(
                    &mut rs.geo,
                    TickMeshes {
                        scene: &rs.scene,
                        next: &rs.deferred_meshes,
                    },
                    inst.mesh,
                    inst.transform,
                )
            {
                1 << slot
            } else {
                continue;
            };
            rs.scene.objects.instances[i].fx.sightlines |= mask;
            touched.push((
                i as u32,
                (rs.scene.objects.instances[i].fx.sightlines, 0, 0),
            ));
        }
    }
}

/// Crowd members in the way go as figures do, each in a crowd of its own
/// kind apart: those that stay whole keep the pipelines that cut nothing.
fn fade_crowds(rs: &mut RenderState, eye: Vec3, target: Vec3, opening: f32, weight: f32) {
    for c in 0..rs.scene.objects.crowds.len() {
        let meshes: Vec<_> = rs.scene.objects.crowds[c]
            .parts
            .iter()
            .filter_map(|p| p.levels.first().copied())
            .collect();
        let Some(bounds) = meshes
            .into_iter()
            .filter_map(|m| mesh_bounds(rs, m))
            .reduce(|(lo, hi), (l, h)| (lo.min(l), hi.max(h)))
        else {
            continue;
        };
        let crowd = &mut rs.scene.objects.crowds[c];
        let mut faded = Vec::new();
        crowd.members.retain_mut(|m| {
            let share = figure_share(eye, target, opening, m.transform, bounds) * weight;
            if share > 0.0 {
                m.fx.reveal = m.fx.reveal.min(1.0 - FIGURE_FADE * share.min(1.0));
                faded.push(*m);
            }
            share <= 0.0
        });
        if !faded.is_empty() {
            let apart = og_render::Crowd {
                parts: crowd.parts.clone(),
                errors: crowd.errors.clone(),
                // Near enough to hide the subject, none is drawn as a card.
                impostor: None,
                members: faded,
                ..*crowd
            };
            rs.scene.objects.crowds.push(apart);
        }
    }
}

/// How much of a character in the way goes: it stays a shade of itself, for
/// whoever is there can still strike.
const FIGURE_FADE: f32 = 0.8;

/// How far a posed character hides `target` from `eye`, 0 to 1. Its body is
/// its upright middle at rest, and it goes as one: an opening cut in it would
/// leave loose limbs. Who stands where the target does hides nothing.
fn figure_share(
    eye: Vec3,
    target: Vec3,
    opening: f32,
    transform: Mat4,
    (lo, hi): (Vec3, Vec3),
) -> f32 {
    let (middle, half) = ((lo + hi) * 0.5, (hi - lo) * 0.5);
    let at = |k: f32| transform.transform_point3(middle + Vec3::Y * half.y * k);
    let (foot, head) = (at(-1.0), at(1.0));
    let body = foot.distance(head) * 0.2;
    if closest_on_segment(target, foot, head).distance(target) < body {
        return 0.0;
    }
    let sight = target - eye;
    let run = sight.length().max(1e-4);
    (0..=4)
        .map(|i| {
            let p = foot.lerp(head, i as f32 / 4.0);
            let on = closest_on_segment(p, eye, target);
            let clear = (opening * (on.distance(eye) / run)).max(body * 0.5);
            let aside = ((p.distance(on) - body) / clear.max(1e-4)).clamp(0.0, 1.0);
            // The nearer to the target's own depth, the less of it is in front.
            let before = (target - p).dot(sight) / run;
            (1.0 - aside) * (before / body.max(1e-4)).clamp(0.0, 1.0)
        })
        .fold(0.0, f32::max)
}

/// The touches in the instances' order, one an instance.
pub(super) fn merge(touched: &mut Vec<(u32, Touch)>) {
    if touched.len() > 1 {
        og_core::sort::sort_by_key(touched, |&(i, _)| i);
        let mut write = 0usize;
        for read in 1..touched.len() {
            if touched[read].0 == touched[write].0 {
                let (sightlines, worn, body) = touched[read].1;
                touched[write].1.0 |= sightlines;
                touched[write].1.1 |= worn;
                touched[write].1.2 |= body;
            } else {
                write += 1;
                touched[write] = touched[read];
            }
        }
        touched.truncate(write + 1);
    }
}

/// Preserves `kept.list` and `kept.count`, appending rigid instance indices
/// whose [`Touch`] changed from the previous frame into `dirty`.
pub(super) fn clamp_kept_for_touched(
    kept: &mut og_render::KeptInstances,
    dirty: &mut Vec<u32>,
    prev_list: u64,
    prev: &[(u32, Touch)],
    cur: &[(u32, Touch)],
) {
    if kept.from == 0 {
        return;
    }
    if prev_list != kept.from {
        kept.count = 0;
        dirty.clear();
        return;
    }
    let before = dirty.len();
    let mut p = 0;
    let mut c = 0;
    while p < prev.len() && c < cur.len() {
        if prev[p] == cur[c] {
            p += 1;
            c += 1;
            continue;
        }
        if prev[p].0 < cur[c].0 {
            if (prev[p].0 as usize) < kept.count {
                dirty.push(prev[p].0);
            }
            p += 1;
        } else if cur[c].0 < prev[p].0 {
            if (cur[c].0 as usize) < kept.count {
                dirty.push(cur[c].0);
            }
            c += 1;
        } else {
            if (prev[p].0 as usize) < kept.count {
                dirty.push(prev[p].0);
            }
            p += 1;
            c += 1;
        }
    }
    while p < prev.len() {
        if (prev[p].0 as usize) < kept.count {
            dirty.push(prev[p].0);
        }
        p += 1;
    }
    while c < cur.len() {
        if (cur[c].0 as usize) < kept.count {
            dirty.push(cur[c].0);
        }
        c += 1;
    }
    if dirty.len() > before {
        og_core::sort::sort(dirty);
        dirty.dedup();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kept(list: u64, from: u64, count: usize) -> og_render::KeptInstances {
        og_render::KeptInstances {
            list,
            from,
            count,
            still: true,
        }
    }

    #[test]
    fn clamp_kept_for_touched_preserves_prefix_and_marks_dirty() {
        // Identical fades keep full count, list, and empty dirty list.
        let mut k = kept(10, 9, 100);
        let mut dirty = Vec::new();
        clamp_kept_for_touched(
            &mut k,
            &mut dirty,
            9,
            &[(5, (1, 0, 0)), (20, (2, 0, 0))],
            &[(5, (1, 0, 0)), (20, (2, 0, 0))],
        );
        assert_eq!(k.list, 10);
        assert_eq!(k.count, 100);
        assert!(dirty.is_empty());

        // Added fade at index 12 keeps full count and marks only 12 dirty.
        let mut k = kept(10, 9, 100);
        let mut dirty = Vec::new();
        clamp_kept_for_touched(
            &mut k,
            &mut dirty,
            9,
            &[(5, (1, 0, 0)), (20, (2, 0, 0))],
            &[(5, (1, 0, 0)), (12, (1, 0, 0)), (20, (2, 0, 0))],
        );
        assert_eq!(k.list, 10);
        assert_eq!(k.count, 100);
        assert_eq!(dirty, vec![12]);

        // Removed fade at index 5 marks only 5 dirty and merges with existing dirty.
        let mut k = kept(10, 9, 100);
        let mut dirty = vec![12, 5];
        clamp_kept_for_touched(
            &mut k,
            &mut dirty,
            9,
            &[(5, (1, 0, 0)), (20, (2, 0, 0))],
            &[(20, (2, 0, 0))],
        );
        assert_eq!(k.list, 10);
        assert_eq!(k.count, 100);
        assert_eq!(dirty, vec![5, 12]);

        // Changed mask at index 20 marks only 20 dirty; indices >= count are ignored.
        let mut k = kept(10, 9, 100);
        let mut dirty = Vec::new();
        clamp_kept_for_touched(
            &mut k,
            &mut dirty,
            9,
            &[(5, (1, 0, 0)), (20, (2, 0, 0))],
            &[(5, (1, 0, 0)), (20, (3, 0, 0)), (120, (1, 0, 0))],
        );
        assert_eq!(k.list, 10);
        assert_eq!(k.count, 100);
        assert_eq!(dirty, vec![20]);

        // Mismatched prev_list resets count to 0 and clears dirty while keeping list intact.
        let mut k = kept(10, 9, 100);
        let mut dirty = vec![3];
        clamp_kept_for_touched(&mut k, &mut dirty, 8, &[(5, (1, 0, 0))], &[(5, (1, 0, 0))]);
        assert_eq!(k.list, 10);
        assert_eq!(k.count, 0);
        assert!(dirty.is_empty());
    }

    #[test]
    fn a_figure_on_the_sightline_goes_whole_and_no_other_does() {
        let (eye, target) = (Vec3::new(0.0, 2.0, 5.0), Vec3::new(0.0, 1.5, 0.0));
        let man = (Vec3::new(-0.8, 0.0, -0.2), Vec3::new(0.8, 1.9, 0.2));
        let at = |x: f32, z: f32, opening: f32| {
            let stands = Mat4::from_translation(Vec3::new(x, 0.0, z));
            figure_share(eye, target, opening, stands, man)
        };
        assert_eq!(at(0.0, 2.0, 0.0), 1.0, "between the eye and the subject");
        assert_eq!(at(1.2, 2.0, 0.0), 0.0, "an arm's reach to the side");
        let share = at(0.7, 1.0, 1.0);
        assert!(share > 0.0 && share < 1.0, "at the opening's edge {share}");
        assert_eq!(at(0.0, -2.0, 0.0), 0.0, "behind the subject");
        assert_eq!(at(0.0, 0.1, 0.0), 0.0, "where the subject stands");
        let giant = (man.0 * 2.5, man.1 * 2.5);
        let stands = Mat4::from_translation(Vec3::new(0.0, 0.0, -2.0));
        let share = figure_share(eye, target, 1.0, stands, giant);
        assert_eq!(share, 0.0, "a giant close behind the subject");
        let share = at(0.5, 2.0, 0.0);
        assert!(share > 0.0 && share < 1.0, "{share}");
    }
    #[test]
    fn a_crowd_member_on_the_sightline_fades_apart_from_its_crowd() {
        let mut rs = RenderState::new(serde_json::json!({}));
        let corner = |position| og_render::Vertex {
            position,
            ..Default::default()
        };
        let mesh = rs.scene.add_mesh(og_render::MeshData {
            vertices: vec![corner([-0.3, -0.9, -0.2]), corner([0.3, 0.9, 0.2])],
            indices: vec![0, 1, 0],
        });
        let material = rs.scene.add_standard_material(Default::default());
        let member = |x: f32, z: f32| {
            og_render::CrowdMember::new(Mat4::from_translation(Vec3::new(x, 0.9, z)), 0, 0.0)
        };
        rs.scene.objects.crowds.push(og_render::Crowd {
            parts: vec![og_render::CrowdPart {
                levels: vec![mesh],
                material,
                level_materials: Vec::new(),
            }],
            members: vec![member(3.0, 2.0), member(0.0, 2.0), member(0.0, -2.0)],
            ..Default::default()
        });
        let (eye, target) = (Vec3::new(0.0, 2.0, 5.0), Vec3::new(0.0, 1.5, 0.0));
        fade_crowds(&mut rs, eye, target, 0.0, 1.0);
        let shown = |c: &og_render::Crowd| -> Vec<(f32, f32)> {
            let at = |m: &og_render::CrowdMember| (m.transform.w_axis.x, m.transform.w_axis.z);
            c.members.iter().map(at).collect()
        };
        let [whole, faded] = &rs.scene.objects.crowds[..] else {
            panic!("the faded one is drawn apart");
        };
        assert_eq!(shown(whole), [(3.0, 2.0), (0.0, -2.0)]);
        assert!(whole.members.iter().all(|m| m.fx.reveal == 1.0));
        assert_eq!(shown(faded), [(0.0, 2.0)]);
        assert!((faded.members[0].fx.reveal - 0.2).abs() < 1e-6);
    }
}
