//! og.procgen.creature: og-shape's creature generator over the wire.

use og_api::wire;
use og_core::glam::{DVec2, DVec3};
use og_core::math::double::to_radians;
use og_shape::generators::creature::{
    self as grow, Creature, Limb, Look, Mark, Mass, MassKind, Scales, Section, Tone,
};

fn metres(v: og_core::glam::Vec3) -> DVec3 {
    v.as_dvec3()
}

fn colour(c: wire::Color) -> DVec3 {
    DVec3::new(c.r.into(), c.g.into(), c.b.into())
}

fn degrees(v: f32) -> f64 {
    to_radians(v.into())
}

fn tones(list: Vec<wire::CreatureTone>) -> Vec<Tone> {
    list.into_iter()
        .map(|t| Tone {
            at: t.at.into(),
            around: degrees(t.around),
            look: Look {
                color: colour(t.color),
                roughness: t.roughness.into(),
                metalness: t.metalness.into(),
                opacity: t.opacity.into(),
            },
        })
        .collect()
}

fn marks(list: Vec<wire::CreatureMark>) -> Vec<Mark> {
    list.into_iter()
        .map(|m| Mark {
            from: m.from.into(),
            to: m.to.into(),
            above: degrees(m.above),
            below: degrees(m.below),
            size: DVec2::new(m.size.x.into(), m.size.y.into()),
            spacing: DVec2::new(m.spacing.x.into(), m.spacing.y.into()),
            arch: m.arch.into(),
            stray: m.stray.into(),
            fill: m.fill.into(),
            soft: m.soft.into(),
            ragged: m.ragged.into(),
            look: Look {
                color: colour(m.color),
                roughness: m.roughness.into(),
                metalness: m.metalness.into(),
                opacity: m.cover.into(),
            },
            halo: colour(m.halo_color),
            ring: m.halo.into(),
            relief: m.relief.into(),
        })
        .collect()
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
        ends: [l.root_end.into(), l.tip_end.into()],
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
                facing: metres(m.facing),
                rings: tones(m.rings),
            })
            .collect(),
        blades: l
            .blades
            .into_iter()
            .map(|r| grow::Blades {
                part: r.part,
                count: r.count as usize,
                bones: r.bones,
                follows: r.follows,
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
                        lean: degrees(b.lean),
                        sweep: degrees(b.sweep),
                        bend: degrees(b.bend),
                        bow: degrees(b.bow),
                        cup: degrees(b.cup),
                        roll: degrees(b.roll),
                    })
                    .collect(),
                tones: tones(r.tones),
                marks: marks(r.marks),
                shaft: (colour(r.shaft.color), r.shaft.width.into()),
                margin: (colour(r.margin.color), r.margin.width.into()),
                edge: r.margin_strength.into(),
                barbs: r.barbs.into(),
                barb: degrees(r.barb_angle),
                relief: r.barb_relief.into(),
                fray: r.fray.into(),
            })
            .collect(),
        tones: tones(l.tones),
        marks: marks(l.marks),
        scales: l
            .scales
            .into_iter()
            .map(|s| Scales {
                from: s.from.into(),
                to: s.to.into(),
                above: degrees(s.above),
                below: degrees(s.below),
                rows: s.rows,
                aspect: s.aspect.into(),
                relief: s.relief.into(),
                rim: s.rim.into(),
                glint: s.glint.into(),
                fray: s.fray.into(),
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
        maps: p.maps.map(|m| wire::CreatureMaps {
            side: m.side,
            color: m.color,
            normal: m.normal,
            orm: m.orm,
        }),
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
        texels: d.texels,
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
