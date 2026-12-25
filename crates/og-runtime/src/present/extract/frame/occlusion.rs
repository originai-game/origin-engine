//! The drawn eye, including the virtual-camera blend, decides what obscures
//! the subject. Never rewrite a shared material or a simulation visibility bit.
use super::*;
use crate::host::wire::record;
use crate::present::camera_presentation::shot_blend;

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
                && ray.hits(&mut rs.geo, &rs.scene, inst.mesh, inst.transform)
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
}
