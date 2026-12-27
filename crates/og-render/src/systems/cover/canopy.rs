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
}

impl Shade {
    fn bits(&self) -> [u32; 6] {
        let m = self.middle;
        [m.x, m.y, m.z, self.radius, self.top, self.opacity].map(f32::to_bits)
    }
}

/// The trees the scene's instance sets stand, read again when one of them
/// changes: thousands of sets stand for minutes, and every frame asks.
#[derive(Default)]
pub(crate) struct Standing {
    /// A digest of the draws they were read from.
    read: Option<u64>,
    /// The sets then: held, so that one at the same address is the same one.
    sets: Vec<Arc<InstanceSet>>,
    /// Every leafy plant's crowns in each set, those of no tree too.
    stood: Vec<Arc<Stood>>,
    trees: Arc<[Trees]>,
}

impl Standing {
    pub(crate) fn of(&mut self, scene: &crate::RenderScene, looks: &mut MeshLooks) -> Arc<[Trees]> {
        let sets = &scene.world.instance_sets;
        let same = self.sets.len() == sets.len()
            && (self.sets.iter().zip(sets.values())).all(|(a, b)| Arc::ptr_eq(a, b));
        let read = Some(digest(scene));
        if !same || self.read != read {
            self.read = read;
            self.sets = sets.values().cloned().collect();
            self.look(scene, looks);
        }
        self.trees.clone()
    }

    fn look(&mut self, scene: &crate::RenderScene, looks: &mut MeshLooks) {
        let all = &scene.world.scatters;
        // The first part of each plant whose leaves make a crown.
        let mut leafy = vec![None; all.len()];
        for (k, d) in all.iter().enumerate() {
            let i = ScatterDraw::placed_by(all, k);
            if leafy[i].is_none()
                && all[i].instances.is_some()
                && let Some(f) = scene.mesh_foliage(d.mesh)
                && f.leaves
                && f.albedo.max_element() > 0.0
            {
                leafy[i] = Some((d.mesh, f));
            }
        }
        let known: HashMap<_, _> = (self.stood.drain(..))
            .map(|s| ((Arc::as_ptr(&s.set), s.kind, s.crown.bits()), s))
            .collect();
        let mut trees = Vec::new();
        for (d, leaves) in all.iter().zip(leafy) {
            let Some(((mesh, f), from)) = leaves.zip(d.instances) else {
                continue;
            };
            let Some((set, look)) =
                (scene.world.instance_sets.get(&from.set)).zip(looks.of(scene, mesh))
            else {
                continue;
            };
            let (radius, depth, opacity) = filled(f, &look);
            let crown = Shade {
                middle: Vec3::Y * (look.top - depth),
                radius,
                top: look.top,
                opacity,
            };
            let stood = (known.get(&(Arc::as_ptr(set), from.kind, crown.bits())))
                .cloned()
                .unwrap_or_else(|| Arc::new(Stood::of(set.clone(), from.kind, crown)));
            if !stood.crowns.is_empty() {
                trees.push(Trees {
                    transform: from.transform,
                    stood: stood.clone(),
                });
            }
            self.stood.push(stood);
        }
        self.trees = trees.into();
    }
}

/// What the scene's draws say of the trees its sets stand.
fn digest(scene: &crate::RenderScene) -> u64 {
    let mut h = scene.foliage_serial();
    let mut mix = |w: u64| h = (h.rotate_left(5) ^ w).wrapping_mul(0x517c_c1b7_2722_0a95);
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
    set: Arc<InstanceSet>,
    kind: u16,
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
            set,
            kind,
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
