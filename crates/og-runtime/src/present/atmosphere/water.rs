//! Water drawn: each og.Water with its form ([`crate::bind::water`]) as
//! og-render's bodies (an og.TerrainWater's lakes, rivers and sea each a
//! body of its own form and medium), with the physics' wave heights and
//! wakes; and og.Water2D over an og.WaterLine.

use super::rgb;
use crate::bind::physics_ext::Reader;
use crate::bind::water::{self, Form, WaterRow};
use crate::host::codec::Rec;
use crate::host::wire::{self as wire, Color, record};
use crate::present::extract::{Hierarchy, RenderState, column_rows};
use crate::present::fx::sorted_column_rows;
use glam::{Mat4, Vec2, Vec3, Vec4};
use og_core::IdMap;
use og_ecs::{Entity, World};
use og_render::{
    LakeForm, LakeOutline, RiverForm, SeaForm, Water2d, WaterBody, WaterCut, WaterForm,
    WaterHeights, WaterMedium, WaterOptics, WaterReflection, WaterShore, WaterWakes,
};
use std::sync::Arc;

fn read_water_line<R: Rec>(rec: &R) -> record::WaterLine {
    let d = record::WaterLine::default();
    let f = |k: &str, def: f32| rec.num(k).map_or(def, |v| v as f32);
    record::WaterLine {
        width: f("width", d.width),
        depth: f("depth", d.depth),
        columns: rec.uint("columns").map_or(d.columns, |v| v as u32),
        damping: f("damping", d.damping),
        splash: f("splash", d.splash),
        buoyancy: f("buoyancy", d.buoyancy),
        drag: f("drag", d.drag),
    }
}

fn read_water_2d<R: Rec>(rec: &R) -> record::Water2D {
    let d = record::Water2D::default();
    let f = |k: &str, def: f32| rec.num(k).map_or(def, |v| v as f32);
    let col = |k: &str, def: Color| Color {
        r: rec.lane(k, "r").map_or(def.r, |v| v as f32),
        g: rec.lane(k, "g").map_or(def.g, |v| v as f32),
        b: rec.lane(k, "b").map_or(def.b, |v| v as f32),
    };
    record::Water2D {
        top: col("top", d.top),
        top_opacity: f("topOpacity", d.top_opacity),
        bottom: col("bottom", d.bottom),
        bottom_opacity: f("bottomOpacity", d.bottom_opacity),
        lip: col("lip", d.lip),
        lip_width: f("lipWidth", d.lip_width),
        layer: rec.int("layer").map_or(d.layer, |v| v as i32),
    }
}

/// The medium an og.Water's `medium` names, or `form`'s by its form.
fn medium(medium: wire::WaterMedium, form: WaterMedium) -> WaterMedium {
    match medium {
        wire::WaterMedium::Auto => form,
        wire::WaterMedium::Ocean => WaterMedium::Ocean,
        wire::WaterMedium::Coastal => WaterMedium::Coastal,
        wire::WaterMedium::Lake => WaterMedium::Lake,
        wire::WaterMedium::River => WaterMedium::River,
        wire::WaterMedium::Glacial => WaterMedium::Glacial,
        wire::WaterMedium::Murky => WaterMedium::Murky,
        wire::WaterMedium::Muddy => WaterMedium::Muddy,
    }
}

/// `medium`'s optics, with og.Water's own absorption and scattering in
/// place of its where they are set (not 0 0 0).
fn optics(w: &record::Water, medium: WaterMedium) -> WaterOptics {
    let preset = medium.optics();
    let own = |c: &Color, preset: Vec3| {
        let c = rgb(c).max(Vec3::ZERO);
        if c.is_finite() && c != Vec3::ZERO {
            c
        } else {
            preset
        }
    };
    WaterOptics {
        absorption: own(&w.absorption, preset.absorption),
        scattering: own(&w.scattering, preset.scattering),
    }
}

/// The bodies cutting an og.Water in its last ticks, as the physics keeps
/// them.
fn wakes_of(w: og_physics::Wakes, place: Vec2, waves: Vec<og_env::stir::WaveTile>) -> WaterWakes {
    WaterWakes {
        place,
        epoch: w.epoch,
        wave_speed: w.wave_speed,
        keep: w.keep,
        splash: w.splash,
        dt: w.dt,
        waves,
        drips: w.drips,
        plunges: w.plunges.into(),
        ticks: w
            .ticks
            .into_iter()
            .map(|(tick, cuts)| {
                let cuts = cuts
                    .into_iter()
                    .map(|c| WaterCut {
                        entity: c.entity,
                        min: c.min,
                        max: c.max,
                        centre: c.centre,
                        half: c.half,
                        axis: c.axis,
                        draft: c.draft,
                        speed: c.speed,
                        part: c.part,
                        through: c.through,
                        rim: c.rim,
                        level: c.level,
                        stir: c.stir,
                    })
                    .collect();
                (tick, cuts)
            })
            .collect(),
    }
}

