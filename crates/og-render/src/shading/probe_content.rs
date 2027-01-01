//! What a reflection probe's capture shows, as one hash:
//! the key a baked capture is stored under
//! includes it, so a changed room is a different key and its old bake is
//! never sampled (`og bake probes`, og-runtime's `probes.rs`).
//!
//! The room is everything the capture draws that touches the probe's box:
//! each instance and skinned instance whose bounds reach it (its mesh's
//! vertices and indices, its material's factors and texture pixels, its
//! transform to the millimetre; a skinned one in its bind pose, since a
//! pose changes every frame), each terrain whose bounds reach it (its
//! height field's revision, transform and layers), each scatter over such
//! a terrain, each copy of a cooked instance set's scatter that reaches it
//! (as an instance), the local lights whose range reaches it, the sun and the
//! environment. Content is hashed by value, never by handle, so the same
//! room loaded in another order is the same key. Meshes and textures are
//! hashed once per revision ([`ProbeContent`] keeps them).

use crate::probes::ReflectionProbe;
use crate::scene::content_hash;
use crate::{
    MaterialHandle, MeshData, MeshHandle, RenderScene, StandardMaterial, TextureHandle,
    TextureSource,
};
use glam::{Mat4, Vec3};
use og_core::hash::StableHasher;
use og_render_data::instances::InstanceSet;
use std::collections::HashMap;
use std::sync::{Arc, Weak};

/// A probe's room: its hash, and the meshes and materials drawn in it (by
/// which `og bake probes` names the assets a bake depends on).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ProbeRoom {
    pub hash: u64,
    pub meshes: Vec<MeshHandle>,
    pub materials: Vec<MaterialHandle>,
}

/// A mesh's content hash and local bounds (min, max).
type MeshEntry = (u64, Option<(Vec3, Vec3)>);

/// A set and kind, a mesh and its revision, and the bits of the transform
/// the set is drawn under and of a room's box.
type NearKey = ((usize, u16), (usize, u64), [u32; 22]);

/// The most rooms' copies kept; past it they are all found again.
const NEAR: usize = 1 << 14;

/// The hashes of meshes and textures by (index, revision), and each mesh's
/// local bounds, kept across frames.
#[derive(Default)]
pub struct ProbeContent {
    /// Loading-screen captures under a day clock test incident light at
    /// sampling time instead of keying on a single instant of the clock.
    pub live_daylight: bool,
    meshes: HashMap<(usize, u64), MeshEntry>,
    textures: HashMap<(usize, u64), u64>,
    /// Materials hashed during one [`ProbeContent::room`].
    materials: HashMap<MaterialHandle, u64>,
    /// Each material's factors as they were last hashed: writing them out is
    /// most of a room's cost, and few change from a frame to the next.
    factors: HashMap<MaterialHandle, (StandardMaterial, StableHasher)>,
    /// The copies of a set that may reach a room. A set in use never changes,
    /// and a wood has thousands, few of them by any room. The set is held
    /// weakly, so that no other comes to stand at its address.
    near: HashMap<NearKey, (Weak<InstanceSet>, Vec<u32>)>,
    /// While [`ProbeContent::read`] looks for them: the textures not hashed.
    unread: Option<Vec<TextureHandle>>,
}

fn mm(h: &mut StableHasher, v: f32) {
    h.write_u64((v * 1000.0).round() as i64 as u64);
}

fn matrix(h: &mut StableHasher, m: &Mat4) {
    for v in m.to_cols_array() {
        mm(h, v);
    }
}

/// Whether a sphere touches a box.
fn touches(lo: Vec3, hi: Vec3, c: Vec3, r: f32) -> bool {
    c.clamp(lo, hi).distance_squared(c) <= r * r
}

