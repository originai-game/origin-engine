//! The colours a probe's ray reads off the textured surface it hits
//! (`gi_scene.rs`, `gi_trace.wgsl`): each traced triangle's base colour map
//! sampled at a triangular grid of points and read back between them (mesh
//! colours; Yuksel, Keyser and House, "Mesh Colors", ACM TOG 2010), so a red
//! wall bounces red beside the white one its texture also holds.
//!
//! A mesh is coloured once for each map and uv transform it wears
//! ([`Skin`]), by compute (`gi_bake.wgsl`) from the texture as the GPU holds
//! it, compressed or not, and again when the texture is written. A material
//! whose map slides over its surface, a leaf's, a render target's and a
//! terrain's layers have none: a hit takes their mean.
//!
//! One buffer of words holds them, a [`Room`] slot a skin: a word a
//! triangle, `first point | (steps - 1) << 26`, then a word a point, the square
//! roots of its linear colour in eight bits each. No more than [`MOST`]: the
//! surfaces nearest the camera have theirs, the rest their mean.

use crate::gi_probes::Grown;
use crate::gi_scene::{Level, Map, Placed, Room, Slot, Source};
use rustc_hash::FxHashMap;
use std::sync::Arc;

/// The most words the colours take: 16 MiB.
const MOST: usize = 4 << 20;
/// The most one skin takes: 1 MiB. A larger one's points stand wider apart.
const MOST_EACH: usize = MOST / 16;
/// The points' distance along a triangle's longest side, in metres: an
/// eighth of the finest probes' usual spacing.
const STEP: f32 = 0.125;
/// The most steps along a side.
const STEPS: f32 = 64.0;

/// A mesh's level under a map laid by a uv transform (offset, scale and
/// rotation, as bits), as large as its largest copy, to a power of two.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Skin {
    source: Source,
    texture: crate::TextureHandle,
    uv: [u32; 5],
    scale: i32,
}

struct Held {
    slot: Slot,
    /// The texture's revision it was sampled at; none yet.
    revision: Option<u64>,
}

/// A texture as the GPU holds it and its revision: none that is not there
/// yet, or that is drawn every frame.
pub(crate) type Textures<'a> =
    &'a dyn Fn(crate::TextureHandle) -> Option<(&'a wgpu::TextureView, u64)>;

pub(crate) struct Colors {
    layout: wgpu::BindGroupLayout,
    bake: crate::deferred::Deferred<wgpu::ComputePipeline>,
    sampler: wgpu::Sampler,
    buffer: Grown,
    room: Room,
    held: FxHashMap<Skin, Held>,
    /// The words of each skin wanted.
    sizes: FxHashMap<Skin, usize>,
    /// How the skins that fit were found; none where all do.
    ranking: Option<Ranking>,
}

/// The bake's module (`crate::shaders` validates it).
pub(crate) fn source() -> String {
    wgsl!("gi_bake.wgsl").to_string()
}

/// The first words of `level`'s colours at `scale` metres a unit, one a
/// triangle, and how many words they all take.
fn heads(level: &Level, scale: f32) -> (Vec<u32>, usize) {
    let mut step = STEP;
    loop {
        let mut words = level.triangles().len();
        let heads: Vec<u32> = (level.triangles().iter())
            .map(|t| {
                let [a, b, c] = t.map(|p| p.truncate());
                let long = a.distance(b).max(b.distance(c)).max(c.distance(a));
                let steps = (long * scale / step).ceil().clamp(1.0, STEPS) as usize;
                let head = words | (steps - 1) << 26;
                words += (steps + 1) * (steps + 2) / 2;
                head as u32
            })
            .collect();
        // A triangle takes four words at least, and none has more than
        // MAX_BLAS_TRIANGLES.
        if words <= MOST_EACH {
            return (heads, words);
        }
        step *= 2.0;
    }
}

