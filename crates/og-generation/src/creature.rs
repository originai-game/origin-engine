//! og.procgen.creature: og-shape's creature generator over the wire.

use og_api::wire;
use og_core::glam::DVec3;
use og_core::math::double::to_radians;
use og_shape::generators::creature::{self as grow, Creature, Limb, Mass, MassKind, Section};

fn metres(v: og_core::glam::Vec3) -> DVec3 {
    v.as_dvec3()
}

fn limb(l: wire::CreatureLimb) -> Limb {
    Limb {
        name: l.name,
        parent: l.parent,
        along: l.along.into(),
        offset: metres(l.offset),
        mirror: l.mirror,
        side: metres(l.side),
        length: l.length.into(),
        girth: l.girth.into(),
        curve: l.curve.into(),
        blend: l.blend.into(),
        part: l.part,
        foot: l.foot,
        lay: l.lay.into(),
        bones: l
            .bones
            .into_iter()
            .map(|b| grow::Bone {
                name: b.name,
                reach: metres(b.reach),
                hinge: metres(b.hinge),
                min: to_radians(b.min.into()),
                max: to_radians(b.max.into()),
                swing: to_radians(b.swing.into()),
            })
            .collect(),
        sections: l
            .sections
            .into_iter()
            .map(|s| Section {
                at: s.at.into(),
                width: s.width.into(),
                height: s.height.into(),
                lift: s.lift.into(),
                coat: s.coat.into(),
                density: s.density.into(),
                stand: to_radians(s.stand.into()),
            })
            .collect(),
        masses: l
            .masses
            .into_iter()
            .map(|m| Mass {
                at: m.at.into(),
                offset: metres(m.offset),
                radius: metres(m.radius),
                kind: match m.kind {
                    wire::CreatureMassKind::Flesh => MassKind::Flesh,
                    wire::CreatureMassKind::Hollow => MassKind::Hollow,
                },
                blend: m.blend.into(),
                part: m.part,
            })
            .collect(),
        blades: l
            .blades
            .into_iter()
            .map(|r| grow::Blades {
                part: r.part,
                count: r.count as usize,
                web: r.web.into(),
                thick: r.thick.into(),
                blades: r
                    .blades
                    .into_iter()
                    .map(|b| grow::Blade {
                        at: b.at.into(),
                        around: to_radians(b.around.into()),
                        length: b.length.into(),
                        width: b.width.into(),
                        sweep: to_radians(b.sweep.into()),
                    })
                    .collect(),
            })
            .collect(),
    }
}

fn part(p: grow::Part) -> wire::CreaturePart {
    let longest = p.coat.length.iter().copied().fold(0.0, f32::max);
    // A bare vertex grows nothing; og.groom wants every length above 0.
    let share = |l: f32| {
        if longest > 0.0 {
            (l / longest).max(0.01)
        } else {
            1.0
        }
    };
    wire::CreaturePart {
        name: p.name,
        positions: p.mesh.positions.as_flattened().to_vec(),
        normals: p.mesh.normals.as_flattened().to_vec(),
        uvs: p.mesh.uvs.as_flattened().to_vec(),
        indices: p.mesh.indices,
        joints: p.joints.as_flattened().iter().map(|&j| j.into()).collect(),
        weights: p.weights.as_flattened().to_vec(),
        coat_length: longest,
        coat: wire::CoatMaps {
            flow: p.coat.flow.as_flattened().to_vec(),
            density: p
                .coat
                .density
                .iter()
                .zip(&p.coat.length)
                .map(|(&d, &l)| if l > 0.0 { d } else { 0.0 })
                .collect(),
            lengths: p.coat.length.iter().map(|&l| share(l)).collect(),
        },
        roots: p
            .coat
            .roots
            .iter()
            .flat_map(|(t, [b, c])| [*t as f32, *b, *c])
            .collect(),
    }
}

/// A described body plan as og-shape grows it.
pub fn creature_plan(d: wire::CreatureDesc) -> Creature {
    Creature {
        seed: d.seed,
        variation: d.variation.into(),
        scale: d.scale.into(),
        cell: d.cell.into(),
        fill: d.fill.into(),
        roots: d.roots,
        limbs: d.limbs.into_iter().map(limb).collect(),
    }
}

pub fn og_procgen_creature(desc: Option<&[u8]>) -> Result<wire::CreatureResult, String> {
    let grown = grow::creature(&creature_plan(wire::decode(desc, "desc")?))?;
    Ok(wire::CreatureResult {
        parts: grown.parts.into_iter().map(part).collect(),
        bones: grown
            .skeleton
            .into_iter()
            .map(|j| wire::CreatureJoint {
                name: j.name,
                parent: j.parent.map_or(-1, |p| p as i32),
                head: j.head.as_vec3(),
                tail: j.tail.as_vec3(),
                axis: j.hinge.as_vec3(),
                twist_min: j.min as f32,
                twist_max: j.max as f32,
                swing: j.swing as f32,
            })
            .collect(),
        capsules: grown
            .capsules
            .into_iter()
            .map(|c| wire::CreatureCapsule {
                bone: c.bone as u32,
                a: c.a.as_vec3(),
                b: c.b.as_vec3(),
                radius: c.radius as f32,
            })
            .collect(),
        legs: grown
            .legs
            .into_iter()
            .map(|l| wire::CreatureLeg {
                bones: l.bones.into_iter().map(|b| b as u32).collect(),
                sole: l.sole.as_vec3(),
            })
            .collect(),
    })
}
