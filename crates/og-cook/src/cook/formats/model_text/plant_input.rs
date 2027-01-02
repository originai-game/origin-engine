//! A `file.model` plant's description as og-shape's: a kind's numbers and
//! look (og-shape's `Kind`), then what the item says over them.
use super::*;
use crate::cook::{formats::geometry, source_schemas::world::model::plant as input};
use og_core::form::Form;
use og_shape::generators::plant::{
    Bark, BarkPattern, Branch, CrownShape, Flowers, Growth, Kind, LeafOutline, LeafShape, Lean,
    Leaves, Level, Loss, Plant, Roots, UpperBark, Variation, Veteran,
};

pub(super) struct Look {
    pub wood: Option<String>,
    pub leaf: Option<String>,
    pub translucency: f64,
    pub season: og_render_data::foliage::LeafSeason,
    /// Its flowers', where they have days of their own.
    pub blossom: Option<og_render_data::foliage::LeafSeason>,
}

fn level(d: &input::Level, l: &mut Level) {
    l.length = d.length.unwrap_or(l.length);
    l.radius = d.radius.unwrap_or(l.radius);
    l.sections = d.sections.unwrap_or(l.sections);
    l.segments = d.segments.unwrap_or(l.segments);
    l.taper = d.taper.unwrap_or(l.taper);
    l.gnarliness = d.gnarliness.unwrap_or(l.gnarliness);
    l.twist = d.twist.unwrap_or(l.twist);
    l.children = d.children.unwrap_or(l.children);
    l.angle = d.angle.unwrap_or(l.angle);
    l.start = d.start.unwrap_or(l.start);
    l.rows = d.rows.unwrap_or(l.rows);
}

fn outline(d: &input::LeafOutline, o: LeafOutline) -> LeafOutline {
    LeafOutline {
        lobes: d.lobes.unwrap_or(o.lobes),
        lobe_depth: d.lobe_depth.unwrap_or(o.lobe_depth),
        lobe_round: d.lobe_round.unwrap_or(o.lobe_round),
        vein_angle: d.vein_angle.unwrap_or(o.vein_angle),
        teeth: d.teeth.unwrap_or(o.teeth),
        tooth_depth: d.tooth_depth.unwrap_or(o.tooth_depth),
        widest: d.widest.unwrap_or(o.widest),
        tip: d.tip.unwrap_or(o.tip),
        base: d.base.unwrap_or(o.base),
    }
}