/// The wet tracks of what came out of the water at `place`, drying.
fn tracks(w: &og_physics::Wakes, place: Vec3, out: &mut Vec<og_render::Decal>) {
    /// How dark and how smooth soaked ground is, and how deep a mark reaches.
    const DARK: f32 = 0.5;
    const SMOOTH: f32 = 0.4;
    const DEEP: f32 = 0.4;
    let Some(&(now, _)) = w.ticks.back() else {
        return;
    };
    out.extend(w.tracks.iter().filter_map(|t| {
        let age = now.saturating_sub(t.tick) as f32 * w.dt / og_physics::Wakes::DRIES;
        let wet = t.wet * (1.0 - age);
        if wet <= 0.0 {
            return None;
        }
        // A mark is round and soft: longer and wider than its stretch.
        let size = t.half * Vec2::new(3.0, 3.4);
        let along = t.axis.perp();
        Some(og_render::Decal {
            transform: Mat4::from_cols(
                Vec3::new(t.axis.x, 0.0, t.axis.y).extend(0.0) * size.x,
                Vec3::new(-along.x, 0.0, -along.y).extend(0.0) * size.y,
                Vec4::Y * DEEP,
                Vec3::new(place.x + t.foot.x, t.foot.y, place.z + t.foot.z).extend(1.0),
            ),
            color: [DARK, DARK, DARK, 0.75 * wet],
            roughness: SMOOTH,
            wet: true,
            angle_fade_degrees: 60.0,
            ..Default::default()
        })
    }));
}

/// What a frame's water reads besides the water's rows.
struct Ctx<'a> {
    engine: u32,
    reader: Reader<'a>,
    terrain_layout: Option<&'a crate::host::codec::Layout>,
    /// og.Wind's horizontal velocity, for a sea that names no wind.
    wind: Vec2,
}

impl Ctx<'_> {
    fn current(&self, bed: &Arc<og_env::river::River>) -> Arc<og_env::river::River> {
        crate::engine::engine(self.engine)
            .map_or_else(|_| bed.clone(), |eng| eng.modules.water.current(bed))
    }

    /// An og.Sea at `position` over `size` (or endless) on `seabed`.
    fn sea(
        &self,
        terrains: &crate::bind::terrain::TerrainState,
        sea: &record::Sea,
        seabed: u64,
        position: Vec3,
        size: Vec2,
        endless: bool,
    ) -> SeaForm {
        let state = water::sea_state(sea, self.wind);
        let hs = water::ocean_of(self.engine, &state).map_or(0.0, |o| o.significant_height());
        let shore = water::sea_shore(
            terrains,
            self.terrain_layout,
            &self.reader,
            seabed,
            position,
            size,
            endless,
            hs,
            sea.shore_waves,
        )
        .map(|(field, trains)| WaterShore {
            origin: field.origin,
            field,
            trains,
        });
        SeaForm {
            state,
            endless,
            size,
            shore,
            mist: sea.mist.max(0.0),
        }
    }
}

/// og.Water's common part as `body`'s, in the `form`'s `transform`.
fn body(w: &record::Water, transform: Mat4, optics: WaterOptics, form: WaterForm) -> WaterBody {
    WaterBody {
        transform,
        optics,
        foam_color: rgb(&w.foam),
        foam: w.foam_amount.max(0.0),
        depth: w.depth.max(0.0),
        caustics: w.caustics.max(0.0),
        reflection: match w.reflection {
            wire::WaterReflection::Auto => WaterReflection::Auto,
            wire::WaterReflection::Planar => WaterReflection::Planar,
        },
        underwater: w.underwater,
        disturbance: w.disturbance.max(0.0),
        splash: w.splash.max(0.0),
        soaked: 0.0,
        form,
        heights: None,
        wakes: None,
    }
}