fn read_mesh(data: Option<&MeshData>) -> MeshEntry {
    let Some(data) = data else {
        return (0, None);
    };
    let mut h = StableHasher::new();
    h.write(bytemuck::cast_slice(&data.vertices));
    h.write(bytemuck::cast_slice(&data.indices));
    let bounds = data
        .vertices
        .iter()
        .fold(None, |b: Option<(Vec3, Vec3)>, v| {
            let p = Vec3::from(v.position);
            Some(b.map_or((p, p), |(lo, hi)| (lo.min(p), hi.max(p))))
        });
    (h.finish(), bounds)
}

/// What of a texture is hashed.
enum Texels<'a> {
    Read(u64),
    Unread(&'a TextureSource),
    /// A render target: what it holds changes as it is drawn.
    Drawn(Option<(u32, u32)>),
}

impl Texels<'_> {
    /// A texture released unread is loaded back here, which only the thread
    /// the scene lives on can do: its source is the engine's. So is a texture
    /// in the host's memory, which is hashed here.
    fn of(scene: &RenderScene, t: TextureHandle) -> Texels<'_> {
        if let Some(hash) = scene.released_hash(t) {
            return Texels::Read(hash);
        }
        match scene.texture_source(t.index()) {
            Ok(TextureSource::Target(_)) | Err(_) => Texels::Drawn(scene.texture_size(t)),
            Ok(source @ TextureSource::Encoded(up))
                if (up.levels.iter()).any(|l| matches!(l, crate::Texels::Host { .. })) =>
            {
                Texels::Read(Texels::Unread(source).hash())
            }
            Ok(source) => Texels::Unread(source),
        }
    }

    fn hash(&self) -> u64 {
        let drawn = |size: &Option<(u32, u32)>| {
            let mut h = StableHasher::new();
            h.write_str(&format!("{size:?}"));
            h.finish()
        };
        match self {
            Texels::Read(hash) => *hash,
            Texels::Unread(source) => content_hash(source).unwrap_or_else(|| drawn(&None)),
            Texels::Drawn(size) => drawn(size),
        }
    }
}

impl ProbeContent {
    /// A mesh's content hash and local bounds (min, max).
    fn mesh(&mut self, scene: &RenderScene, m: MeshHandle) -> MeshEntry {
        let key = (m.index(), scene.mesh_revision(m.index()));
        *(self.meshes.entry(key)).or_insert_with(|| read_mesh(scene.mesh(m)))
    }

    fn texture(&mut self, scene: &RenderScene, t: TextureHandle) -> u64 {
        let key = (t.index(), scene.texture_revision(t.index()));
        if let Some(unread) = &mut self.unread {
            if !self.textures.contains_key(&key) {
                unread.push(t);
            }
            return 0;
        }
        *(self.textures.entry(key)).or_insert_with(|| Texels::of(scene, t).hash())
    }

    /// Hashes at once all that the rooms of `probes` hold and no room held
    /// before: a village's meshes and textures take seconds one by one.
    /// `between` is called before each texture, which may be loaded back.
    pub fn read(
        &mut self,
        scene: &RenderScene,
        probes: &[ReflectionProbe],
        mut between: impl FnMut(),
    ) {
        if probes.is_empty() {
            return;
        }
        let site = og_lanes::Site::Extract;
        let objects = &scene.objects;
        let mut meshes: Vec<MeshHandle> = (objects.instances.iter().map(|i| i.mesh))
            .chain(objects.skinned_instances.iter().map(|s| s.mesh))
            .chain(scene.world.scatters.iter().map(|s| s.mesh))
            .filter(|m| {
                let key = (m.index(), scene.mesh_revision(m.index()));
                !self.meshes.contains_key(&key)
            })
            .collect();
        meshes.sort_unstable_by_key(|m| m.index());
        meshes.dedup();
        let data: Vec<_> = meshes.iter().map(|&m| scene.mesh(m)).collect();
        let read = og_lanes::map(site, &data, 1, |&data| read_mesh(data));
        for (m, entry) in meshes.into_iter().zip(read) {
            let key = (m.index(), scene.mesh_revision(m.index()));
            self.meshes.insert(key, entry);
        }
        self.unread = Some(Vec::new());
        for p in probes {
            between();
            self.room(scene, p);
        }
        let mut textures = self.unread.take().unwrap_or_default();
        textures.sort_unstable_by_key(|t| t.index());
        textures.dedup();
        let texels: Vec<_> = (textures.iter())
            .map(|&t| {
                between();
                Texels::of(scene, t)
            })
            .collect();
        let read = og_lanes::map(site, &texels, 1, Texels::hash);
        for (t, hash) in textures.into_iter().zip(read) {
            let key = (t.index(), scene.texture_revision(t.index()));
            self.textures.insert(key, hash);
        }
    }