pub(super) fn plant(
    d: &input::Plant,
    models: &geometry::Models<'_>,
    form: og_core::form::Form,
) -> Result<(Plant, Look), String> {
    let (mut p, mut look) = match &d.kind {
        Some(kind) => {
            let (p, l) = match kind {
                input::PlantKind::Oak => Kind::Oak,
                input::PlantKind::Birch => Kind::Birch,
                input::PlantKind::Willow => Kind::Willow,
                input::PlantKind::Cherry => Kind::Cherry,
                input::PlantKind::Pine => Kind::Pine,
                input::PlantKind::Fir => Kind::Fir,
                input::PlantKind::Spruce => Kind::Spruce,
                input::PlantKind::Palm => Kind::Palm,
                input::PlantKind::Bamboo => Kind::Bamboo,
                input::PlantKind::Cactus => Kind::Cactus,
                input::PlantKind::Shrub => Kind::Shrub,
                input::PlantKind::Fern => Kind::Fern,
                input::PlantKind::Reed => Kind::Reed,
                input::PlantKind::Daisy => Kind::Daisy,
                input::PlantKind::Tulip => Kind::Tulip,
            }
            .plant();
            let l = l.styled(form);
            let e = og_render_data::foliage::LeafSeason::EVERGREEN;
            (
                p,
                Look {
                    wood: None,
                    leaf: None,
                    translucency: f64::from(l.translucency),
                    season: og_render_data::foliage::LeafSeason {
                        season: l.season,
                        autumn_color: l.autumn_color.unwrap_or(e.autumn_color),
                        autumn_color2: l.autumn_color2.unwrap_or(e.autumn_color2),
                        shift: l.season_shift,
                        ..e
                    },
                    blossom: None,
                },
            )
        }
        None => (
            Plant {
                leaves: None,
                flowers: None,
                ..Default::default()
            },
            Look {
                wood: None,
                leaf: None,
                translucency: 0.9,
                season: og_render_data::foliage::LeafSeason::EVERGREEN,
                blossom: None,
            },
        ),
    };
    let told = p.level[0].radius;
    for (d, l) in [
        d.trunk.as_ref(),
        d.branch1.as_ref(),
        d.branch2.as_ref(),
        d.branch3.as_ref(),
    ]
    .into_iter()
    .zip(&mut p.level)
    {
        if let Some(d) = d {
            level(d, l);
        }
    }
    if d.kind.is_some() {
        // A sapling of a kind is the kind's shape, not a whip.
        p.unit *= p.level[0].radius / told;
    }
    if let Some([x, y, z, strength]) = d.force {
        p.force_direction = DVec3::new(x, y, z);
        p.force_strength = strength;
    } else if p.in_rows() {
        p.force_strength = 0.0;
    }
    if let Some(c) = &d.crown {
        p.crown.shape = c
            .shape
            .as_ref()
            .map(|s| match s {
                input::CrownShape::Ellipsoid => CrownShape::Ellipsoid,
                input::CrownShape::Cone => CrownShape::Cone,
                input::CrownShape::Column => CrownShape::Column,
                input::CrownShape::Umbrella => CrownShape::Umbrella,
                input::CrownShape::Weeping => CrownShape::Weeping,
            })
            .or(p.crown.shape);
        p.crown.density = c.density.unwrap_or(p.crown.density);
        p.crown.competition = c.competition.unwrap_or(p.crown.competition);
        p.crown.fill = c.fill.unwrap_or(p.crown.fill);
    }
    if let Some(b) = &d.bark {
        p.bark = Bark {
            color: b.color.unwrap_or(p.bark.color),
            roughness: b.roughness.unwrap_or(p.bark.roughness),
            pattern: b.pattern.as_ref().map_or(p.bark.pattern, |b| match b {
                input::BarkPattern::Smooth => BarkPattern::Smooth,
                input::BarkPattern::Furrowed => BarkPattern::Furrowed,
                input::BarkPattern::Plates => BarkPattern::Plates,
                input::BarkPattern::Peeling => BarkPattern::Peeling,
                input::BarkPattern::Ringed => BarkPattern::Ringed,
                input::BarkPattern::Ribbed => BarkPattern::Ribbed,
            }),
            plate_length: b.plate_length.unwrap_or(p.bark.plate_length),
            lichen: b.lichen.unwrap_or(p.bark.lichen),
            upper: match &b.upper {
                Some(u) => Some(UpperBark {
                    color: u.color,
                    from: u.from.unwrap_or(0.4),
                    fade: u.fade.unwrap_or(0.15),
                }),
                None => p.bark.upper,
            },
        };
    }
    look.wood = d.material.clone();
    let leaf_geometry = d.leaf_geometry.is_some();
    if let Some(d) = &d.leaves {
        let l = p.leaves.take().unwrap_or_default();
        look.leaf = d.material.clone();
        if look.leaf.is_some()
            && (d.translucency.is_some()
                || d.season.is_some()
                || d.autumn_color.is_some()
                || d.autumn_color2.is_some()
                || d.season_shift.is_some()
                || d.litter.is_some())
        {
            return Err("named leaf materials own translucency and seasonal properties".into());
        }
        look.translucency = d.translucency.unwrap_or(look.translucency);
        look.season = og_render_data::foliage::LeafSeason {
            season: d.season.unwrap_or(look.season.season),
            autumn_color: d.autumn_color.unwrap_or(look.season.autumn_color),
            autumn_color2: d.autumn_color2.unwrap_or(look.season.autumn_color2),
            shift: d.season_shift.unwrap_or(look.season.shift),
            litter: og_render_data::foliage::LeafLitter {
                amount: d.litter.unwrap_or(look.season.litter.amount),
                ..look.season.litter
            },
            ..look.season
        };
        let start = d.start.unwrap_or(l.start);
        let end = d.end.unwrap_or(l.end);
        if end < start {
            return Err("plant.leaves.end is before start".into());
        }
        if d.count.is_some() && d.area_index.is_some() {
            return Err("plant.leaves.count is not read with areaIndex: write one of them".into());
        }
        let shape = match d.shape {
            Some(input::LeafShape::Needles) => LeafShape::Needles,
            Some(input::LeafShape::Tuft) => LeafShape::Tuft,
            Some(input::LeafShape::Shoot) => LeafShape::Shoot,
            Some(input::LeafShape::Blade) => LeafShape::Blade,
            // The kind's own (a pine's needles) unless it says.
            None => l.shape,
        };
        if d.outline.is_some() && (shape != LeafShape::Blade || leaf_geometry) {
            return Err("plant.leaves.outline is a blade's: leave it out with another shape or a leafGeometry".into());
        }
        p.leaves = Some(Leaves {
            shape,
            count: d.count.unwrap_or(l.count),
            // A count written over a kind's index is the one that holds.
            area_index: match d.count {
                Some(_) => None,
                None => d.area_index.or(l.area_index),
            },
            start,
            end,
            angle: d.angle.unwrap_or(l.angle),
            facing: d.facing.unwrap_or(l.facing),
            rows: d.rows.unwrap_or(l.rows),
            size: d.size.unwrap_or(l.size),
            width: d.width.unwrap_or(l.width),
            outline: d
                .outline
                .as_ref()
                .map_or(l.outline, |o| outline(o, l.outline)),
            needle: d.needle_length.unwrap_or(l.needle),
            size_variance: d.size_variance.unwrap_or(l.size_variance),
            color: d.color.unwrap_or(l.color),
            color2: d.color2.or(d.color).unwrap_or(l.color2),
            color_variation: d.color_variation.unwrap_or(l.color_variation),
        });
    }
    let sheds = look.season.litter.amount;
    // What it sheds is its own leaves; needles lie as no leaves do.
    if let Some(l) = p.leaves.as_ref().filter(|_| look.leaf.is_none()) {
        let o = &l.outline;
        let of = |v: f64| v as f32;
        look.season.litter = og_render_data::foliage::LeafLitter {
            amount: match l.shape {
                LeafShape::Blade => look.season.litter.amount,
                _ => 0.0,
            },
            size: [of(l.size), of(l.size * l.width)],
            outline: [
                o.lobes as f32,
                of(o.lobe_depth),
                of(o.lobe_round),
                of(o.vein_angle),
                o.teeth as f32,
                of(o.tooth_depth),
                of(o.widest),
                of(o.tip),
                of(o.base),
            ],
            color: std::array::from_fn(|k| 0.5 * (l.color[k] + l.color2[k])),
        };
    }
    if let Some(d) = &d.flowers {
        let l = p.flowers.take().unwrap_or_default();
        p.flowers = Some(Flowers {
            share: d.share.unwrap_or(l.share),
            count: d.count.unwrap_or(l.count),
            cluster: d.cluster.unwrap_or(l.cluster),
            stalk: d.stalk.unwrap_or(l.stalk),
            petals: d.petals.unwrap_or(l.petals),
            size: d.size.unwrap_or(l.size),
            width: d.width.unwrap_or(l.width),
            cup: d.cup.unwrap_or(l.cup),
            notch: d.notch.unwrap_or(l.notch),
            bloom: d.bloom.unwrap_or(l.bloom),
            early: d.early.unwrap_or(l.early),
            color: d.color.unwrap_or(l.color),
            color2: d.color2.or(d.color).unwrap_or(l.color2),
            center_color: d.center_color.unwrap_or(l.center_color),
        });
    }
    look.blossom = p.flowers.filter(|f| f.bloom > 0.0).map(|f| {
        look.season.after_flowers = true;
        let of = |v: f64| v as f32;
        og_render_data::foliage::LeafSeason {
            season: 1.0,
            bloom: of(f.bloom),
            shift: look.season.shift - of(f.early),
            litter: og_render_data::foliage::LeafLitter {
                amount: sheds,
                size: [of(f.size), of(f.size * f.width)],
                color: std::array::from_fn(|k| 0.5 * (f.color[k] + f.color2[k])),
                ..og_render_data::foliage::LeafLitter::PETAL
            },
            ..og_render_data::foliage::LeafSeason::EVERGREEN
        }
    });
    p.seed = d.seed.unwrap_or(p.seed);
    p.stand = d.stand.unwrap_or(p.stand);
    p.shade_tolerant = d.shade_tolerant.unwrap_or(p.shade_tolerant);
    if let Some(v) = &d.veteran {
        p.veteran = Veteran {
            opening: v.opening.unwrap_or(p.veteran.opening),
            rounding: v.rounding.unwrap_or(p.veteran.rounding),
            snags: v.snags.unwrap_or(p.veteran.snags),
            snag_length: v.snag_length.unwrap_or(p.veteran.snag_length),
        };
    }
    if let Some(l) = &d.lean {
        p.lean = Lean {
            bearing: l.bearing.unwrap_or(0.0).to_radians(),
            crown: l.crown.unwrap_or(0.0),
            sweep: l.sweep.unwrap_or(0.0).to_radians(),
        };
    }
    if let Some(l) = &d.loss {
        p.loss = Loss {
            broken: l.broken.unwrap_or(0.0),
            dead: l.dead.unwrap_or(0.0),
            top: l.top.unwrap_or(0.0),
        };
    }
    if let Some(r) = &d.roots {
        p.roots = Roots {
            count: r.count.unwrap_or(6),
            reach: r.reach.unwrap_or(1.2),
            bare: r.bare.unwrap_or(0.4),
        };
    }
    p.moss = d.moss.unwrap_or(0.0);
    if let Some(v) = &d.variation {
        let usual = Variation::default();
        p.variation = Variation {
            height: v.height.unwrap_or(usual.height),
            crown: v.crown.unwrap_or(usual.crown),
            lean: v.lean.map_or(usual.lean, f64::to_radians),
            density: v.density.unwrap_or(usual.density),
            color: v.color.unwrap_or(usual.color),
        };
    }
    p.levels = d.levels.unwrap_or(p.levels);
    p.growth = match d.growth {
        Some(input::Growth::Evergreen) => Growth::Evergreen,
        Some(input::Growth::Deciduous) => Growth::Deciduous,
        Some(input::Growth::Rosette) => Growth::Rosette,
        None => p.growth,
    };
    p.branches = d
        .branches
        .iter()
        .map(|b| Branch {
            parent: b.parent.unwrap_or(-1),
            path: b.path.iter().copied().map(DVec3::from_array).collect(),
            radii: b.radii.clone(),
            segments: b.segments.unwrap_or(6),
        })
        .collect();
    p.bounds = d.bounds.map(|b| b.map(DVec3::from_array));
    p.path = d.path.iter().copied().map(DVec3::from_array).collect();
    p.leaf_mesh = d
        .leaf_geometry
        .as_ref()
        .map(|g| geometry::build(g, models, Form::LIFE))
        .transpose()?;
    p.flower_mesh = d
        .flower_geometry
        .as_ref()
        .map(|g| geometry::build(g, models, Form::LIFE))
        .transpose()?;
    Ok((p, look))
}