/// og.Water and og.Water2D into `rs.scene`.
pub(super) fn extract(world: &World, rs: &mut RenderState, h: &mut Hierarchy) {
    let engine = rs.engine;
    let RenderState {
        scene,
        draw,
        geometries,
        terrain,
        ids,
        notes,
        ..
    } = rs;
    #[cfg(feature = "publish")]
    let _ = &notes;
    scene.world.water.clear();
    scene.sprite.water_2d.clear();
    ids.water.clear();
    ids.water_2d.clear();
    let layouts = &draw.atmo;
    let physics = layouts.physics.as_ref();
    let reader = Reader::World(world);
    let mut rows = water::rows(&reader, &layouts.water).unwrap_or_default();
    #[cfg(not(feature = "publish"))]
    for (e, _) in crate::present::fx::read_rows::<record::TerrainWater>(
        world,
        layouts.water.terrain_water.as_ref(),
    ) {
        if !rows.iter().any(|row| row.entity == e) {
            notes.push(format!(
                "og.TerrainWater on {} has no og.Water, so its terrain's rivers, lakes and sea are not there: add og.Water to the entity",
                Entity::from_bits(e),
            ));
        }
    }
    if !rows.is_empty() {
        let ctx = Ctx {
            engine,
            wind: water::world_wind(&reader, &layouts.water).unwrap_or_default(),
            reader,
            terrain_layout: draw.terrain.as_ref(),
        };
        for row in &mut rows {
            let entity = Entity::from_bits(row.entity);
            let heights = physics
                .and_then(|p| p.water_heights(entity))
                .map(|w| WaterHeights {
                    resolution: w.resolution,
                    size: w.size,
                    heights: Arc::from(w.heights),
                });
            let m = h.world_of(row.entity);
            if let Form::Sea(sea) = &mut row.form {
                let at = m.w_axis.truncate();
                sea.seabed =
                    crate::bind::seabed::under(terrain, ctx.terrain_layout, &ctx.reader, sea, at)
                        .unwrap_or(0);
            }
            let wakes = physics.and_then(|p| Some((p.water_wakes(entity)?, p.water_waves(entity))));
            let wakes = wakes.map(|(w, waves)| {
                tracks(&w, m.w_axis.truncate(), &mut scene.effects.decals);
                Arc::new(wakes_of(w, Vec2::new(m.w_axis.x, m.w_axis.z), waves))
            });
            let start = scene.world.water.len();
            bodies(&ctx, row, m, heights, scene, geometries, terrain);
            let state = crate::engine::engine(engine).ok();
            for (sub_id, b) in scene.world.water[start..].iter_mut().enumerate() {
                b.wakes.clone_from(&wakes);
                // In the order the tick's bodies have them (`waters_cached`).
                b.soaked = state.as_ref().map_or(0.0, |eng| {
                    eng.modules.water.soaked(row.entity, sub_id as u32)
                });
            }
            ids.water.resize(scene.world.water.len(), row.entity);
        }
    }
    // 2D water over its spring line.
    let mut lines: IdMap<u64, record::WaterLine> = IdMap::new();
    if let Some(line_layout) = layouts.water_line.as_ref() {
        let cols = column_rows(world, line_layout);
        for (e, rec) in sorted_column_rows(&cols) {
            lines.insert(e, read_water_line(&rec));
        }
    }
    if let Some(w2d_layout) = layouts.water_2d.as_ref() {
        let cols = column_rows(world, w2d_layout);
        for (e, rec) in sorted_column_rows(&cols) {
            let (Some(line), Some(p)) = (lines.get(&e), physics) else {
                continue;
            };
            let v = read_water_2d(&rec);
            let at = h.world_of(e).transform_point3(Vec3::ZERO);
            let width = line.width;
            let surface = p
                .water_line(Entity::from_bits(e))
                .unwrap_or_else(|| vec![0.0; line.columns.max(2) as usize]);
            scene.sprite.water_2d.push(Water2d {
                origin: Vec2::new(at.x - width * 0.5, at.y),
                width,
                depth: line.depth,
                surface,
                top: rgb(&v.top).extend(v.top_opacity),
                bottom: rgb(&v.bottom).extend(v.bottom_opacity),
                lip: rgb(&v.lip).extend(0.9),
                lip_width: v.lip_width,
                layer: v.layer,
                z: at.z,
            });
            ids.water_2d.push(e);
        }
    }
}

