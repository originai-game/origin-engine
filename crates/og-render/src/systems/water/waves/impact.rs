//! Waves against solid shores. Cut the steep faces at regular heights once,
//! then test the wetted faces at the waterline against the incoming orbit. The
//! same dated hit throws drops, wets the face and feeds the foam on landing.

use super::{WaveSystem, spray};
use crate::systems::water::{
    extent, fall::FallsFrame, foam::FoamImpact, plunge::Sheet, prepare::nearest_sea,
};
use crate::{MeshHandle, RenderScene, WaterBody, WaterForm, particles::InternalSystem};
use glam::{Mat4, Quat, Vec2, Vec3, Vec3Swizzles};
use og_env::ocean::{Coast, GRAVITY};
use std::collections::BTreeMap;

// Visit a short continuous run of coast at a time, off the crest survey's beat.
// Don't put an entire coast's inverse wave solves on one render frame.
const HZ: u64 = 12;
const MEMORY: u64 = 5 * HZ;
const BATCH: usize = 8;
const STEP: f32 = 0.25;
const REACH: f32 = 64.0;
const CELLS: usize = 64;

#[derive(Clone, Copy)]
struct Face {
    p: Vec3,
    normal: Vec3,
}

#[derive(Clone, Copy)]
struct Hit {
    at: Vec3,
    outward: Vec3,
    force: f32,
    up: f32,
}

#[derive(PartialEq, Eq, Hash)]
struct Solid {
    mesh: MeshHandle,
    revision: u64,
    transform: [u32; 16],
    centre: [u32; 2],
}

#[derive(Default)]
pub(super) struct Impacts {
    scene: Option<(u64, usize, Vec3, Vec2, f32, f32)>,
    bounds: rustc_hash::FxHashMap<MeshHandle, (u64, Option<(Vec3, Vec3)>)>,
    meshes: Vec<(MeshHandle, u64, Mat4)>,
    cuts: rustc_hash::FxHashMap<Solid, Cuts>,
    terrain: Vec<(usize, u64, Mat4)>,
    sites: Vec<Vec<Face>>,
    nearest: Vec<usize>,
    anchor: Vec2,
    history: std::collections::VecDeque<(u64, Vec<Hit>)>,
    flying: Vec<(f64, InternalSystem)>,
    wet: [[f32; 4]; 8],
}

// One column per square metre, one face per vertical step and facing.
// Keep both sides of thin posts, even when they occupy the same cell.
#[derive(Default)]
struct Cuts(BTreeMap<(i32, i32), Vec<Face>>);

impl Cuts {
    fn triangle(&mut self, [a, b, c]: [Vec3; 3], eye: Vec2, level: f32, band: f32) {
        let lo = a.min(b).min(c);
        let hi = a.max(b).max(c);
        if hi.y < level
            || lo.y > level + band
            || eye.distance_squared(eye.clamp(lo.xz(), hi.xz())) > REACH * REACH
        {
            return;
        }
        let normal = (b - a).cross(c - a).normalize_or_zero();
        if normal.xz().length_squared() < 0.25 {
            return;
        }
        let mut v = [a, b, c];
        v.sort_unstable_by(|a, b| a.y.total_cmp(&b.y));
        let [low, mid, high] = v;
        let mut y = level + ((lo.y - level).max(0.) / STEP).ceil() * STEP;
        // Small facets can fall wholly between two cuts.
        if y > hi.y {
            y = (lo.y + hi.y) * 0.5;
        }
        for k in 0..=((hi.y.min(level + band) - y) / STEP).floor() as i32 {
            let h = y + k as f32 * STEP;
            let cut =
                |u: Vec3, v: Vec3| u.lerp(v, ((h - u.y) / (v.y - u.y).max(1e-6)).clamp(0., 1.));
            let p = cut(low, high);
            let q = if h < mid.y {
                cut(low, mid)
            } else {
                cut(mid, high)
            };
            let line = q - p;
            let len = line.length().max(1e-5);
            let t = ((eye - p.xz()).dot(line.xz()) / (len * len)).clamp(0., 1.);
            let from = (t - REACH / len).max(0.);
            let to = (t + REACH / len).min(1.);
            let n = ((to - from) * len * 1.5).ceil().max(1.) as usize;
            for i in 0..n {
                let p = p + line * (from + (to - from) * (i as f32 + 0.5) / n as f32);
                if p.xz().distance_squared(eye) > REACH * REACH {
                    continue;
                }
                let cell = p.xz().floor().as_ivec2();
                let column = self.0.entry((cell.x, cell.y)).or_default();
                if !column
                    .iter()
                    .any(|f| (f.p.y - p.y).abs() < STEP * 0.5 && f.normal.dot(normal) > 0.7)
                {
                    column.push(Face { p, normal });
                }
            }
        }
    }
}

