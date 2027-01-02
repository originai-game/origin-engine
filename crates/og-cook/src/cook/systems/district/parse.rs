//! Native district declarations, normalized directly from checked author data.
use crate::cook::source_schemas::world::district as input;
use glam::DVec2;
use og_shape::generators::layout::{GridDesc, LotsDesc, PropDesc, Region, StreetDesc};
use std::collections::BTreeSet;

/// What a prop collides as.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum PropCollider {
    /// Width, height and depth, standing on the ground.
    Box([f64; 3]),
    /// Radius and height between the cap centres, standing on the ground.
    Capsule(f64, f64),
}

/// One kind of prop.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Prop {
    pub desc: PropDesc,
    pub model: String,
    pub collider: Option<PropCollider>,
}

/// A building rule, on the lots of one street or all.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct RuleUse {
    pub rule: super::buildings::Rule,
    pub street: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Buildings {
    pub density: f64,
    pub rules: Vec<RuleUse>,
    /// The model each piece kind places (None: nothing); None: no pieces.
    pub pieces: Option<Vec<Option<String>>>,
    /// What hangs outside them (None: nothing).
    pub fittings: Option<super::fittings::Shares>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Cells {
    pub size: f64,
    pub load: f64,
}

/// The terrain a district is laid on and how ([`super::terrain`]).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct OnTerrain {
    pub id: String,
    /// Its streets' section: the parts before `pavement` share half of each
    /// street's roadway, `pavement` is as wide as the street's own.
    pub section: og_worldgen::corridor::Section,
    pub vary: og_worldgen::vary::Vary,
    /// Metres a street's height is smoothed over along it.
    pub smooth: f32,
    /// Metres a levelled lot blends back to the ground over.
    pub bank: f32,
}

/// A whole district.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct District {
    pub seed: u64,
    pub region: Region,
    pub grid: Option<GridDesc>,
    pub streets: Vec<StreetDesc>,
    pub kerb: f64,
    pub lots: LotsDesc,
    pub buildings: Buildings,
    pub props: Vec<Prop>,
    pub materials: String,
    pub cells: Option<Cells>,
    /// The `hlod` block, given to each cell's sub-scene as written.
    pub hlod: Option<crate::cook::source_schemas::world::scene::HlodInput>,
    /// The terrain it is laid on, in the terrain's own metres.
    pub terrain: Option<OnTerrain>,
}

fn street(s: input::Street) -> StreetDesc {
    StreetDesc {
        name: s.name.unwrap_or_default(),
        points: s.points.into_iter().map(DVec2::from_array).collect(),
        width: s.width.unwrap_or(0.0),
        sidewalk: s.sidewalk.unwrap_or(0.0),
    }
}

/// Checked TS data enters layout without a second author text format.
pub(crate) fn district(d: input::DistrictInput) -> Result<District, String> {
    let region = match d.region {
        input::Region::Area { points } => {
            Region::Area(points.into_iter().map(DVec2::from_array).collect())
        }
        input::Region::Along { street: s, depth } => Region::Along {
            street: street(s),
            depth: depth.unwrap_or(0.0),
        },
    };
    let (grid, streets, kerb) = match d.streets {
        Some(s) => (
            s.grid.map(|g| GridDesc {
                size: DVec2::from_array(g.size),
                turn: g.turn.unwrap_or(0.0),
                jitter: g.jitter.unwrap_or(0.0),
                width: g.width.unwrap_or(0.0),
                sidewalk: g.sidewalk.unwrap_or(0.0),
            }),
            s.streets.into_iter().map(street).collect(),
            s.kerb.unwrap_or(0.0),
        ),
        None => (None, Vec::new(), 0.0),
    };
    let buildings = match d.buildings {
        Some(b) => Buildings {
            density: b.density.unwrap_or(0.0),
            rules: b
                .rules
                .into_iter()
                .enumerate()
                .map(|(i, r)| {
                    Ok(RuleUse {
                        rule: super::buildings::Rule {
                            weight: r.weight.unwrap_or(1.0),
                            area: r.area,
                            frontage: r.frontage,
                            // A lot is level.
                            slope: None,
                            setback: r.setback,
                            building: og_generation::building_of(&r.building.0)
                                .map_err(|e| format!("building rule {i}: {e}"))?,
                        },
                        street: r.street,
                    })
                })
                .collect::<Result<_, String>>()?,
            pieces: b
                .pieces
                .map(|p| p.into_iter().map(|m| m.map(|m| m.id)).collect()),
            fittings: super::fittings::Shares::of(b.fittings),
        },
        None => Buildings {
            density: 0.0,
            rules: Vec::new(),
            pieces: None,
            fittings: None,
        },
    };
    if buildings.density > 0.0 && buildings.rules.is_empty() {
        return Err("nonzero building density needs at least one building rule".into());
    }
    let mut names = BTreeSet::new();
    let mut props = Vec::new();
    for p in d.props {
        if !names.insert(p.name.clone()) {
            return Err(format!("prop `{}` is written twice", p.name));
        }
        props.push(Prop {
            desc: PropDesc {
                name: p.name,
                every: p.every.unwrap_or(0.0),
                jitter: p.jitter.unwrap_or(0.0),
                kerb: p.kerb.unwrap_or(0.0),
                corners: p.corners.unwrap_or(false),
                street: p.street,
            },
            model: p.model.id,
            collider: p.collider.map(|c| match c {
                input::Collider::Box { size } => PropCollider::Box(size),
                input::Collider::Capsule { radius, height } => {
                    PropCollider::Capsule(radius, height)
                }
            }),
        });
    }
    Ok(District {
        seed: d.seed.unwrap_or(0).into(),
        region,
        grid,
        streets,
        kerb,
        lots: LotsDesc {
            width: d.lots.width,
            depth: d.lots.depth,
        },
        buildings,
        props,
        materials: d.materials.id,
        cells: d.cells.map(|c| Cells {
            size: c.size,
            load: c.load.unwrap_or(0.0),
        }),
        hlod: d.hlod,
        terrain: d.terrain.map(on_terrain).transpose()?,
    })
}

