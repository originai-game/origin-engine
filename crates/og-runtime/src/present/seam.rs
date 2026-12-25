//! Which models and meshes blend into the ground where they stand in it
//! (og.Model.seam, og.Mesh.seam) and how far up, and which run into each
//! other where they touch: the shares the renderer's seams are drawn by
//! ([`og_render::InstanceFx::seam`], [`og_render::InstanceFx::join`]).
//!
//! `auto`, the default, blends what stands: nothing under a dynamic or
//! kinematic og.RigidBody or an og.CharacterController, and nothing that has
//! moved since it was first drawn. What starts moving loses its seam over
//! [`SECONDS`], so it never pops, and does not get it back. Growing or
//! shrinking in place is no move. How far up is measured by how far it rises
//! over the ground it stands on, not by its box: gravel, leaves or paving
//! laid over a whole floor in one mesh is wide and, on a slope, tall, but
//! lies on the ground and keeps its look. The ground is the loaded
//! terrains' own heights, not the tiles drawn: what is there from the first
//! frame blends from it. A posed model, a crowd's, a fractured one's chunks
//! and what carries its own weather (og.Weathered) keep hard edges whatever
//! the setting.
//!
//! `join` blends into the ground as `auto` does, and into whatever else has
//! it; a rock's geometry ([`RenderScene::mesh_joins`]) has it under `auto`.
//! That needs no ground.
//!
//! Presentation only, and it remembers: what moved is known from the frames
//! drawn, not from the world, so it is neither hashed nor saved, and after a
//! load or a restore to an earlier tick what stands there starts anew.

use crate::bind::terrain::{GroundAt, Loaded};
use crate::host::codec::{Rec, Slot};
use crate::host::wire::{SeamMode, record};
use crate::present::extract::kept::RowIn;
use crate::present::extract::{DrawLayouts, Hierarchy, MeshRow, ModelLods, Parts, column_rows};
use glam::{DVec3, Mat4, Vec3};
use og_core::IdMap;
use og_ecs::World;
use og_render::{InstanceFx, MaterialHandle, MeshHandle, RenderScene};

/// How long the seam of what starts moving takes to go.
const SECONDS: f64 = 0.5;
/// How far (m), and by how much of a turn, something is from where it was
/// first drawn once it has moved: past what rounding does to a still thing
/// when og.WorldOrigin shifts.
const MOVED: f64 = 0.01;
const TURNED: f32 = 0.01;
/// How many of its vertices a thing's rise over the ground is read at, and
/// the share of them that may stand higher: a stone or two among gravel.
const POINTS: usize = 64;
const HIGHER: usize = 10;

/// One drawn entity, as first seen.
struct Stand {
    entity: u64,
    /// Its place in the absolute world and its axes' directions.
    place: DVec3,
    axes: [Vec3; 3],
    /// The frame time in ticks it left its place at.
    left: Option<f64>,
    /// What its size was read from, and its box in its own space.
    shape: Option<(u64, [Vec3; 2])>,
    /// How far (m) it rises over the ground, and its height then; `None`:
    /// no ground under it.
    rise: Option<(f32, Option<f32>)>,
}

/// The stands of one kind of row, in the rows' order.
#[derive(Default)]
struct Stands(Vec<Stand>);

/// The frame being read: its time in ticks and a tick's length.
#[derive(Clone, Copy, Default)]
struct Now {
    at: f64,
    ticks: f64,
    zero: DVec3,
}

#[derive(Default)]
pub(crate) struct Seams {
    models: Stands,
    meshes: Stands,
    /// The entities that move by themselves this frame, once read.
    movers: Option<IdMap<u64, ()>>,
    /// Each model's box in its own space, by its asset, and each mesh's by
    /// its handle, with what it was read from (its parts' address, its
    /// revision).
    models_box: IdMap<u64, (u64, [Vec3; 2])>,
    meshes_box: IdMap<u64, (u64, [Vec3; 2])>,
    now: Now,
    /// The terrains drawn, and whether they are not the last frame's: what
    /// stood over none then looks for one again.
    grounds: Vec<GroundAt>,
    again: bool,
}

/// What a thing's rise is read from.
#[derive(Clone, Copy)]
pub(crate) struct On<'a> {
    pub scene: &'a RenderScene,
    pub loaded: &'a Loaded,
}

fn directions(m: &Mat4) -> [Vec3; 3] {
    [m.x_axis, m.y_axis, m.z_axis].map(|a| a.truncate().normalize_or_zero())
}

/// The height (m) of the box `b` drawn at `m`.
fn height(m: &Mat4, [lo, hi]: [Vec3; 2]) -> f32 {
    let up = Vec3::new(m.x_axis.y, m.y_axis.y, m.z_axis.y).abs();
    up.dot(hi - lo)
}

