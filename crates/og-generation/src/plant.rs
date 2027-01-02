//! og.procgen.plant: og-shape's plant generator over the wire, the same
//! description (kinds, crown, bark, canopy) and the same limits
//! (`Plant::check`) a `file.model` plant cooks with.

use og_api::wire;
use og_shape::generators::plant::{
    self, Bark, BarkPattern, Branch, Canopy, CrownShape, Flowers, Growth, Kind, LEVELS, LeafKind,
    LeafOutline, LeafShape, Lean, Leaves, Level, Loss, Plant, PlantLook, PlantMesh, Roots,
    UpperBark, Variation, Veteran,
};

fn flatten_plant_part(mesh: &og_shape::generators::Mesh, wind: &[[f32; 8]]) -> wire::PlantMeshPart {
    let mut wind_pivot = Vec::with_capacity(wind.len() * 4);
    let mut wind_leaf = Vec::with_capacity(wind.len() * 4);
    for w in wind {
        wind_pivot.extend_from_slice(&w[0..4]);
        wind_leaf.extend_from_slice(&w[4..8]);
    }
    wire::PlantMeshPart {
        positions: mesh.positions.as_flattened().to_vec(),
        normals: mesh.normals.as_flattened().to_vec(),
        uvs: mesh.uvs.as_flattened().to_vec(),
        colors: mesh.colors.as_flattened().to_vec(),
        indices: mesh.indices.clone(),
        wind_pivot,
        wind_leaf,
    }
}

fn foliage_mesh(
    desc: Option<wire::BufferGeometryDesc>,
) -> Result<Option<og_shape::generators::Mesh>, String> {
    desc.map(|d| {
        let m = og_render_data::geometry::buffer_geometry(
            &og_render_data::geometry::BufferAttributes {
                positions: &d.positions,
                normals: d.normals.as_deref(),
                uvs: d.uvs.as_deref(),
                colors: d.colors.as_deref(),
                tangents: d.tangents.as_deref(),
                indices: d.indices.as_deref(),
                crease: d.crease,
            },
        )?;
        if m.indices.is_empty() {
            return Err("foliage mesh needs at least one triangle".into());
        }
        Ok(og_shape::generators::Mesh {
            positions: m.vertices.iter().map(|v| v.position).collect(),
            normals: m.vertices.iter().map(|v| v.normal).collect(),
            uvs: m.vertices.iter().map(|v| v.uv).collect(),
            colors: m.vertices.iter().map(|v| v.color).collect(),
            tangents: Vec::new(),
            indices: m.indices,
        })
    })
    .transpose()
}

fn kind(k: wire::PlantKind) -> Kind {
    match k {
        wire::PlantKind::Oak => Kind::Oak,
        wire::PlantKind::Birch => Kind::Birch,
        wire::PlantKind::Willow => Kind::Willow,
        wire::PlantKind::Cherry => Kind::Cherry,
        wire::PlantKind::Pine => Kind::Pine,
        wire::PlantKind::Fir => Kind::Fir,
        wire::PlantKind::Spruce => Kind::Spruce,
        wire::PlantKind::Palm => Kind::Palm,
        wire::PlantKind::Bamboo => Kind::Bamboo,
        wire::PlantKind::Cactus => Kind::Cactus,
        wire::PlantKind::Shrub => Kind::Shrub,
        wire::PlantKind::Fern => Kind::Fern,
        wire::PlantKind::Reed => Kind::Reed,
        wire::PlantKind::Daisy => Kind::Daisy,
        wire::PlantKind::Tulip => Kind::Tulip,
    }
}

/// How a plant's leaves look: their translucency and their year.
struct Look {
    translucency: f32,
    season: wire::LeafSeason,
}