impl Impacts {
    fn gather(&mut self, scene: &RenderScene, i: usize, eye: Vec2, level: f32, band: f32) {
        // Keep a halo of cuts. Crossing a survey cell only reorders the
        // nearest columns; neither that nor moving a solid undoes a splash.
        let anchor = (eye / 32.).round() * 32.;
        let key = (scene.id(), i, scene.frame.origin, anchor, level, band);
        if let Some((id, sea, origin, ..)) = self.scene {
            if (id, sea) != (scene.id(), i) {
                *self = Self::default();
            } else if origin != scene.frame.origin {
                let shift = origin - scene.frame.origin;
                for (_, hits) in &mut self.history {
                    for hit in hits {
                        hit.at += shift;
                    }
                }
                for (_, system) in &mut self.flying {
                    system.transform.w_axis += shift.extend(0.);
                }
            }
        }
        let objects = &scene.objects;
        let world = &scene.world;
        let copies = world
            .scatters
            .iter()
            .filter_map(|draw| {
                let source = draw
                    .with
                    .and_then(|k| world.scatters.get(k))
                    .unwrap_or(draw);
                let from = source.instances.filter(|_| source.scatter.sway == 0.)?;
                let set = world.instance_sets.get(&from.set)?;
                let model = from.transform
                    * Mat4::from_translation(Vec3::from_array(set.origin.map(|o| o as f32)));
                Some(
                    set.instances
                        .iter()
                        .filter(move |item| item.kind == from.kind)
                        .map(move |item| (draw.mesh, model * item.transform())),
                )
            })
            .flatten();
        let meshes = objects
            .instances
            .iter()
            .enumerate()
            .filter_map(|(k, m)| {
                if (m.sway != 0. && scene.mesh_foliage(m.mesh).is_some())
                    || scene.mesh_simulated(m.mesh.index())
                    || (objects.previous_transforms.len() == objects.instances.len()
                        && objects
                            .previous_transforms
                            .get(k)
                            .is_some_and(|prev| *prev != m.transform))
                {
                    return None;
                }
                Some((m.mesh, m.transform))
            })
            .chain(
                world
                    .terrain_stamps
                    .iter()
                    .filter(|s| world.terrains.get(s.terrain).is_some_and(|t| t.visible))
                    .map(|s| (s.mesh, s.transform)),
            )
            .chain(copies)
            .filter_map(|(m, t)| {
                let rev = scene.mesh_revision(m.index());
                let cached = self.bounds.entry(m).or_insert((rev, None));
                if cached.0 != rev || cached.1.is_none() {
                    *cached = (rev, scene.mesh(m)?.bounds());
                }
                let (min, max) = cached.1?;
                let center = t.transform_point3((min + max) * 0.5);
                let half = glam::Mat3::from_mat4(t).abs() * ((max - min) * 0.5);
                (center.y + half.y >= level
                    && center.y - half.y <= level + band
                    && ((center.xz() - anchor).abs() - half.xz())
                        .max(Vec2::ZERO)
                        .length_squared()
                        <= REACH * REACH)
                    .then_some((m, rev, t))
            })
            .collect::<Vec<_>>();
        let terrains = world.terrains.iter().filter(|t| t.visible).map(|t| {
            (
                t.terrain.index(),
                scene.terrain_revision(t.terrain.index()),
                t.transform,
            )
        });
        if self.scene == Some(key)
            && meshes == self.meshes
            && terrains.clone().eq(self.terrain.iter().copied())
        {
            if self.anchor != (eye / 8.).round() * 8. {
                self.order(eye);
            }
            return;
        }
        if self
            .scene
            .is_some_and(|old| old.4 != level || old.5 != band)
        {
            self.cuts.clear();
        }
        self.scene = Some(key);
        self.meshes = meshes;
        self.terrain = terrains.collect();
        let mut cuts = Cuts::default();
        let mut previous = std::mem::take(&mut self.cuts);
        for &(handle, revision, model) in &self.meshes {
            let Some(mesh) = scene.mesh(handle) else {
                continue;
            };
            // Cut small solids about their own centre, so entering a new
            // window only costs the triangles that entered with it.
            let Some((min, max)) = self.bounds[&handle].1 else {
                continue;
            };
            let half = glam::Mat3::from_mat4(model).abs() * ((max - min) * 0.5);
            let centre = if half.xz().length_squared() <= REACH * REACH {
                model.transform_point3((min + max) * 0.5).xz()
            } else {
                anchor
            };
            let solid = Solid {
                mesh: handle,
                revision,
                transform: model.to_cols_array().map(f32::to_bits),
                centre: centre.to_array().map(f32::to_bits),
            };
            let part = previous.remove(&solid).unwrap_or_else(|| {
                let mut part = Cuts::default();
                let flip = model.determinant() < 0.;
                for tri in mesh.indices.as_chunks::<3>().0 {
                    let mut face = tri
                        .map(|j| model.transform_point3(mesh.vertices[j as usize].position.into()));
                    if flip {
                        face.swap(1, 2);
                    }
                    part.triangle(face, centre, level, band);
                }
                part
            });
            for (&cell, column) in &part.0 {
                if column[0].p.xz().distance_squared(anchor) <= REACH * REACH {
                    cuts.0.entry(cell).or_default().extend_from_slice(column);
                }
            }
            self.cuts.insert(solid, part);
        }
        for t in world.terrains.iter().filter(|t| t.visible) {
            let Some(data) = scene.terrain(t.terrain) else {
                continue;
            };
            let cell = data.cell();
            let half = data.size * 0.5;
            let inv = t.transform.inverse();
            let center = inv.transform_point3(anchor.extend(level).xzy()).xz();
            let radius = REACH
                * Vec2::new(
                    inv.row(0).truncate().length(),
                    inv.row(2).truncate().length(),
                );
            let grid = |p: Vec2| ((p + half).clamp(Vec2::ZERO, data.size) / cell).as_uvec2();
            let lo = grid(center - radius);
            let hi = grid(center + radius);
            let point = |x: u32, z: u32| {
                let at = Vec2::new(x as f32, z as f32) * cell - half;
                t.transform
                    .transform_point3(at.extend(data.at(x.into(), z.into())).xzy())
            };
            for z in lo.y..=hi.y.min(data.rows - 2) {
                for x in lo.x..=hi.x.min(data.columns - 2) {
                    if data.hole((Vec2::new(x as f32, z as f32) + 0.5) * cell - half) {
                        continue;
                    }
                    let (a, b, c, d) = (
                        point(x, z),
                        point(x + 1, z),
                        point(x, z + 1),
                        point(x + 1, z + 1),
                    );
                    cuts.triangle([a, c, b], anchor, level, band);
                    cuts.triangle([b, c, d], anchor, level, band);
                }
            }
        }
        self.sites = cuts.0.into_values().collect();
        self.order(eye);
    }