/// Which skins have their colours where not all do, and what that hangs on.
struct Ranking {
    /// The skin each object wears, by its place among the skins.
    worn: Vec<Option<usize>>,
    /// Each skin's nearest copy among what stands, as a squared distance.
    standing: Vec<f32>,
    /// The words of each skin.
    sizes: Vec<usize>,
    /// The skins that fit, sorted.
    kept: Vec<usize>,
}

impl Ranking {
    /// Whether the same skins fit with the objects where they are now.
    fn holds(&self, objects: &[Placed], eye: glam::Vec3) -> bool {
        if objects.len() != self.worn.len() {
            return false;
        }
        let mut near = self.standing.clone();
        for (p, worn) in objects.iter().zip(&self.worn) {
            if let Some(i) = *worn {
                near[i] = near[i].min(distance(p, eye));
            }
        }
        let mut kept = fitting(&near, &self.sizes);
        kept.sort_unstable();
        kept == self.kept
    }
}

fn distance(p: &Placed, eye: glam::Vec3) -> f32 {
    p.transform.w_axis.truncate().distance_squared(eye)
}

/// The skins that fit in [`MOST`] words, the nearest first.
fn fitting(near: &[f32], sizes: &[usize]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..near.len()).collect();
    order.sort_by(|&a, &b| near[a].total_cmp(&near[b]).then(a.cmp(&b)));
    let mut room = MOST;
    order.retain(|&i| {
        let fits = sizes[i] <= room;
        room -= if fits { sizes[i] } else { 0 };
        fits
    });
    order
}

/// What the traced surfaces' colours are: a start for each of `placed`, one
/// past its first word (0: none), and whether some had no room.
pub(crate) struct Chosen {
    pub starts: Vec<u32>,
    pub over: bool,
}