/// The plant `d` describes, and how its leaves look.
fn described(d: wire::PlantDesc) -> Result<(Plant, Look), String> {
    let canopy = match d.canopy {
        wire::PlantCanopy::Leaves => Canopy::Leaves,
        wire::PlantCanopy::Masses => Canopy::Masses,
    };
    let veteran = Veteran {
        opening: f64::from(d.veteran.opening),
        rounding: f64::from(d.veteran.rounding.unwrap_or(0.0)),
        snags: f64::from(d.veteran.snags),
        snag_length: f64::from(d.veteran.snag_length),
    };
    let lean = Lean {
        bearing: f64::from(d.lean.bearing).to_radians(),
        crown: f64::from(d.lean.crown),
        sweep: f64::from(d.lean.sweep).to_radians(),
    };
    let loss = Loss {
        broken: f64::from(d.loss.broken),
        dead: f64::from(d.loss.dead),
        top: f64::from(d.loss.top),
    };
    let roots = Roots {
        count: d.roots.count,
        reach: f64::from(d.roots.reach),
        bare: f64::from(d.roots.bare),
    };
    let moss = f64::from(d.moss);
    let variation = Variation {
        height: f64::from(d.variation.height),
        crown: f64::from(d.variation.crown),
        lean: f64::from(d.variation.lean).to_radians(),
        density: f64::from(d.variation.density),
        color: f64::from(d.variation.color),
    };
    let own = |p: Plant| plant::individual(&p, d.individual).plant;
    if let Some(k) = d.kind {
        if d.leaves.as_ref().is_some_and(|l| l.area_index.is_some()) {
            return Err("plant leaves area index is not read with a kind, whose leaves are its own: leave it out or describe the plant by levels".into());
        }
        if d.crown.fill > 0.0 {
            return Err("plant crown fill is not read with a kind, whose crown is its own: leave it 0 or describe the plant by levels".into());
        }
        let (p, look): (Plant, PlantLook) = kind(k).plant();
        let fallback = wire::LeafSeason::default();
        return Ok((
            own(Plant {
                botanical: d.botanical,
                seed: d.seed,
                shade_tolerant: d.shade_tolerant.unwrap_or(p.shade_tolerant),
                stand: f64::from(d.stand),
                veteran: Veteran {
                    rounding: d.veteran.rounding.map_or(p.veteran.rounding, f64::from),
                    ..veteran
                },
                lean,
                loss,
                roots,
                moss,
                variation,
                canopy,
                ..p
            }),
            Look {
                translucency: look.translucency,
                season: wire::LeafSeason {
                    season: look.season,
                    autumn_color: look.autumn_color.map_or(fallback.autumn_color, colour),
                    autumn_color2: look.autumn_color2.map_or(fallback.autumn_color2, colour),
                    season_shift: look.season_shift,
                    after_flowers: p.flowers.is_some_and(|f| f.bloom > 0.0),
                    ..fallback
                },
            },
        ));
    }
    if d.leaves.as_ref().is_some_and(|l| {
        l.outline != wire::PlantLeafOutlineDesc::default()
            && (l.shape != wire::PlantLeafShape::Blade || d.leaf_mesh.is_some())
    }) {
        return Err(
            "plant leaves outline is a blade's: leave it out with another shape or a leafMesh"
                .into(),
        );
    }
    let defaults = Plant::default();
    let mut level = defaults.level;
    if !d.levels_spec.is_empty() {
        level = [Level::default(); LEVELS];
        for (to, l) in level.iter_mut().zip(&d.levels_spec) {
            *to = Level {
                length: f64::from(l.length),
                radius: f64::from(l.radius),
                sections: l.sections,
                segments: l.segments,
                taper: f64::from(l.taper),
                gnarliness: f64::from(l.gnarliness),
                twist: f64::from(l.twist),
                children: l.children,
                angle: f64::from(l.angle),
                start: f64::from(l.start),
                rows: l.rows,
            };
        }
    }
    let look = d.leaves.as_ref().map_or_else(
        || Look {
            translucency: 0.9,
            season: wire::LeafSeason::default(),
        },
        |l| Look {
            translucency: l.translucency,
            season: wire::LeafSeason {
                season: l.season,
                autumn_color: l.autumn_color.clone(),
                autumn_color2: l.autumn_color2.clone(),
                season_shift: l.season_shift,
                after_flowers: d.flowers.as_ref().is_some_and(|f| f.bloom > 0.0),
                ..wire::LeafSeason::default()
            },
        },
    );
    let mut p = Plant {
        form: og_core::form::Form::LIFE,
        botanical: d.botanical,
        seed: d.seed,
        growth: match d.growth {
            wire::PlantGrowth::Deciduous => Growth::Deciduous,
            wire::PlantGrowth::Evergreen => Growth::Evergreen,
            wire::PlantGrowth::Rosette => Growth::Rosette,
        },
        shade_tolerant: d.shade_tolerant.unwrap_or(false),
        stand: f64::from(d.stand),
        veteran,
        lean,
        loss,
        roots,
        moss,
        variation,
        levels: d.levels,
        level,
        force_direction: d.force_direction.as_dvec3(),
        force_strength: f64::from(d.force_strength.unwrap_or(0.015)),
        unit: plant::UNIT,
        crown: plant::Crown {
            shape: match d.crown.shape {
                wire::PlantCrownShape::Auto => None,
                wire::PlantCrownShape::Ellipsoid => Some(CrownShape::Ellipsoid),
                wire::PlantCrownShape::Cone => Some(CrownShape::Cone),
                wire::PlantCrownShape::Column => Some(CrownShape::Column),
                wire::PlantCrownShape::Umbrella => Some(CrownShape::Umbrella),
                wire::PlantCrownShape::Weeping => Some(CrownShape::Weeping),
            },
            density: f64::from(d.crown.density),
            competition: f64::from(d.crown.competition),
            fill: f64::from(d.crown.fill),
        },
        bark: Bark {
            color: [d.bark.color.r, d.bark.color.g, d.bark.color.b],
            roughness: d.bark.roughness,
            pattern: match d.bark.pattern {
                wire::PlantBarkPattern::Furrowed => BarkPattern::Furrowed,
                wire::PlantBarkPattern::Smooth => BarkPattern::Smooth,
                wire::PlantBarkPattern::Plates => BarkPattern::Plates,
                wire::PlantBarkPattern::Peeling => BarkPattern::Peeling,
                wire::PlantBarkPattern::Ringed => BarkPattern::Ringed,
                wire::PlantBarkPattern::Ribbed => BarkPattern::Ribbed,
            },
            plate_length: f64::from(d.bark.plate_length),
            lichen: f64::from(d.bark.lichen),
            upper: d.bark.upper.map(|u| UpperBark {
                color: [u.color.r, u.color.g, u.color.b],
                from: f64::from(u.from),
                fade: f64::from(u.fade),
            }),
        },
        canopy,
        leaves: d.leaves.map(|l| Leaves {
            shape: match l.shape {
                wire::PlantLeafShape::Blade => LeafShape::Blade,
                wire::PlantLeafShape::Needles => LeafShape::Needles,
                wire::PlantLeafShape::Tuft => LeafShape::Tuft,
                wire::PlantLeafShape::Shoot => LeafShape::Shoot,
            },
            count: l.count,
            area_index: l.area_index.map(f64::from),
            start: f64::from(l.start),
            end: f64::from(l.end),
            angle: f64::from(l.angle),
            facing: f64::from(l.facing),
            rows: l.rows,
            size: f64::from(l.size),
            width: f64::from(l.width),
            outline: outline(&l.outline),
            needle: f64::from(l.needle_length),
            size_variance: f64::from(l.size_variance),
            color: [l.color.r, l.color.g, l.color.b],
            color2: [l.color2.r, l.color2.g, l.color2.b],
            color_variation: l.color_variation,
        }),
        flowers: d.flowers.map(|f| Flowers {
            share: f64::from(f.share),
            count: f.count,
            cluster: f.cluster,
            stalk: f64::from(f.stalk),
            petals: f.petals,
            size: f64::from(f.size),
            width: f64::from(f.width),
            cup: f64::from(f.cup),
            notch: f64::from(f.notch),
            bloom: f64::from(f.bloom),
            early: f64::from(f.early),
            color: [f.color.r, f.color.g, f.color.b],
            color2: [f.color2.r, f.color2.g, f.color2.b],
            center_color: [f.center_color.r, f.center_color.g, f.center_color.b],
        }),
        path: d.path.iter().map(|p| p.as_dvec3()).collect(),
        branches: d
            .branches
            .into_iter()
            .map(|b| Branch {
                parent: b.parent,
                path: b.path.iter().map(|p| p.as_dvec3()).collect(),
                radii: b.radii.into_iter().map(f64::from).collect(),
                segments: b.segments,
            })
            .collect(),
        bounds: d.bounds.map(|b| [b.min.as_dvec3(), b.max.as_dvec3()]),
        leaf_mesh: foliage_mesh(d.leaf_mesh)?,
        flower_mesh: foliage_mesh(d.flower_mesh)?,
    };
    if d.force_strength.is_none() && p.in_rows() {
        p.force_strength = 0.0;
    }
    Ok((own(p), look))
}