    fn order(&mut self, eye: Vec2) {
        self.anchor = (eye / 8.).round() * 8.;
        let at = |i: usize| self.sites[i][0].p.xz();
        self.nearest.clear();
        self.nearest.extend(0..self.sites.len());
        self.nearest
            .sort_by_key(|&i| at(i).distance_squared(self.anchor).to_bits());
        self.nearest.truncate(CELLS);
        // Walk the face rather than taking unrelated columns at the same
        // distance from the eye. Each batch starts at the nearest one left.
        for i in 1..self.nearest.len() {
            if i % BATCH == 0 {
                continue;
            }
            let p = at(self.nearest[i - 1]);
            let next = (i..self.nearest.len())
                .min_by_key(|&j| at(self.nearest[j]).distance_squared(p).to_bits())
                .unwrap();
            self.nearest[i..=next].rotate_right(1);
        }
    }
}

impl WaveSystem {
    pub(in crate::systems::water) fn impact(
        &mut self,
        scene: &RenderScene,
        eye: Vec3,
        share: f32,
        frame: &mut FallsFrame,
    ) {
        let bodies = &scene.world.water;
        let Some(i) = nearest_sea(bodies, eye) else {
            self.impacts = Impacts::default();
            return;
        };
        let body = &bodies[i];
        let WaterForm::Sea(sea) = &body.form else {
            return;
        };
        let Some((ocean, _)) = self.ocean(&sea.state).filter(|_| body.splash > 0.) else {
            self.impacts = Impacts::default();
            return;
        };
        let level = body.transform.w_axis.y;
        let impacts = &mut self.impacts;
        let seconds = extent::seconds(scene);
        let now = (seconds * HZ as f64 - 0.5).floor() as u64;
        let origin = scene.frame.origin.xz().as_dvec2();
        let coast = sea.shore.as_ref().map(|shore| Coast {
            shore: &shore.field,
            trains: shore.trains,
            zero: origin + (shore.origin - shore.field.origin).as_dvec2(),
        });
        if impacts.history.back().is_none_or(|(k, _)| *k != now)
            || impacts
                .scene
                .is_none_or(|key| key.0 != scene.id() || key.1 != i || key.2 != scene.frame.origin)
        {
            impacts.gather(
                scene,
                i,
                eye.xz(),
                level,
                ocean.significant_height().clamp(1., 10.),
            );
            let first = now.saturating_sub(MEMORY - 1);
            if impacts.history.back().is_some_and(|(k, _)| *k > now) {
                impacts.history.clear();
                impacts.flying.clear();
            }
            impacts.history.retain(|(k, _)| *k >= first);
            let start = impacts.history.back().map_or(first, |(k, _)| k + 1);
            let batches = impacts.nearest.len().div_ceil(BATCH).max(1);
            for k in start..=now {
                let birth = (k as f64 + 0.5) / HZ as f64;
                if birth > seconds {
                    break;
                }
                let water =
                    |at: Vec2| ocean.surface_near(origin + at.as_dvec2(), birth, coast.as_ref());
                let first = k as usize % batches * BATCH;
                let sites = impacts.nearest[first..]
                    .iter()
                    .take(BATCH)
                    .map(|&j| &impacts.sites[j]);
                let hits = survey(sites, body, level, water);
                if share * sea.mist > 0. && seconds - birth < 4. {
                    for (j, run) in hits
                        .chunk_by(|a, b| {
                            a.at.distance_squared(b.at) < 2.56 && a.outward.dot(b.outward) > 0.4
                        })
                        .enumerate()
                    {
                        let seed = 0x5ea1_0000_0000_0000 ^ (k << 8) ^ (j as u64 * 4);
                        let sheet = front(run, seed);
                        for system in sheet.water(birth, share * sea.mist, 1., 0.8) {
                            let end = birth + f64::from(sheet.lasts + system.emitter.lifetime[1]);
                            if end > seconds {
                                impacts.flying.push((end, body.throws(system)));
                            }
                        }
                        let peak = run.iter().max_by(|a, b| a.up.total_cmp(&b.up)).unwrap();
                        let wind = sea.state.wind.extend(0.).xzy();
                        let veil = (120. * sheet.much * share * sea.mist).round() as u32;
                        if veil > 0 && birth + 1.55 > seconds {
                            let dir = Vec3::Y * peak.up + wind * 0.12 + peak.outward;
                            let mut emitter = spray::spindrift((birth % 2.) as f32, veil, peak.up);
                            emitter.size = [0.08, 0.24];
                            emitter.color[3] = 0.12;
                            emitter.gravity += wind * 0.22;
                            emitter.speed = [0.36 * peak.up, 0.82 * peak.up];
                            emitter.shape = crate::EmitterShape::Cone {
                                angle_degrees: 24.,
                                radius: 0.38,
                            };
                            impacts.flying.push((
                                birth + 1.55,
                                body.throws(InternalSystem {
                                    start: 0,
                                    points: None,
                                    id: seed | 2,
                                    seed: seed | 2,
                                    transform: Mat4::from_rotation_translation(
                                        Quat::from_rotation_arc(Vec3::Y, dir.normalize()),
                                        peak.at + peak.outward * 0.28,
                                    ),
                                    emitter,
                                }),
                            ));
                        }
                    }
                }
                impacts.history.push_back((k, hits));
            }
        }
        impacts.flying.retain(|(end, _)| *end > seconds);
        frame
            .spray
            .extend(impacts.flying.iter().map(|(_, s)| s.clone()));
        impacts.wet = [[0.; 4]; 8];
        let mut count = 0;
        for (k, hit) in impacts
            .history
            .iter()
            .rev()
            .flat_map(|(k, hits)| hits.iter().map(move |h| (k, h)))
        {
            let birth = (*k as f64 + 0.5) / HZ as f64;
            let age = (seconds - birth) as f32;
            let strength = hit.force;
            let height = hit.up.powi(2) / (2. * GRAVITY);
            let radius = (0.65 + height * 0.65) * (1. - age / 5.).max(0.).sqrt();
            let center = hit.at + Vec3::Y * (0.42 * radius);
            if count < 8
                && !impacts.wet[..count]
                    .iter()
                    .any(|w| Vec3::from_slice(w).distance_squared(center) < 1.44)
            {
                impacts.wet[count] = center.extend(radius).to_array();
                count += 1;
            }
            if age < 1.5 && body.foam > 0. {
                let mut centre = hit.at + hit.outward * (0.18 + 0.32 * age);
                centre.y = level;
                frame.impacts.push(FoamImpact {
                    centre,
                    radius: 0.76 + 0.6 * strength,
                    strength: (0.32 + 0.68 * strength) * (1. - age / 1.5),
                    outflow: 0.25 * strength,
                    within: 0.15,
                    line: hit.outward.xz().perp() * 0.58,
                });
            }
        }
    }

