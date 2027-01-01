//! The canopy a cover's copies hold over the ground: a leafy plant
//! [`CANOPY_HEIGHT`] tall is a tree, its crown measured from its leaves
//! (`MeshFoliage`). The cover field draws it past the copies' reach
//! (`cover/field_inputs.rs`), and the placement kernel reads it as the
//! shade over the covers placed after it (og-cover's `canopy`): one crown,
//! so what thins under a wood thins under the wood the field shows.

use super::field_mesh::MeshLooks;
use crate::scatter::{ScatterDraw, TerrainScatter};
use glam::{Mat4, Vec3};
use og_cover::fixed::ONE;
use og_render_data::instances::InstanceSet;
use std::collections::HashMap;
use std::sync::Arc;

/// The height (m) from which a leafy plant's crown is a canopy over the
/// ground and no longer cover on it.
pub(crate) const CANOPY_HEIGHT: f32 = 3.0;

/// A tree cover's crowns.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Crown {
    /// Its leaves' mean albedo (linear).
    pub albedo: Vec3,
    /// The sky its crowns hide per square metre before they overlap,
    /// where its copies all grow: each crown's disc, darkened through by
    /// its leaves along a mean path of 4/3 its half height.
    pub fill: f32,
    /// The crowns' tops (m) and their depth over their radius.
    pub height: f32,
    pub aspect: f32,
    /// Its leaves' mesh's bounding radius, in the mesh's units.
    pub radius: f32,
}

impl Crown {
    /// The share of the sky it shuts where its copies all grow (Q16): its
    /// crowns laid at random over one another.
    pub(crate) fn share(&self) -> u32 {
        ((1.0 - (-self.fill.max(0.0)).exp()) * ONE as f32) as u32
    }
}

/// One tree's crown as the shade under it, at scale 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Shade {
    /// Its middle from the tree's foot, its radius and its top (m).
    pub middle: Vec3,
    pub radius: f32,
    pub top: f32,
    /// The share of the sky it hides.
    pub opacity: f32,
    /// The places in the world's `sheds` of what it sheds: its leaves, and
    /// its flowers' petals.
    pub sheds: [Option<u32>; 2],
}

impl Shade {
    fn bits(&self) -> [u32; 8] {
        let m = self.middle;
        let own = [m.x, m.y, m.z, self.radius, self.top, self.opacity].map(f32::to_bits);
        let [a, b] = self.sheds.map(|s| s.map_or(0, |s| s + 1));
        let mut bits = [a, b, 0, 0, 0, 0, 0, 0];
        bits[2..].copy_from_slice(&own);
        bits
    }
}

/// What a [`Stood`] is read from: its set, its kind and its crown's bits.
type Source = (usize, u16, [u32; 8]);

/// The trees the scene's instance sets stand, read again when one of them
/// changes: thousands of sets stand for minutes, and every frame asks.
#[derive(Default)]
pub(crate) struct Standing {
    /// A digest of the draws they were read from.
    read: Option<u64>,
    /// The sets' addresses then. One that stands a leafy plant is held in
    /// `stood`, so another there is another's.
    sets: Vec<usize>,
    /// Every leafy plant's crowns in each set, those of no tree too, by
    /// what they were read from.
    stood: Vec<(Source, Arc<Stood>)>,
    trees: Arc<[Trees]>,
}

impl Standing {
    pub(crate) fn of(&mut self, scene: &crate::RenderScene, looks: &mut MeshLooks) -> Arc<[Trees]> {
        let sets = &scene.world.instance_sets;
        let same = self.sets.len() == sets.len()
            && (self.sets.iter().zip(sets.values())).all(|(a, b)| *a == address(b));
        let read = Some(digest(scene));
        if !same || self.read != read {
            self.read = read;
            self.sets.clear();
            self.sets.extend(sets.values().map(address));
            self.look(scene, looks);
        }
        self.trees.clone()
    }