/// What `d` sheds.
pub(crate) fn shed(d: wire::PlantDesc) -> Result<crate::ground::Shed, String> {
    let (p, look) = described(d)?;
    p.check()?;
    let Some(l) = p.leaves.filter(|_| p.leaf_mesh.is_none()) else {
        return Err(
            "litter needs a plant with leaves of its own: for a leafMesh, give the cover a model"
                .into(),
        );
    };
    let s = look.season;
    Ok(crate::ground::Shed {
        margin: (l.shape == LeafShape::Blade).then(|| {
            plant::leaf_margin(&l.outline, l.width, crate::ground::SHED_ROWS)
                .into_iter()
                .map(|w| w as f32)
                .collect()
        }),
        turns: s.season,
        autumn: [s.autumn_color, s.autumn_color2].map(|c| [c.r, c.g, c.b]),
    })
}

fn leaf_kind(k: LeafKind) -> wire::PlantLeafKind {
    match k {
        LeafKind::Leaves => wire::PlantLeafKind::Leaves,
        LeafKind::Cards => wire::PlantLeafKind::Cards,
        LeafKind::Masses => wire::PlantLeafKind::Masses,
    }
}

fn leaves_of(m: &PlantMesh) -> Option<wire::PlantMeshPart> {
    (!m.leaves.positions.is_empty()).then(|| flatten_plant_part(&m.leaves, &m.leaf_wind))
}