    pub(crate) fn wet_faces(&self) -> [[f32; 4]; 8] {
        self.impacts.wet
    }
}

fn front(run: &[Hit], seed: u64) -> Sheet {
    let foot = run[0].at;
    let mut from = Vec::new();
    let mut much = 0.;
    for h in run {
        let mut along = Vec3::Y.cross(h.outward);
        if along.dot(run.last().unwrap().at - foot) < 0. {
            along = -along;
        }
        for j in -3..=3 {
            let t = j as f32 / 3.;
            let v = h.up * (1. - 0.19 * t * t);
            from.push((
                h.at - foot + h.outward * 0.14 + along * t * 0.44,
                Vec3::Y * v + h.outward * (0.4 + 0.12 * v) + along * t * 0.54,
            ));
        }
        much += 0.6 * h.force.sqrt();
    }
    // Points closes its contour. Come back along the same line, never
    // across a concavity or through the rock behind the run.
    from.extend_from_within(..);
    let mid = from.len() / 2;
    from[mid..].reverse();
    Sheet {
        left: 0.,
        lasts: 0.25,
        foot,
        from,
        much,
        seed,
    }
}

fn survey<'a>(
    sites: impl Iterator<Item = &'a Vec<Face>>,
    body: &WaterBody,
    level: f32,
    water: impl Fn(Vec2) -> og_env::ocean::SurfacePoint,
) -> Vec<Hit> {
    let mut hits = Vec::new();
    for column in sites {
        let wave = water(column[0].p.xz());
        if wave.height <= 0. || wave.velocity.y < -0.15 {
            continue;
        }
        let Some(face) = column
            .iter()
            .filter(|f| (0.0..=STEP * 1.5).contains(&(wave.height + level - f.p.y)))
            .min_by(|a, b| {
                a.normal
                    .dot(wave.velocity)
                    .total_cmp(&b.normal.dot(wave.velocity))
            })
        else {
            continue;
        };
        // A terrain cliff can itself be the seabed. Test the water side
        // of its face, not a dry grid cell just behind the waterline.
        let outward = face.normal.xz().normalize();
        let at = if extent::rest_height(body, face.p.xz()).is_some() {
            face.p.xz()
        } else {
            face.p.xz() + outward * 0.25
        };
        if extent::rest_height(body, at).is_none() {
            continue;
        }
        let exact = if at == column[0].p.xz() {
            wave
        } else {
            water(at)
        };
        let speed = -exact.velocity.dot(face.normal);
        if speed <= 0.35
            || exact.velocity.y < -0.15
            || !(0.0..=STEP * 2.).contains(&(level + exact.height - face.p.y))
        {
            continue;
        }
        let force = (((speed - 0.35) / 2.2).min(1.) * body.splash).min(1.);
        let at = face.p.with_y(level + exact.height);
        // Approximate the standing crest at a wall by incident plus reflected
        // elevation. Scale reflection by the horizontal normal's power, then
        // add the normal velocity head and project the jet up the slope.
        let slope = face.normal.xz().length_squared();
        let head = exact.height * (1. + slope) + speed * speed / (2. * GRAVITY);
        // Keep the whole flight inside the four seconds replayed above
        // (Sheet::flies plus the quarter-second release).
        let up = (2. * GRAVITY * head * slope * body.splash)
            .sqrt()
            .min(3.4 * GRAVITY / 2.4);
        hits.push(Hit {
            at,
            outward: outward.extend(0.).xzy(),
            force,
            up,
        });
    }
    hits
}