fn union(boxes: impl Iterator<Item = [Vec3; 2]>) -> Option<[Vec3; 2]> {
    boxes.reduce(|a, b| [a[0].min(b[0]), a[1].max(b[1])])
}

fn placed(m: &Mat4, [lo, hi]: [Vec3; 2]) -> [Vec3; 2] {
    let (centre, half) = ((lo + hi) * 0.5, (hi - lo) * 0.5);
    let at = m.transform_point3(centre);
    let reach = m.x_axis.truncate().abs() * half.x
        + m.y_axis.truncate().abs() * half.y
        + m.z_axis.truncate().abs() * half.z;
    [at - reach, at + reach]
}

impl Stands {
    /// Brings the list to the rows' `entities`, in order: those it knew stay
    /// as they were first seen.
    fn follow(&mut self, entities: impl ExactSizeIterator<Item = u64> + Clone) {
        let same = (self.0.iter().zip(entities.clone()))
            .take_while(|(s, e)| s.entity == *e)
            .count();
        if same == self.0.len() && same == entities.len() {
            return;
        }
        let mut known: IdMap<u64, Stand> = (self.0.drain(same..)).map(|s| (s.entity, s)).collect();
        self.0.extend(entities.skip(same).map(|entity| {
            known.remove(&entity).unwrap_or(Stand {
                entity,
                place: DVec3::NAN,
                axes: [Vec3::ZERO; 3],
                left: None,
                shape: None,
                rise: None,
            })
        }));
    }
}

impl Stand {
    /// How much of its seam it has, 0 to 1, drawn at `m` now.
    fn share(&mut self, mode: SeamMode, m: &Mat4, mover: bool, now: Now) -> f32 {
        let place = m.w_axis.truncate().as_dvec3() + now.zero;
        if self.place.is_nan() {
            self.place = place;
            self.axes = directions(m);
            if mover {
                self.left = Some(f64::NEG_INFINITY);
            }
        } else if self.left.is_none() {
            // A thing scaled to nothing on an axis has no direction there.
            let turned = (self.axes.iter().zip(directions(m))).any(|(a, b)| {
                *a != Vec3::ZERO && b != Vec3::ZERO && a.distance_squared(b) > TURNED * TURNED
            });
            if mover || turned || self.place.distance_squared(place) > MOVED * MOVED {
                self.left = Some(now.at);
            }
        }
        match (mode, self.left) {
            (SeamMode::Off, _) => 0.0,
            (SeamMode::On, _) | (SeamMode::Auto | SeamMode::Join, None) => 1.0,
            (SeamMode::Auto | SeamMode::Join, Some(left)) => {
                (1.0 - (now.at - left).max(0.0) / now.ticks).max(0.0) as f32
            }
        }
    }

    /// `share` of the widest seam `reach` of its materials in fifteenths, no
    /// farther up than [`InstanceFx::SEAM_OF_HEIGHT`] of `tall`: none where
    /// that is under [`InstanceFx::SEAM_LEAST`].
    fn fifteenths(share: f32, reach: f32, tall: f32) -> u8 {
        let low = tall * InstanceFx::SEAM_OF_HEIGHT;
        if share <= 0.0 || reach.min(low) < InstanceFx::SEAM_LEAST {
            return 0;
        }
        (15.0 * share * (low / reach).min(1.0)).ceil() as u8
    }

    /// `share` of how far from where it touches another it blends into it, in
    /// sevenths of the seam `reach`, drawn at `m`: over a quarter of its
    /// height at most, as up from the ground.
    fn sevenths(&self, share: f32, reach: f32, m: &Mat4) -> u8 {
        let high = self.shape.map_or(0.0, |(_, shape)| height(m, shape));
        let low = (high * InstanceFx::SEAM_OF_HEIGHT).min(InstanceFx::JOIN_MOST);
        if share <= 0.0 || reach.min(low) < InstanceFx::SEAM_LEAST {
            return 0;
        }
        (7.0 * share * (low / reach).min(1.0)).ceil() as u8
    }

    /// How tall (m) it stands at `m`: where the game says it blends, its
    /// height; else how far it rises over the ground, read where `parts`
    /// (each mesh and its place) are.
    fn tall<'a>(
        &mut self,
        (mode, m): (SeamMode, &Mat4),
        on: On<'_>,
        (grounds, again): (&[GroundAt], bool),
        parts: impl ExactSizeIterator<Item = (MeshHandle, Option<&'a Mat4>)>,
    ) -> f32 {
        let Some((_, shape)) = self.shape else {
            return 0.0;
        };
        let high = height(m, shape);
        if mode == SeamMode::On {
            return high;
        }
        match self.rise {
            // What grows in place is measured again as it does.
            Some((then, Some(rise))) if (high - then).abs() <= 0.02 * then => return rise,
            Some((_, None)) if !again => return 0.0,
            _ => {}
        }
        let rise = rise(on, grounds, m, shape, parts);
        self.rise = Some((high, rise));
        rise.unwrap_or(0.0)
    }
}