    fn look(&mut self, scene: &crate::RenderScene, looks: &mut MeshLooks) {
        let all = &scene.world.scatters;
        // Each mesh's crown, if its leaves make one: thousands of draws
        // share a few dozen meshes.
        let mut crowns: Vec<Option<Option<Shade>>> = Vec::new();
        let mut crown_of = |mesh: crate::MeshHandle| {
            let at = mesh.index();
            if crowns.len() <= at {
                crowns.resize(at + 1, None);
            }
            *crowns[at].get_or_insert_with(|| {
                let f = scene.mesh_foliage(mesh)?;
                if !f.leaves || f.albedo.max_element() <= 0.0 {
                    return None;
                }
                let look = looks.of(scene, mesh)?;
                let (radius, depth, opacity) = filled(f, &look);
                Some(Shade {
                    middle: Vec3::Y * (look.top - depth),
                    radius,
                    top: look.top,
                    opacity,
                    sheds: [
                        species(f).and_then(|s| {
                            let at = scene.world.sheds.iter().position(|o| *o == s)?;
                            Some(at as u32)
                        }),
                        None,
                    ],
                })
            })
        };
        // That of the first part of each plant with one, and what the next
        // sheds.
        let mut leafy: Vec<Option<Shade>> = vec![None; all.len()];
        for (k, d) in all.iter().enumerate() {
            let i = ScatterDraw::placed_by(all, k);
            if all[i].instances.is_none() {
                continue;
            }
            match &mut leafy[i] {
                None => leafy[i] = crown_of(d.mesh),
                Some(first) if first.sheds[1].is_none() => {
                    let next = crown_of(d.mesh).and_then(|s| s.sheds[0]);
                    first.sheds[1] = next.filter(|s| first.sheds[0] != Some(*s));
                }
                Some(_) => {}
            }
        }
        // They stand in the order they did but for what came or went, so
        // each is looked for after the last. What stays is moved over: one
        // set in thousands arrives, and to count the others up and down
        // again is most of a frame's cost.
        let mut was: Vec<_> = (self.stood.drain(..)).map(Some).collect();
        let mut at = 0;
        let mut known: Option<HashMap<Source, usize>> = None;
        let mut find = |k: Source| {
            if was
                .get(at)
                .is_none_or(|s| !matches!(s, Some((o, _)) if *o == k))
            {
                let all = || {
                    let left = was.iter().enumerate();
                    left.filter_map(|(i, s)| Some((s.as_ref()?.0, i))).collect()
                };
                at = *known.get_or_insert_with(all).get(&k)?;
            }
            at += 1;
            was[at - 1].take()
        };
        let sets: Vec<_> = scene.world.instance_sets.iter().collect();
        let mut next = 0;
        let mut trees = Vec::with_capacity(self.trees.len() + 1);
        for (d, crown) in all.iter().zip(leafy) {
            let Some((crown, from)) = crown.zip(d.instances) else {
                continue;
            };
            if sets.get(next).is_none_or(|s| *s.0 != from.set) {
                let Ok(i) = sets.binary_search_by_key(&from.set, |s| *s.0) else {
                    continue;
                };
                next = i;
            }
            let set = sets[next].1;
            next += 1;
            let source = (address(set), from.kind, crown.bits());
            let stood = find(source).unwrap_or_else(|| {
                let stood = Stood::of(set.clone(), from.kind, crown);
                (source, Arc::new(stood))
            });
            if !stood.1.crowns.is_empty() {
                trees.push(Trees {
                    transform: from.transform,
                    stood: stood.1.clone(),
                });
            }
            self.stood.push(stood);
        }
        self.trees = trees.into();
    }
}

/// The species of a tree of foliage `f`, if it sheds.
fn species(f: &crate::meshlet::MeshFoliage) -> Option<u64> {
    (f.leaves && f.top >= CANOPY_HEIGHT && f.season.sheds()).then(|| f.season.species(f.albedo))
}

