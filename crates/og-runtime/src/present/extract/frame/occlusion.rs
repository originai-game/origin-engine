//! The drawn eye, including the virtual-camera blend, decides what obscures
//! the subject. Never rewrite a shared material or a simulation visibility bit.
use super::*;
use crate::host::wire::record;
use crate::present::camera_presentation::shot_blend;

struct Subject {
    entity: u64,
    shot: u64,
    target: Vec3,
    fade: bool,
    hide: f32,
}

pub(super) fn apply(
    world: &World,
    rs: &mut RenderState,
    h: &mut Hierarchy,
    keys: &[(u64, u32)],
) -> bool {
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
                    hide: c.hide_within,
                }),
        )
        .collect::<Vec<_>>();
    if subjects.is_empty() {
        return false;
    }
    let (brain, blend) = shot_blend(world);
    let eye = rs.scene.frame.camera.position;
    let mut changed = false;
    for s in subjects {
        let weight = match &brain {
            Some(b) if b.live != 0 && s.shot == b.live => blend,
            Some(b) if b.from != 0 && s.shot == b.from => 1.0 - blend,
            Some(b) if b.live != 0 => continue,
            _ if s.shot == 0 => 1.0,
            _ => continue,
        };
        if weight <= 0.0 {
            continue;
        }
        let near = eye.distance(s.target) < s.hide;
        let ray = if s.fade {
            geometry::Sightline::new(eye, s.target)
        } else {
            None
        };
        if near && let Some(&palette) = rs.atmo.palettes.get(&s.entity) {
            for inst in &mut rs.scene.objects.skinned_instances {
                if inst.baked.is_none() && inst.palette == palette {
                    inst.fx.reveal = 0.0;
                }
            }
        }
        if !near && ray.is_none() {
            continue;
        }
        for (i, &(entity, _)) in keys.iter().enumerate() {
            let inst = rs.scene.objects.instances[i];
            let reveal = if entity == s.entity && near {
                0.0
            } else if let Some(ray) = &ray
                && !h.descends(entity, s.entity)
                && ray.hits(&mut rs.geo, &rs.scene, inst.mesh, inst.transform)
            {
                // Dither only during the cut. A settled shot must not leave a
                // permanent screen of foreground pixels across the player.
                1.0 - weight.min(1.0)
            } else {
                continue;
            };
            rs.scene.objects.instances[i].fx.reveal = inst.fx.reveal.min(reveal);
            changed = true;
        }
    }
    changed
}