/// How far (m) the parts drawn at `m` rise over the ground they stand on:
/// all but a [`HIGHER`]th of them. `None` where there is no ground under the
/// middle of their box `shape`.
fn rise<'a>(
    On { scene, loaded }: On<'_>,
    grounds: &[GroundAt],
    m: &Mat4,
    shape: [Vec3; 2],
    parts: impl ExactSizeIterator<Item = (MeshHandle, Option<&'a Mat4>)>,
) -> Option<f32> {
    let middle = m.transform_point3((shape[0] + shape[1]) * 0.5);
    let below = loaded.height_over(grounds, middle)?;
    let each = (POINTS / parts.len().max(1)).max(4);
    let mut over: Vec<f32> = Vec::with_capacity(POINTS);
    for (mesh, local) in parts {
        let place = local.map_or(*m, |l| *m * *l);
        let vertices = scene.mesh(mesh).map_or(&[][..], |d| &d.vertices[..]);
        let step = vertices.len().div_ceil(each).max(1);
        over.extend((vertices.iter().step_by(step)).filter_map(|v| {
            let at = place.transform_point3(Vec3::from(v.position));
            loaded.height_over(grounds, at)
        }));
    }
    over.sort_unstable_by(f32::total_cmp);
    let k = over.len().checked_sub(1 + over.len() / HIGHER);
    Some(k.map_or_else(
        // Drawn from no vertices the scene holds: its box's top.
        || placed(m, shape)[1].y - middle.y + below,
        |k| over[k],
    ))
}

/// The widest seam of the materials it draws with (m).
fn reach(scene: &RenderScene, materials: impl Iterator<Item = MaterialHandle>) -> f32 {
    materials
        .filter_map(|m| scene.standard_material(m))
        .fold(0.0, |w, m| w.max(m.seam_reach()))
}

impl Seams {
    /// The frame at time `at` in ticks, whose world's zero is at `zero`.
    pub(crate) fn frame(
        &mut self,
        (world, h): (&World, &mut Hierarchy),
        (layouts, loaded): (&DrawLayouts, &Loaded),
        at: f64,
        zero: DVec3,
    ) {
        let grounds: Vec<GroundAt> = crate::bind::physics_ext::Reader::World(world)
            .typed_rows::<record::Terrain>(layouts.terrain.as_ref())
            .unwrap_or_default()
            .into_iter()
            .filter(|(_, v)| v.visible)
            .filter_map(|(e, v)| {
                let i = crate::world::assets::index_of(v.data as f64)?;
                loaded.placed(i, h.world_of(e))
            })
            .collect();
        self.again = grounds != self.grounds;
        self.grounds = grounds;
        // Back before the last frame: another world's past.
        if at < self.now.at {
            self.models.0.clear();
            self.meshes.0.clear();
        }
        self.now = Now {
            at,
            ticks: SECONDS / f64::from(world.time().dt().max(1e-6)),
            zero,
        };
        self.movers = None;
    }

    fn read_movers(&mut self, (world, layouts): (&World, &DrawLayouts)) {
        if self.movers.is_some() {
            return;
        }
        let mut movers = IdMap::default();
        if let Some(layout) = &layouts.body {
            let kind = Slot::of(layout, "kind");
            for (e, v) in column_rows(world, layout).iter() {
                if v.text(&kind).as_deref() != Some("fixed") {
                    movers.insert(e, ());
                }
            }
        }
        if let Some(layout) = &layouts.character {
            for (e, _) in column_rows(world, layout).iter() {
                movers.insert(e, ());
            }
        }
        self.movers = Some(movers);
    }

    fn mover(movers: &Option<IdMap<u64, ()>>, h: &Hierarchy, e: u64) -> bool {
        let Some(movers) = movers else { return false };
        !movers.is_empty() && h.nearest(e, |x| movers.get(&x).copied()).is_some()
    }