#[test]
fn moving_the_eye_or_a_distant_object_keeps_live_hits() {
    let mut scene = RenderScene::default();
    let m = scene.add_mesh(crate::MeshData {
        vertices: [[-1., 0., 0.], [1., 0., 0.], [0., 2., 0.]]
            .map(|position| crate::Vertex {
                position,
                ..Default::default()
            })
            .to_vec(),
        indices: vec![0, 1, 2],
    });
    let mat = scene.add_material(crate::Material::default());
    scene.add_instance(m, mat, Mat4::IDENTITY);
    scene.add_instance(m, mat, Mat4::from_translation(Vec3::X * 200.));
    let mut state = Impacts::default();
    state.gather(&scene, 0, Vec2::ZERO, 0., 2.);
    let hit = Hit {
        at: Vec3::Y,
        outward: Vec3::Z,
        force: 1.,
        up: 4.,
    };
    state.history.push_back((100, vec![hit]));
    scene.objects.previous_transforms = vec![Mat4::IDENTITY; 2];
    state.gather(&scene, 0, Vec2::ZERO, 0., 2.);
    assert_eq!(state.history[0].1[0].at, hit.at);
    scene.objects.previous_transforms[1] = scene.objects.instances[1].transform;
    state.gather(&scene, 0, Vec2::X * 8., 0., 2.);
    assert_eq!(state.history[0].1[0].at, hit.at);
    scene.objects.instances[0].transform = Mat4::from_translation(Vec3::X);
    state.gather(&scene, 0, Vec2::X * 32., 0., 2.);
    assert!(state.sites.is_empty());
    assert_eq!(state.history[0].1[0].at, hit.at);
}

