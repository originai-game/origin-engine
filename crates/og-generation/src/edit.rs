use og_api::wire;
use og_core::glam::Vec2;

/// An EditShape as og-worldgen's, its points moved by `offset` metres (the
/// authored frame's origin in the frame the kernel runs in).
pub fn edit_shape(s: &wire::EditShape, offset: [f64; 2]) -> og_worldgen::edit::Shape {
    use og_worldgen::edit::Shape;
    let p = |v: &Vec2| [f64::from(v.x) + offset[0], f64::from(v.y) + offset[1]];
    match s.kind {
        wire::EditShapeKind::Circle => Shape::Circle {
            centre: p(&s.centre),
            radius: f64::from(s.radius),
        },
        wire::EditShapeKind::Polygon => Shape::Polygon {
            points: s.points.iter().map(p).collect(),
        },
        wire::EditShapeKind::Path => Shape::Path {
            points: s.points.iter().map(p).collect(),
            width: f64::from(s.width),
        },
    }
}

/// An EditMaskDesc as og-worldgen's mask (checked by the recipe).
pub fn edit_mask(m: &wire::EditMaskDesc) -> og_worldgen::edit::Mask {
    use og_worldgen::edit::{Area, Breakup, Mask};
    use og_worldgen::place::Band;
    Mask {
        areas: (m.areas.iter())
            .map(|s| Area {
                shape: edit_shape(s, [0.0, 0.0]),
                falloff: f64::from(m.falloff),
            })
            .collect(),
        breakup: m.breakup.as_ref().map(|b| Breakup {
            reach: b.reach,
            wavelength: b.wavelength,
            octaves: b.octaves,
            stretch: b.stretch,
            azimuth: b.azimuth,
            seed: b.seed,
        }),
        invert: m.invert,
        height: Band {
            min: m.min_height,
            max: m.max_height,
            fade: m.height_fade,
        },
        slope: Band {
            min: m.min_slope,
            max: m.max_slope,
            fade: m.slope_fade,
        },
    }
}

/// A TerrainEditDesc as og-worldgen's edit layer (checked by the recipe).
pub fn edit_layer(d: &wire::TerrainEditDesc) -> og_worldgen::edit::EditLayer {
    use og_worldgen::edit::{Area, Blend, EditLayer, Op, Side, Stamp};
    let area = |s: &wire::EditShape, falloff: f32| Area {
        shape: edit_shape(s, [0.0, 0.0]),
        falloff: f64::from(falloff),
    };
    let mask = d.mask.as_ref().map(edit_mask).unwrap_or_default();
    let ops = d
        .edits
        .iter()
        .map(|e| match e {
            wire::TerrainEditOp::Raise(r) => Op::Raise {
                area: area(&r.area, r.falloff),
                amount: r.amount,
            },
            wire::TerrainEditOp::Flatten(f) => Op::Flatten {
                area: area(&f.area, f.falloff),
                height: f.height,
                strength: f.strength,
                side: match f.side {
                    wire::EditFlattenSide::Both => Side::Both,
                    wire::EditFlattenSide::Up => Side::Up,
                    wire::EditFlattenSide::Down => Side::Down,
                },
            },
            wire::TerrainEditOp::Smooth(s) => Op::Smooth {
                area: area(&s.area, s.falloff),
                radius: s.radius,
                strength: s.strength,
            },
            wire::TerrainEditOp::Stamp(s) => Op::Stamp(Stamp {
                centre: [f64::from(s.centre.x), f64::from(s.centre.y)],
                size: [f64::from(s.size.x), f64::from(s.size.y)],
                rotation: s.rotation,
                columns: s.columns,
                rows: s.rows,
                heights: s.heights.clone().into(),
                height: s.height,
                scale: s.scale,
                blend: match s.blend {
                    wire::EditStampBlend::Add => Blend::Add,
                    wire::EditStampBlend::Raise => Blend::Raise,
                    wire::EditStampBlend::Lower => Blend::Lower,
                    wire::EditStampBlend::Replace => Blend::Replace,
                },
                falloff: f64::from(s.falloff),
                strength: s.strength,
            }),
            wire::TerrainEditOp::Paint(p) => Op::Paint {
                area: area(&p.area, p.falloff),
                layer: p.layer,
                strength: p.strength,
            },
            wire::TerrainEditOp::Hole(c) => Op::Hole {
                area: area(&c.area, c.falloff),
            },
            wire::TerrainEditOp::Fill(c) => Op::Fill {
                area: area(&c.area, c.falloff),
            },
        })
        .collect();
    EditLayer { mask, ops }
}