fn image(side: u32, rgba: Vec<u8>, kind: wire::ImageKind) -> wire::PlantImage {
    wire::PlantImage {
        width: side,
        height: side,
        rgba,
        kind,
        cutout: 0,
    }
}

fn colour(c: [f32; 3]) -> wire::Color {
    wire::Color {
        r: c[0],
        g: c[1],
        b: c[2],
    }
}

pub fn og_procgen_plant(desc: Option<&[u8]>) -> Result<wire::PlantMeshResult, String> {
    use wire::ImageKind::{Color, Linear};
    let d: wire::PlantDesc = wire::decode(desc, "desc")?;
    let (spec, look) = described(d)?;
    let grown = plant::plant(&spec, 1.0)?;
    let (bark, bark_normal, [width, height]) = plant::bark_texture(&spec);
    // One texture every level's leaves read: the cards' atlas (the full
    // level's leaves read its own tile), else the leaves' own.
    let mut finish = None;
    let mut leaf_normal = None;
    let pictures = grown.atlas.as_ref().map_or(1, |_| plant::ATLAS_TILES);
    let leaves = match grown.atlas {
        atlas if spec.botanical => {
            let (side, color, optics, normal) = plant::botanical_maps(&spec, atlas);
            leaf_normal = Some(image(side, normal, Linear));
            finish = Some(image(side, optics, Linear));
            Some((side, color))
        }
        Some(a) => Some((plant::ATLAS_TEXELS, a)),
        None => (grown.full.leaf_kind == LeafKind::Leaves)
            .then(|| plant::leaf_texture(&spec))
            .flatten(),
    };
    if !spec.botanical && leaves.is_some() {
        finish =
            plant::leaf_finish(&spec, pictures > 1).map(|(side, rgba)| image(side, rgba, Linear));
    }
    let leaves = leaves.map(|(side, rgba)| wire::PlantImage {
        cutout: pictures,
        ..image(side, rgba, Color)
    });
    let blossom = spec.blossom().zip(grown.blossom).map(|(flowers, b)| {
        let f = spec.flowers.expect("a blossom's flowers");
        let (side, rgba, cutout) = match b.atlas {
            Some(a) => (plant::ATLAS_TEXELS, a, plant::ATLAS_TILES),
            None => {
                let (side, rgba) = plant::leaf_texture(&flowers).expect("its flowers");
                (side, rgba, 1)
            }
        };
        wire::PlantBlossom {
            flowers: flatten_plant_part(&b.full.leaves, &b.full.leaf_wind),
            texture: wire::PlantImage {
                cutout,
                ..image(side, rgba, Color)
            },
            translucency: plant::PETALS_PASS,
            season: wire::LeafSeason {
                season: 1.0,
                season_shift: look.season.season_shift - f.early as f32,
                bloom: f.bloom as f32,
                ..wire::LeafSeason::default()
            },
            levels: b.levels.iter().filter_map(leaves_of).collect(),
        }
    });
    let full = &grown.full;
    let crown = grown.crown.map(|stats| {
        use og_core::glam::Vec3;
        let centre = og_render_data::meshlet::canopy_center(
            full.leaf_wind
                .iter()
                .map(|w| (true, Vec3::from_slice(&w[4..7]))),
        );
        let (covered, albedo) = og_render_data::crown::leaf_surface(
            &full.leaves.positions,
            &full.leaves.uvs,
            &full.leaves.colors,
            &full.leaves.indices,
            [1.0; 4],
            Some(0.5),
            leaves.as_ref().map(|i| og_render_data::crown::LeafImage {
                width: i.width,
                height: i.height,
                rgba: &i.rgba,
            }),
        );
        let leaves = full
            .leaves
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| {
                (
                    t.map(|i| Vec3::from(full.leaves.positions[i as usize])),
                    covered,
                )
            })
            .collect::<Vec<_>>();
        let fit = og_render_data::crown::Crown::of(centre, &leaves);
        wire::PlantCrown {
            centre,
            half_extent: fit.half_extents,
            reach: fit.reach.0.to_vec(),
            extinction: fit.extinction,
            coverage: covered,
            albedo: colour(albedo),
            leaf_area: stats.leaf_area as f32,
            ground_area: stats.ground_area as f32,
        }
    });
    Ok(wire::PlantMeshResult {
        wood: flatten_plant_part(&full.wood, &full.wood_wind),
        leaves: leaves_of(full),
        leaf_kind: leaf_kind(full.leaf_kind),
        translucency: look.translucency,
        leaf_season: look.season,
        moss: plant::moss_tint(&spec).map(colour),
        blossom,
        textures: wire::PlantTextures {
            leaf_normal,
            finish,
            bark: wire::PlantImage {
                height,
                ..image(width, bark, Color)
            },
            bark_normal: wire::PlantImage {
                height,
                ..image(width, bark_normal, Linear)
            },
            leaves,
        },
        crown,
        branches: full.branches as u32,
        leaf_count: full.leaf_count as u32,
        flower_count: full.flower_count as u32,
        levels: grown
            .levels
            .iter()
            .map(|l| wire::PlantMeshLevel {
                error: l.error as f32,
                wood: flatten_plant_part(&l.wood, &l.wood_wind),
                leaves: leaves_of(l),
                leaf_kind: leaf_kind(l.leaf_kind),
            })
            .collect(),
    })
}