impl crate::RenderScene {
    /// The species that shed among the trees its instance sets stand, each
    /// with a mesh of its leaves, in the order they are first drawn.
    pub fn shedding(&self) -> Vec<(u64, crate::MeshHandle)> {
        let all = &self.world.scatters;
        let mut seen: Vec<bool> = Vec::new();
        let mut out: Vec<(u64, crate::MeshHandle)> = Vec::new();
        for (k, d) in all.iter().enumerate() {
            let at = d.mesh.index();
            if seen.len() <= at {
                seen.resize(at + 1, false);
            }
            if seen[at] || all[ScatterDraw::placed_by(all, k)].instances.is_none() {
                continue;
            }
            seen[at] = true;
            if let Some(s) = self.mesh_foliage(d.mesh).and_then(species)
                && out.iter().all(|o| o.0 != s)
            {
                out.push((s, d.mesh));
            }
        }
        out
    }
}

fn address(set: &Arc<InstanceSet>) -> usize {
    Arc::as_ptr(set) as usize
}

/// What the scene's draws say of the trees its sets stand.
fn digest(scene: &crate::RenderScene) -> u64 {
    let mut h = scene.foliage_serial();
    let mut mix = |w: u64| h = (h.rotate_left(5) ^ w).wrapping_mul(0x517c_c1b7_2722_0a95);
    mix(scene.world.sheds.len() as u64);
    for (i, d) in scene.world.scatters.iter().enumerate() {
        let Some(from) = d.instances else {
            continue;
        };
        let mesh = d.mesh.index();
        mix(i as u64);
        mix(((mesh as u64) << 32) | d.with.map_or(0, |w| w as u64 + 1));
        mix(scene.mesh_revision(mesh));
        if d.with.is_none() {
            mix(((from.set as u64) << 16) | u64::from(from.kind));
            let m = from.transform.to_cols_array().map(f32::to_bits);
            for [a, b] in m.as_chunks::<2>().0 {
                mix((u64::from(*a) << 32) | u64::from(*b));
            }
        }
    }
    h
}

/// The trees of one kind an instance set stands.
#[derive(Debug)]
pub(crate) struct Stood {
    /// Held, so that no other comes to its address.
    _set: Arc<InstanceSet>,
    pub crown: Shade,
    /// Each one's middle and radius, in the set's space.
    pub crowns: Vec<(Vec3, f32)>,
    /// The box they fill.
    pub lo: Vec3,
    pub hi: Vec3,
}

impl Stood {
    /// Its copies that stand and are tall enough for a tree.
    pub(crate) fn of(set: Arc<InstanceSet>, kind: u16, crown: Shade) -> Stood {
        let crowns: Vec<(Vec3, f32)> = (set.instances.iter())
            .filter(|c| c.kind == kind)
            .filter_map(|c| {
                let (q, scale) = (c.rotation(), c.scale());
                if (q * Vec3::Y).y < 0.7 || crown.top * scale.y < CANOPY_HEIGHT {
                    return None;
                }
                Some((
                    Vec3::from(c.position) + q * (scale * crown.middle),
                    crown.radius * (scale.x * scale.z).sqrt(),
                ))
            })
            .collect();
        let (mut lo, mut hi) = (Vec3::MAX, Vec3::MIN);
        for (at, r) in &crowns {
            lo = lo.min(*at - *r);
            hi = hi.max(*at + *r);
        }
        Stood {
            _set: set,
            crown,
            crowns,
            lo,
            hi,
        }
    }
}

/// [`Stood`] where a scatter puts its set: `transform` takes the set's space
/// to the frame's.
#[derive(Clone, Debug)]
pub(crate) struct Trees {
    pub transform: Mat4,
    pub stood: Arc<Stood>,
}

impl PartialEq for Trees {
    fn eq(&self, o: &Self) -> bool {
        Arc::ptr_eq(&self.stood, &o.stood) && self.transform == o.transform
    }
}

/// The crown leaves fill (their ellipsoid, else the mesh's box): its radius,
/// half its height and the share of the sky it hides.
fn filled(f: &crate::meshlet::MeshFoliage, look: &super::field_mesh::MeshLook) -> (f32, f32, f32) {
    if f.crown.min_element() > 0.0 {
        let tau = f.extinction.max(0.0) * f.crown.y * 4.0 / 3.0;
        ((f.crown.x * f.crown.z).sqrt(), f.crown.y, tau / (1.0 + tau))
    } else {
        (look.half.max_element(), look.top * 0.5, 1.0)
    }
}