/// The part of a terrain's section that is a street's pavement.
pub(super) const PAVEMENT: &str = "pavement";

/// The terrain a layout is laid on, its section checked.
pub(crate) fn on_terrain(t: input::Terrain) -> Result<OnTerrain, String> {
    let section = match t.section {
        Some(s) => og_generation::corridor_section(&s.into_inner()),
        None => og_worldgen::corridor::Section {
            parts: ["deck", "pavement"]
                .map(|name| og_worldgen::corridor::Part {
                    name: name.into(),
                    width: 1.0,
                    top: [0.0; 2],
                    layer: None,
                    on: og_worldgen::corridor::On::All,
                    beside: Default::default(),
                })
                .to_vec(),
            ..og_generation::corridor_section(&Default::default())
        },
    };
    if (section.parts.iter().position(|p| p.name == PAVEMENT)).is_none_or(|k| k == 0) {
        return Err(format!(
            "terrain.section: needs the roadway's parts and after them one named `{PAVEMENT}`"
        ));
    }
    Ok(OnTerrain {
        id: t.terrain.id,
        section,
        vary: (t.vary).map_or(og_worldgen::vary::Vary::EVEN, |v| {
            og_generation::corridor_vary(&v.into_inner())
        }),
        smooth: t.smooth.unwrap_or(40.0),
        bank: t.bank.unwrap_or(6.0),
    })
}

/// A material of a library: what it is drawn with and what it covers.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Material {
    pub name: String,
    pub labels: Vec<String>,
    pub weight: f64,
    /// The metres one texture covers, across and up.
    pub tile: [f64; 2],
    /// Keep the raw metric v for ground-up aging, not a map's repeat and phase.
    pub metric_height: bool,
    /// Each building's own brightness and warmth, up to these either way.
    pub value: f64,
    pub warmth: f64,
    /// What its maps show, for an image model to draw (`brief`), and
    /// whether that is a facade module (`facade: true`) rather than a
    /// tileable surface. `og brief materials` reads them; the cook also keeps
    /// a facade's bottom image row at the building's base.
    pub brief: Option<String>,
    /// Explicit input image for cook-time map preparation; asset-root relative.
    pub generate: Option<String>,
    pub facade: bool,
    /// How many metres of height the source image's darkest to lightest
    /// span, for the normal map `og-materials` derives (0: none;
    /// below 0, the lighter is lower, as pale mortar between bricks).
    pub relief: f64,
    /// Metres beyond which the source image's brightness trends are
    /// divided out before its maps are made.
    pub flatten: Option<f64>,
    /// Linear roughness at black and white; optional derived packed map.
    pub roughness_range: Option<[f64; 2]>,
    /// Cavity darkening strength and sampling radius in texels.
    pub occlusion: Option<[f64; 2]>,
    /// The look's shape language, which the maps it makes are drawn in.
    pub form: og_core::form::Form,
    /// What makes its maps, when they are no images of the author's.
    pub pattern: Option<og_api::wire::SurfaceDesc>,
    /// The rooms behind its panes, where it is a storey's windows
    /// (`buildings::windows`); 0 as the library has it.
    pub window_rooms: u32,
    /// Kept as drawn, clear of what a style prints or paints over it
    /// (`StandardMaterialDesc.paintDetail`): a door's leaf in a style.
    pub kept: bool,
    /// Native glTF surface fields; maps name asset ids.
    pub fields: crate::cook::source_schemas::world::materials::Material,
}