fn outline(o: &wire::PlantLeafOutlineDesc) -> LeafOutline {
    LeafOutline {
        lobes: o.lobes,
        lobe_depth: f64::from(o.lobe_depth),
        lobe_round: f64::from(o.lobe_round),
        vein_angle: f64::from(o.vein_angle),
        teeth: o.teeth,
        tooth_depth: f64::from(o.tooth_depth),
        widest: f64::from(o.widest),
        tip: f64::from(o.tip),
        base: f64::from(o.base),
    }
}

pub fn og_procgen_herb_cards(desc: Option<&[u8]>) -> Result<wire::PlantImage, String> {
    let d: wire::HerbCardsDesc = wire::decode(desc, "desc")?;
    let rgba = plant::herb_cards(&plant::Herbs {
        seed: d.seed,
        variants: d.variants,
        texels: d.texels,
        stems: d.stems,
        leaves: d.leaves,
        fallen: false,
        drawn: false,
        length: f64::from(d.leaf_length),
        width: f64::from(d.leaf_width),
        droop: f64::from(d.droop),
        outline: outline(&d.outline),
        spike: f64::from(d.spike),
        petals: 0,
        leaf_color: [d.leaf_color.r, d.leaf_color.g, d.leaf_color.b].map(f64::from),
        spike_color: [d.spike_color.r, d.spike_color.g, d.spike_color.b].map(f64::from),
    });
    Ok(wire::PlantImage {
        width: d.variants * d.texels,
        height: d.texels,
        rgba,
        kind: wire::ImageKind::Color,
        cutout: 1,
    })
}