    /// A material's hash: its factors and its textures' pixels.
    fn material(&mut self, scene: &RenderScene, m: MaterialHandle) -> u64 {
        if let Some(&h) = self.materials.get(&m) {
            return h;
        }
        let h = self.material_hash(scene, m);
        self.materials.insert(m, h);
        h
    }

    fn material_hash(&mut self, scene: &RenderScene, m: MaterialHandle) -> u64 {
        let Some(sm) = scene.standard_material(m) else {
            return 0;
        };
        let textures = sm.textures();
        let mut plain = *sm;
        for slot in [
            &mut plain.map,
            &mut plain.metalnessMap,
            &mut plain.roughnessMap,
            &mut plain.normalMap,
            &mut plain.emissiveMap,
            &mut plain.aoMap,
            &mut plain.gradientMap,
            &mut plain.dissolveMap,
            // Drawn in the main view alone.
            &mut plain.detailNormalMap,
            &mut plain.heightMap,
        ] {
            *slot = 0;
        }
        let mut h = match self.factors.get(&m) {
            Some((last, h)) if *last == plain => *h,
            _ => {
                let mut h = StableHasher::new();
                h.write_str(&format!("{plain:?}"));
                self.factors.insert(m, (plain, h));
                h
            }
        };
        for t in textures {
            h.write_u64(t.map_or(0, |t| self.texture(scene, t)));
        }
        h.finish()
    }

    /// The copies of `set` of `kind` whose `mesh`, however each is turned,
    /// may reach the box from `lo` to `hi` where `model` stands the set.
    fn near(
        &mut self,
        scene: &RenderScene,
        (set, kind): (&Arc<InstanceSet>, u16),
        mesh: MeshHandle,
        model: &Mat4,
        (lo, hi): (Vec3, Vec3),
    ) -> Vec<u32> {
        let mut bits = [0; 22];
        let placed = model.to_cols_array().into_iter();
        for (b, v) in bits
            .iter_mut()
            .zip(placed.chain(lo.to_array()).chain(hi.to_array()))
        {
            *b = v.to_bits();
        }
        let revision = scene.mesh_revision(mesh.index());
        let of = (Arc::as_ptr(set) as usize, kind);
        let key = (of, (mesh.index(), revision), bits);
        if let Some((_, near)) = self.near.get(&key) {
            return near.clone();
        }
        let far = (self.mesh(scene, mesh).1).map_or(0.0, |(a, b)| {
            (a + b).length() * 0.5 + (b - a).length() * 0.5
        });
        let grown = [model.x_axis, model.y_axis, model.z_axis]
            .map(|v| v.truncate().length_squared())
            .iter()
            .sum::<f32>()
            .sqrt();
        let near: Vec<u32> = (0u32..)
            .zip(&set.instances)
            .filter(|(_, i)| i.kind == kind)
            .filter(|(_, i)| {
                let at = model.transform_point3(Vec3::from_array(i.position));
                let reach = far * grown * i.scale().abs().max_element();
                touches(lo, hi, at, reach * 1.001 + 0.01)
            })
            .map(|(k, _)| k)
            .collect();
        if self.near.len() >= NEAR {
            self.near.clear();
        }
        self.near.insert(key, (Arc::downgrade(set), near.clone()));
        near
    }