impl Colors {
    pub fn new(device: &wgpu::Device) -> Colors {
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty,
            count: None,
        };
        let storage = |read_only| wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Storage { read_only },
            has_dynamic_offset: false,
            min_binding_size: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("gi colours"),
            entries: &[
                entry(0, storage(true)),
                entry(1, storage(false)),
                entry(
                    2,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                ),
                entry(
                    3,
                    wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                ),
            ],
        });
        let bake =
            crate::gi_probes::pipeline(device, "gi colours", &[Some(&layout)], source(), "cs_bake");
        Colors {
            layout,
            bake,
            sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("gi colours"),
                address_mode_u: wgpu::AddressMode::Repeat,
                address_mode_v: wgpu::AddressMode::Repeat,
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                mipmap_filter: wgpu::MipmapFilterMode::Linear,
                ..Default::default()
            }),
            buffer: Grown::new("gi colours", wgpu::BufferUsages::COPY_DST),
            room: Room::default(),
            held: FxHashMap::default(),
            sizes: FxHashMap::default(),
            ranking: None,
        }
    }

    /// The buffer the trace reads.
    pub fn buffer(&self) -> &wgpu::Buffer {
        self.buffer.get()
    }

    pub fn bytes(&self) -> u64 {
        self.buffer.bytes()
    }

    pub fn ahead(&self) -> bool {
        self.bake.ahead()
    }

    /// Forgets every colour: another scene's textures come.
    pub fn clear(&mut self) {
        self.held.clear();
        self.sizes.clear();
        self.ranking = None;
        self.room = Room::default();
    }

    /// Whether [`Colors::choose`] would give the same surfaces their colours
    /// with its objects, which only moved, where `objects` has them.
    pub fn holds(&self, objects: &[Placed], eye: glam::Vec3) -> bool {
        (self.ranking.as_ref()).is_none_or(|r| r.holds(objects, eye))
    }

    /// Makes room for the colours of what `placed` wears, whose bottom levels
    /// are in `levels`: every one, or those nearest `eye` that fit in
    /// [`MOST`]. The last `standing` of `placed` stand still. A function of its
    /// arguments but for where each starts, so a replay reads the same colours.
    pub fn choose(
        &mut self,
        device: &wgpu::Device,
        placed: &[Placed],
        standing: usize,
        levels: &FxHashMap<Source, Arc<Level>>,
        eye: glam::Vec3,
    ) -> Chosen {
        // Each skin once, with its largest copy's scale and its nearest's
        // distance.
        let mut wants: Vec<(Skin, f32)> = Vec::new();
        let mut at: FxHashMap<Skin, usize> = FxHashMap::default();
        // Copies of one thing stand together: each wears what the last did.
        let mut last: Option<(Source, Option<Map>, Option<usize>)> = None;
        let mut wear = |wants: &mut Vec<(Skin, f32)>, p: &Placed| {
            let map = p.map.filter(|_| !levels[&p.source].uvs().is_empty())?;
            let uv = map.uv;
            let key = Skin {
                source: p.source,
                texture: map.texture,
                uv: [
                    uv.offset.x,
                    uv.offset.y,
                    uv.scale.x,
                    uv.scale.y,
                    uv.rotation,
                ]
                .map(f32::to_bits),
                scale: 0,
            };
            Some(*at.entry(key).or_insert_with(|| {
                wants.push((
                    Skin {
                        scale: i32::MIN,
                        ..key
                    },
                    f32::INFINITY,
                ));
                wants.len() - 1
            }))
        };
        let worn: Vec<Option<usize>> = (placed.iter())
            .map(|p| {
                let i = match last {
                    Some((source, map, i)) if (source, map) == (p.source, p.map) => i,
                    _ => wear(&mut wants, p),
                };
                last = Some((p.source, p.map, i));
                let i = i?;
                let (skin, near) = &mut wants[i];
                skin.scale = skin.scale.max(crate::gi_scene::scale_of(&p.transform));
                *near = near.min(distance(p, eye));
                Some(i)
            })
            .collect();
        let words = |s: &Skin| heads(&levels[&s.source], (s.scale as f32).exp2()).1;
        let wanted: FxHashMap<Skin, usize> = (wants.iter())
            .map(|(s, _)| {
                let known = self.sizes.get(s).copied();
                (*s, known.unwrap_or_else(|| words(s)))
            })
            .collect();
        self.sizes = wanted;
        let mut order: Vec<usize> = (0..wants.len()).collect();
        let over = self.sizes.values().sum::<usize>() > MOST;
        self.ranking = None;
        if over {
            let near: Vec<f32> = wants.iter().map(|w| w.1).collect();
            let sizes: Vec<usize> = wants.iter().map(|w| self.sizes[&w.0]).collect();
            order = fitting(&near, &sizes);
            let objects = placed.len() - standing;
            let mut still = vec![f32::INFINITY; wants.len()];
            for (p, worn) in placed.iter().zip(&worn).skip(objects) {
                if let Some(i) = *worn {
                    still[i] = still[i].min(distance(p, eye));
                }
            }
            let mut kept = order.clone();
            kept.sort_unstable();
            self.ranking = Some(Ranking {
                worn: worn[..objects].to_vec(),
                standing: still,
                sizes,
                kept,
            });
        }
        let kept: rustc_hash::FxHashSet<Skin> = order.iter().map(|&i| wants[i].0).collect();
        let mut gone: Vec<Slot> = Vec::new();
        self.held.retain(|s, h| {
            let stays = kept.contains(s);
            if !stays {
                gone.push(h.slot);
            }
            stays
        });
        for slot in gone {
            self.room.give_back(slot);
        }
        for &i in &order {
            let skin = wants[i].0;
            if !self.held.contains_key(&skin) {
                let slot = self.room.take(self.sizes[&skin]);
                let revision = None;
                self.held.insert(skin, Held { slot, revision });
            }
        }
        // Too scattered to hold them: laid out again from the start.
        if self.room.end > MOST {
            self.room = Room::default();
            for &i in &order {
                let skin = wants[i].0;
                let slot = self.room.take(self.sizes[&skin]);
                let revision = None;
                self.held.insert(skin, Held { slot, revision });
            }
        }
        if self.buffer.fit(device, (self.room.end * 4) as u64) {
            for h in self.held.values_mut() {
                h.revision = None;
            }
        }
        let start = |i: usize| self.held.get(&wants[i].0).map(|h| h.slot.offset as u32 + 1);
        Chosen {
            starts: (worn.iter())
                .map(|w| w.and_then(start).unwrap_or(0))
                .collect(),
            over,
        }
    }

    /// Samples what is new, and what lies under a texture written since;
    /// whether any was of the latter.
    pub fn bake(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        levels: &FxHashMap<Source, Arc<Level>>,
        textures: Textures<'_>,
    ) -> bool {
        let mut groups = Vec::new();
        let mut written = false;
        for (skin, held) in &mut self.held {
            let Some((view, revision)) = textures(skin.texture) else {
                continue;
            };
            if held.revision == Some(revision) {
                continue;
            }
            written |= held.revision.is_some();
            held.revision = Some(revision);
            let level = &levels[&skin.source];
            let (heads, words) = heads(level, (skin.scale as f32).exp2());
            let points = words - heads.len();
            let at = held.slot.offset;
            crate::traffic::write_buffer(
                queue,
                self.buffer.get(),
                (at * 4) as u64,
                bytemuck::cast_slice(&heads),
            );
            let [ox, oy, sx, sy, turn] = skin.uv.map(f32::from_bits);
            let turn = glam::Vec2::from_angle(turn);
            let mut job = vec![at as u32, heads.len() as u32, points as u32, 0];
            for uv in level.uvs().iter().flatten() {
                let uv = glam::Vec2::new(ox, oy) + turn.rotate(glam::Vec2::new(sx, sy) * *uv);
                job.extend(uv.to_array().map(f32::to_bits));
            }
            let bytes: &[u8] = bytemuck::cast_slice(&job);
            let job = crate::traffic::create_buffer(
                device,
                &wgpu::BufferDescriptor {
                    label: Some("gi colours job"),
                    size: bytes.len() as u64,
                    usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                },
            );
            crate::traffic::write_buffer(queue, &job, 0, bytes);
            let group = crate::volumetric::bind_at(
                device,
                "gi colours",
                &self.layout,
                &[
                    (0, job.as_entire_binding()),
                    (1, self.buffer.get().as_entire_binding()),
                    (2, wgpu::BindingResource::TextureView(view)),
                    (3, wgpu::BindingResource::Sampler(&self.sampler)),
                ],
            );
            groups.push((group, points.div_ceil(64) as u32));
        }
        if groups.is_empty() {
            return false;
        }
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("gi colours"),
        });
        let mut pass = encoder.begin_compute_pass(&Default::default());
        pass.set_pipeline(self.bake.wait());
        for (group, count) in &groups {
            pass.set_bind_group(0, group, &[]);
            pass.dispatch_workgroups(*count, 1, 1);
        }
        drop(pass);
        queue.submit([encoder.finish()]);
        written
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::{Mat4, Vec3};

    /// Where not every surface has room for its colours, objects that move
    /// leave the choice as it is until one brings a surface nearer than one
    /// that has them, or takes the last near copy of one away.
    #[test]
    fn a_choice_holds_until_another_surface_is_nearer() {
        let at = |x: f32| Placed {
            source: Source::Mesh(0, 0, 0),
            transform: Mat4::from_translation(Vec3::X * x),
            albedo: Vec3::ONE,
            map: None,
            foliage: 0.0,
            coverage: None,
            emissive: Vec3::ZERO,
            two_sided: false,
        };
        // Three skins of which two fit: the first two objects wear the
        // first and the second, what stands at 20 m wears the third.
        let sizes = vec![MOST / 2; 3];
        let ranking = Ranking {
            worn: vec![Some(0), Some(1), None],
            standing: vec![f32::INFINITY, f32::INFINITY, 400.0],
            sizes,
            kept: vec![0, 1],
        };
        let holds = |a, b, c| ranking.holds(&[at(a), at(b), at(c)], Vec3::ZERO);
        assert!(holds(5.0, 10.0, 1.0));
        assert!(holds(19.0, 2.0, 90.0));
        assert!(!holds(5.0, 21.0, 1.0));
        assert!(!ranking.holds(&[at(5.0), at(10.0)], Vec3::ZERO));
    }
}