/// One og.Water's bodies into `scene.world.water`, its entity at `m`
/// (its pose with its parents' and its scale): one, or an
/// og.TerrainWater's lakes, rivers and sea.
fn bodies(
    ctx: &Ctx<'_>,
    row: &WaterRow,
    m: Mat4,
    heights: Option<WaterHeights>,
    scene: &mut og_render::RenderScene,
    geometries: &crate::world::assets::Slots<og_render::MeshHandle>,
    terrains: &mut crate::bind::terrain::TerrainState,
) {
    let w = &row.water;
    let (_, r, t) = m.to_scale_rotation_translation();
    let level = Mat4::from_rotation_translation(water::level(r), t);
    let out = |scene: &mut og_render::RenderScene, b: WaterBody| scene.world.water.push(b);
    match &row.form {
        Form::Sea(sea) => {
            let form = ctx.sea(terrains, sea, sea.seabed, t, sea.size, sea.endless);
            let optics = optics(w, medium(w.medium, WaterMedium::Ocean));
            out(scene, body(w, level, optics, WaterForm::Sea(form)));
        }
        Form::Lake(lake) => {
            let optics = optics(w, medium(w.medium, WaterMedium::Lake));
            let outline = if lake.geometry != 0 {
                // Drawn over that mesh, in the entity's frame (scale included).
                let Some(&handle) = geometries.get((lake.geometry & 0xffff_ffff) as usize) else {
                    return;
                };
                let Some(field) = crate::engine::engine(ctx.engine)
                    .ok()
                    .and_then(|eng| water::water_mesh(&eng, scene, lake.geometry, handle, m))
                else {
                    return;
                };
                LakeOutline::Mesh {
                    mesh: handle,
                    field,
                }
            } else {
                LakeOutline::Rect(lake.size)
            };
            let transform = match (&outline, &heights) {
                (LakeOutline::Mesh { .. }, _) => m,
                // og.WaterSurface's field is centred on the entity and unrotated.
                (LakeOutline::Rect(_), Some(_)) => Mat4::from_translation(t),
                (LakeOutline::Rect(_), None) => level,
            };
            let form = WaterForm::Lake(LakeForm {
                outline,
                exposure: lake.exposure.clamp(0.0, 1.0),
                seep: lake.seep.max(0.0),
            });
            out(
                scene,
                WaterBody {
                    heights,
                    ..body(w, transform, optics, form)
                },
            );
        }
        Form::River(river) => {
            let Some(course) = water::river_of(ctx.engine, river) else {
                return;
            };
            let optics = optics(w, medium(w.medium, WaterMedium::River));
            let form = WaterForm::River(RiverForm {
                course: ctx.current(&course),
                mist: river.mist.max(0.0),
                fluids: Vec::new(),
                air: Vec::new(),
            });
            // The course is in the scene's frame, the tick's own record.
            out(scene, body(w, Mat4::IDENTITY, optics, form));
        }
        Form::Terrain {
            terrain: tw,
            sea,
            lake,
            river,
        } => {
            let Some(placed) = crate::bind::terrain_water::waters_of(
                terrains,
                ctx.terrain_layout,
                &ctx.reader,
                tw.terrain,
            ) else {
                return;
            };
            // Each lake over its mesh, each river its ribbon, the sea over
            // the terrain as its seabed, each of its own medium.
            let lake_optics = optics(w, medium(tw.lake_medium, WaterMedium::Lake));
            let meshes = crate::bind::terrain_water::lake_meshes(terrains, scene, placed.index);
            for (k, field, deepest) in &placed.lakes {
                let form = WaterForm::Lake(LakeForm {
                    outline: LakeOutline::Mesh {
                        mesh: meshes[*k],
                        field: field.clone(),
                    },
                    exposure: lake.exposure.clamp(0.0, 1.0),
                    seep: lake.seep.max(0.0),
                });
                let b = body(w, placed.model, lake_optics, form);
                out(
                    scene,
                    WaterBody {
                        depth: deepest + 1.0,
                        ..b
                    },
                );
            }
            let river_optics = optics(w, medium(tw.river_medium, WaterMedium::River));
            for (course, deepest) in &placed.rivers {
                let form = WaterForm::River(RiverForm {
                    course: ctx.current(course),
                    mist: river.mist.max(0.0),
                    fluids: Vec::new(),
                    air: Vec::new(),
                });
                let b = body(w, Mat4::IDENTITY, river_optics, form);
                out(
                    scene,
                    WaterBody {
                        depth: deepest + 1.0,
                        ..b
                    },
                );
            }
            if let Some(sea_y) = placed.sea_level {
                let at = Vec3::new(placed.centre.x, sea_y, placed.centre.z);
                let form = ctx.sea(terrains, sea, tw.terrain, at, placed.size, sea.endless);
                let optics = optics(w, medium(tw.sea_medium, WaterMedium::Ocean));
                let transform = Mat4::from_rotation_translation(water::level(placed.rotation), at);
                out(scene, body(w, transform, optics, WaterForm::Sea(form)));
            }
        }
    }
}