    /// The room of `probe` in `scene`. Its hash is of the room in the
    /// world (the scene's positions plus its origin, `origin.rs`), so a
    /// bake is found wherever the frame is drawn from.
    pub fn room(&mut self, scene: &RenderScene, probe: &ReflectionProbe) -> ProbeRoom {
        let (lo, hi) = probe.bounds();
        // (At the world's zero, the bits as they are: -0 stays -0.)
        let at_zero = scene.frame.origin == Vec3::ZERO;
        let in_world = |m: &Mat4| {
            if at_zero {
                return *m;
            }
            Mat4 {
                w_axis: m.w_axis + scene.frame.origin.extend(0.0) * m.w_axis.w,
                ..*m
            }
        };
        self.materials.clear();
        let mut room = ProbeRoom::default();
        // Per drawn thing, a hash; sorted, so submission order does not count.
        let mut items: Vec<u64> = Vec::new();
        let draw = |this: &mut ProbeContent,
                    room: &mut ProbeRoom,
                    kind: u32,
                    mesh: MeshHandle,
                    material: MaterialHandle,
                    transform: &Mat4|
         -> Option<u64> {
            let (mesh_hash, bounds) = this.mesh(scene, mesh);
            let (c, r) = match bounds {
                Some((a, b)) => {
                    let scale = transform
                        .x_axis
                        .truncate()
                        .length()
                        .max(transform.y_axis.truncate().length())
                        .max(transform.z_axis.truncate().length());
                    (
                        transform.transform_point3((a + b) * 0.5),
                        (b - a).length() * 0.5 * scale,
                    )
                }
                None => (transform.w_axis.truncate(), 0.0),
            };
            if !touches(lo, hi, c, r) {
                return None;
            }
            let mut h = StableHasher::new();
            h.write_u32(kind);
            h.write_u64(mesh_hash);
            h.write_u64(this.material(scene, material));
            matrix(&mut h, &in_world(transform));
            if !room.meshes.contains(&mesh) {
                room.meshes.push(mesh);
            }
            if !room.materials.contains(&material) {
                room.materials.push(material);
            }
            Some(h.finish())
        };
        for inst in &scene.objects.instances {
            items.extend(draw(
                self,
                &mut room,
                0,
                inst.mesh,
                inst.material,
                &inst.transform,
            ));
        }
        for s in &scene.objects.skinned_instances {
            items.extend(draw(self, &mut room, 1, s.mesh, s.material, &s.transform));
        }
        let terrain_bounds = |t: &crate::Terrain| {
            let d = scene.terrain(t.terrain)?;
            let (s, range) = (d.size, d.range());
            let a = Vec3::new(-s.x * 0.5, range.0, -s.y * 0.5);
            let b = Vec3::new(s.x * 0.5, range.1, s.y * 0.5);
            Some(crate::visibility::bounds::world_sphere(t.transform, a, b))
        };
        let mut terrains_in = Vec::new();
        for (i, t) in scene.world.terrains.iter().enumerate() {
            let Some((c, r)) = terrain_bounds(t) else {
                continue;
            };
            if !touches(lo, hi, c, r) {
                continue;
            }
            terrains_in.push(i);
            let mut h = StableHasher::new();
            h.write_u32(2);
            h.write_u64(scene.terrain_revision(t.terrain.index()));
            matrix(&mut h, &in_world(&t.transform));
            h.write_str(&format!("{:?}", t.layers));
            for tex in t.layers.iter().flat_map(|l| [l.albedo, l.normal]) {
                h.write_u64(tex.map_or(0, |tex| self.texture(scene, tex)));
            }
            items.push(h.finish());
        }
        for s in scene
            .world
            .scatters
            .iter()
            .filter(|s| terrains_in.contains(&s.terrain))
        {
            let mut h = StableHasher::new();
            h.write_u32(3);
            h.write_u64(self.mesh(scene, s.mesh).0);
            h.write_u64(self.material(scene, s.material));
            h.write_str(&format!("{:?}", s.scatter));
            if !room.meshes.contains(&s.mesh) {
                room.meshes.push(s.mesh);
            }
            if !room.materials.contains(&s.material) {
                room.materials.push(s.material);
            }
            items.push(h.finish());
        }
        // A cooked instance set's copies stand where the set put them, over
        // no terrain the scene names: each copy of the scatter's kind that
        // reaches the box, as an instance is.
        for s in &scene.world.scatters {
            let Some(inst) = s.instances else { continue };
            let Some(set) = scene.world.instance_sets.get(&inst.set) else {
                continue;
            };
            let model = inst.transform
                * Mat4::from_translation(Vec3::from_array(set.origin.map(|o| o as f32)));
            let before = items.len();
            for k in self.near(scene, (set, inst.kind), s.mesh, &model, (lo, hi)) {
                let i = &set.instances[k as usize];
                let t = model * i.transform();
                items.extend(draw(self, &mut room, 5, s.mesh, s.material, &t));
            }
            if items.len() > before {
                let mut h = StableHasher::new();
                h.write_u32(6);
                h.write_str(&format!("{:?}", s.scatter));
                items.push(h.finish());
            }
        }
        for l in &scene.lighting.lights {
            if !touches(lo, hi, l.position, l.range.max(0.0)) {
                continue;
            }
            let mut h = StableHasher::new();
            h.write_u32(4);
            let l = match at_zero {
                true => *l,
                false => crate::LightDesc {
                    position: l.position + scene.frame.origin,
                    ..*l
                },
            };
            h.write_str(&format!("{l:?}"));
            items.push(h.finish());
        }
        items.sort_unstable();
        let mut h = StableHasher::new();
        for i in items {
            h.write_u64(i);
        }
        // The sun only when it shines (a closed room's sun is off, whatever
        // way it points).
        let mut environment = scene.lighting.environment;
        if self.live_daylight {
            environment.sky.sun_direction = Vec3::ZERO;
            h.write_str("live daylight");
        } else if scene.lighting.light.intensity > 0.0 {
            h.write_str(&format!("{:?}", scene.lighting.light));
        }
        h.write_str(&format!("{environment:?}"));
        room.hash = h.finish();
        room
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Material, Texels, TextureDesc, TextureFormat, TextureUpload};