    /// Writes each og.Model row's shares into its look.
    pub(crate) fn models(
        &mut self,
        from: (&World, &DrawLayouts),
        on: On<'_>,
        h: &Hierarchy,
        lods: &IdMap<u64, ModelLods>,
        parts: &[std::borrow::Cow<'_, Parts>],
        rows: &mut [RowIn],
    ) {
        if self.grounds.is_empty() && !rows.iter().any(|r| r.seam == SeamMode::Join) {
            self.models.0.clear();
            return;
        }
        self.read_movers(from);
        let scene = on.scene;
        self.models.follow(rows.iter().map(|r| r.entity));
        let mut models = std::mem::take(&mut self.models);
        for ((r, stand), parts) in rows.iter_mut().zip(&mut models.0).zip(parts) {
            let mover = stand.left.is_none() && Self::mover(&self.movers, h, r.entity);
            let share = stand.share(r.seam, &r.matrix, mover, self.now);
            if share <= 0.0 || r.posed || r.crowd || r.worn {
                continue;
            }
            let read = r.source as u64;
            if stand.shape.as_ref().is_none_or(|s| s.0 != read) {
                let known = self.models_box.get(&r.asset).filter(|b| b.0 == read);
                stand.shape = known.copied().or_else(|| {
                    let places = lods.get(&r.asset).map(|l| &l.places[..]);
                    let all = parts
                        .iter()
                        .enumerate()
                        .filter_map(|(k, (mesh, _, local))| {
                            (places.and_then(|p| p.get(k)).copied())
                                .or_else(|| Some(placed(local, bounds(scene, *mesh)?)))
                        });
                    let made = (read, union(all)?);
                    self.models_box.insert(r.asset, made);
                    Some(made)
                });
                stand.rise = None;
            }
            let reach = reach(scene, parts.iter().map(|p| p.1));
            if reach <= 0.0 {
                continue;
            }
            if r.seam == SeamMode::Join {
                r.look.fx.join = stand.sevenths(share, reach, &r.matrix);
            }
            if self.grounds.is_empty() {
                continue;
            }
            let places = parts.iter().map(|p| (p.0, Some(&p.2)));
            let grounds = (&self.grounds[..], self.again);
            let tall = stand.tall((r.seam, &r.matrix), on, grounds, places);
            r.look.fx.seam = Stand::fifteenths(share, reach, tall);
        }
        self.models = models;
    }

    /// The frame's og.Mesh rows, before [`Seams::mesh`] is asked of each.
    /// `rock`: whether a row draws a geometry that joins under `auto`.
    pub(crate) fn meshes(
        &mut self,
        from: (&World, &DrawLayouts),
        rows: &[MeshRow],
        rock: impl Fn(&MeshRow) -> bool,
    ) {
        let joins = |r: &MeshRow| match r.seam {
            SeamMode::Join => true,
            SeamMode::Auto => rock(r),
            SeamMode::On | SeamMode::Off => false,
        };
        if self.grounds.is_empty() && !rows.iter().any(joins) {
            self.meshes.0.clear();
            return;
        }
        self.read_movers(from);
        self.meshes.follow(rows.iter().map(|r| r.entity));
    }

    /// The shares of the `i`th row of [`Seams::meshes`], drawn at `m`: its
    /// seam's and its joint's.
    pub(crate) fn mesh(
        &mut self,
        i: usize,
        mode: SeamMode,
        (on, h): (On<'_>, &Hierarchy),
        (mesh, material): (MeshHandle, MaterialHandle),
        m: &Mat4,
    ) -> (u8, u8) {
        let scene = on.scene;
        let Some(stand) = self.meshes.0.get_mut(i) else {
            return (0, 0);
        };
        let mover = stand.left.is_none() && Self::mover(&self.movers, h, stand.entity);
        let share = stand.share(mode, m, mover, self.now);
        let reach = reach(scene, [material].into_iter());
        if share <= 0.0 || reach <= 0.0 {
            return (0, 0);
        }
        let read = ((mesh.index() as u64) << 32) ^ scene.mesh_revision(mesh.index());
        if stand.shape.as_ref().is_none_or(|s| s.0 != read) {
            let known = (self.meshes_box.get(&(mesh.index() as u64))).filter(|b| b.0 == read);
            stand.shape = known.copied().or_else(|| {
                let made = (read, bounds(scene, mesh)?);
                self.meshes_box.insert(mesh.index() as u64, made);
                Some(made)
            });
            stand.rise = None;
        }
        let joins = mode == SeamMode::Join || mode == SeamMode::Auto && scene.mesh_joins(mesh);
        let join = if joins {
            stand.sevenths(share, reach, m)
        } else {
            0
        };
        if self.grounds.is_empty() {
            return (0, join);
        }
        let grounds = (&self.grounds[..], self.again);
        let tall = stand.tall((mode, m), on, grounds, [(mesh, None)].into_iter());
        (Stand::fifteenths(share, reach, tall), join)
    }
}

fn bounds(scene: &RenderScene, mesh: MeshHandle) -> Option<[Vec3; 2]> {
    let (lo, hi) = scene.mesh(mesh)?.bounds()?;
    Some([lo, hi])
}