/// The crowns of the copies of `parts` (one plant, placed by `s`); `None`
/// where it is no tree: shrubs, ferns and flowers stay on the ground, lay
/// no litter and shut no sky.
pub(crate) fn crown_of(
    scene: &crate::RenderScene,
    s: &TerrainScatter,
    parts: &[&ScatterDraw],
    looks: &mut MeshLooks,
) -> Option<Crown> {
    let scale = 0.5 * (s.scale[0] + s.scale[1]).max(0.0);
    let (d, f) = parts.iter().find_map(|d| {
        let f = scene.mesh_foliage(d.mesh)?;
        (f.leaves && f.albedo.max_element() > 0.0).then_some((d, f))
    })?;
    let look = looks.of(scene, d.mesh)?;
    if look.top * scale < CANOPY_HEIGHT {
        return None;
    }
    let (radius, depth, opacity) = filled(f, &look);
    let hidden = std::f32::consts::PI * radius * radius * opacity * scale * scale;
    Some(Crown {
        albedo: f.albedo,
        fill: s.density.max(0.0) * hidden,
        height: look.top * scale,
        aspect: depth / radius.max(1e-3),
        radius: look.radius,
    })
}

/// What shuts the sky over a frame's covers: the canopy each placing scatter
/// holds ([`shares`]) and the trees of its instance sets.
pub(crate) struct Canopies {
    pub shares: Vec<u32>,
    pub trees: Arc<[Trees]>,
}

/// The canopy of each placing scatter of `scene`
/// ([`ScatterDraw::placing`]'s order; [`Crown::share`], 0 for what is no
/// tree or follows an instance set).
pub(crate) fn shares(scene: &crate::RenderScene, looks: &mut MeshLooks) -> Vec<u32> {
    let all = &scene.world.scatters;
    let (placing, slots) = ScatterDraw::placing(all);
    placing
        .iter()
        .enumerate()
        .map(|(p, (terrain, s))| {
            if *terrain == usize::MAX {
                return 0;
            }
            let parts = ScatterDraw::plant(all, &slots, p);
            crown_of(scene, s, &parts, looks).map_or(0, |c| c.share())
        })
        .collect()
}

/// A stand of nine trees about `at` as instance set `set` of `s`.
#[cfg(test)]
pub(crate) fn stand(s: &mut crate::RenderScene, set: usize, at: Vec3) {
    let mut crown = og_render_data::shapes::cuboid(Vec3::new(6.0, 10.0, 6.0));
    for v in &mut crown.vertices {
        v.position[1] += 6.0;
    }
    let mut foliage = crate::meshlet::MeshFoliage::trunk(crown.vertices.len(), 11.0);
    (foliage.leaves, foliage.albedo) = (true, Vec3::splat(0.1));
    (foliage.crown, foliage.extinction) = (Vec3::new(3.0, 5.0, 3.0), 1.0);
    let mesh = s.add_mesh(crown);
    assert!(s.set_mesh_foliage(mesh, Some(foliage)));
    let material = s.add_material(Default::default());
    let instances = (0..9).map(|i| {
        let at = Vec3::new((i % 3 * 4) as f32, 0.0, (i / 3 * 4) as f32);
        og_render_data::instances::Instance::new(at, glam::Quat::IDENTITY, Vec3::ONE, 0, 0)
    });
    let instances = InstanceSet::new([0.0; 3], instances.collect());
    s.world.instance_sets.insert(set, Arc::new(instances));
    s.world.scatters.push(ScatterDraw {
        id: 100 + set as u64,
        terrain: usize::MAX,
        mesh,
        material,
        scatter: Default::default(),
        impostor: None,
        with: None,
        lods: Default::default(),
        lod_materials: Default::default(),
        instances: Some(crate::ScatterInstances {
            set,
            kind: 0,
            transform: Mat4::from_translation(at),
        }),
    });
}