    /// A web page's transcoded texels are readable on the engine's thread
    /// alone: read on a lane, they stop the game before its first frame.
    #[test]
    fn a_rooms_textures_in_the_hosts_memory_are_read_on_the_engines_thread() {
        let mut scene = RenderScene::new();
        let mesh = scene.add_mesh(crate::shapes::cuboid(Vec3::ONE));
        let engine = std::thread::current().id();
        for i in 0..64u8 {
            let map = scene.add_texture_source(TextureSource::Encoded(TextureUpload {
                desc: TextureDesc {
                    width: 4,
                    height: 4,
                    format: TextureFormat::Bc7,
                    mip_levels: 1,
                    total_mip_levels: 1,
                    color_space: crate::ColorSpace::Linear,
                    normal_ra: false,
                },
                levels: vec![Texels::Host {
                    len: 16,
                    read: Arc::new(move || {
                        assert_eq!(std::thread::current().id(), engine);
                        vec![i; 16]
                    }),
                }],
                opaque: true,
                mean_linear_rgb: None,
            }));
            let material = scene.add_material(Material {
                base_color_texture: Some(map),
                ..Default::default()
            });
            scene.add_instance(mesh, material, Mat4::IDENTITY);
        }
        let probe = ReflectionProbe::new(1, Vec3::ZERO, Vec3::splat(4.0));
        ProbeContent::default().read(&scene, &[probe], || ());
    }
}