#[test]
fn a_wave_must_reach_and_push_into_the_face() {
    let body = WaterBody::default();
    let mut cuts = Cuts::default();
    cuts.triangle(
        [
            Vec3::new(-1., 0.5, 0.),
            Vec3::new(1., 0.5, 0.),
            Vec3::new(0., 2., 0.),
        ],
        Vec2::ZERO,
        0.,
        2.,
    );
    let sites: Vec<_> = cuts.0.into_values().collect();
    let hits = |height, velocity| {
        survey(sites.iter(), &body, 0., |_| og_env::ocean::SurfacePoint {
            height,
            velocity,
            ..Default::default()
        })
    };
    assert!(hits(0.49, -Vec3::Z).is_empty());
    for flow in [Vec3::ZERO, Vec3::Z, Vec3::X] {
        assert!(hits(0.52, flow).is_empty());
    }
    let front = hits(0.52, -Vec3::Z);
    assert_eq!(front.len(), 2);
    let hit = front[0];
    assert_eq!(hit.outward, Vec3::Z);
    let faster = hits(0.52, -Vec3::Z * 2.)[0];
    assert!(faster.force > hit.force && faster.up > hit.up);
    assert!(hits(1.52, -Vec3::Z)[0].up > hit.up);
    // Same crest and same normal speed, but only the steep face turns
    // the full jet vertically. The slope must not change the water amount.
    let bank = vec![Face {
        p: hit.at,
        normal: Vec3::new(0., 0.8, 0.6),
    }];
    let sloping = survey(std::iter::once(&bank), &body, 0., |_| {
        og_env::ocean::SurfacePoint {
            height: 0.52,
            velocity: -Vec3::Z / 0.6,
            ..Default::default()
        }
    });
    assert!((sloping[0].force - hit.force).abs() < 1e-6);
    assert!(sloping[0].up < hit.up);
}
