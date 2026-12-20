//! Probe global illumination: the irradiance
//! field's live entries (field.rs), relit while the game runs by dynamic
//! diffuse global illumination (Majercik et al., "Dynamic Diffuse Global
//! Illumination with Ray-Traced Irradiance Fields", JCGT 2019) in cascades
//! that scroll ahead of the camera and in the live regions fixed over
//! their boxes, traced in software against a simplified scene
//! (`gi_scene.rs`), the path Lumen takes where there is no hardware ray
//! tracing. A port of Wicked Engine's DDGI (MIT,
//! `third_party/wicked-ddgi`); NVIDIA's RTXGI is under the NVIDIA RTX SDK
//! licence, not ported.
//!
//! Until the field settles, before the lit passes ([`crate::post`]'s `gi-probes`):
//!
//! 1. **Trace** (`gi_trace.wgsl`): each probe of this frame's slice casts
//!    [`Trace::rays`] rays (a spherical Fibonacci set turned at random
//!    each frame) through the scene's two-level BVH. A ray leaving the
//!    scene takes the sky; a hit takes the sun and one local light behind
//!    shadow rays, the field's own light there (so each frame adds a
//!    bounce) and the surface's emission.
//! 2. **Blend** (`gi_blend.wgsl`): each probe gathers its rays into a 6 × 6
//!    octahedral radiance map filtered in time by the multiscale mean
//!    estimator, projected onto first-order harmonics (irradiance over π,
//!    deringed) in its record, and an 8 × 8 map of the distance moments
//!    its visibility test reads, blended in time in a history of its own
//!    and written to its tile of the moments atlas (field_moments.rs); it
//!    moves off the surfaces nearest it, and one inside geometry is marked
//!    so the lit passes leave it out.
//!
//! The cascades are [`COUNTS`] probes each, the first
//! [`GlobalIllumination::spacing`] apart, each next one twice as far
//! apart, centred [`AHEAD`] of their extent ahead of the camera: on the
//! world's cells of their spacing, so a camera moving or turning through
//! a cell's width moves the grid by one plane of probes and the rest keep
//! what they hold. Cascade `c` updates a `2^c`-th of its probes a frame
//! (all of them on the first frame). The live regions need no cascades: a
//! scene with them and no [`crate::PostEffects::gi`] traces its regions
//! alone.

use crate::field::{Entry, Grid, IrradianceRegion, RECORD};
use crate::gi_scene::{GiScene, Placed, Source};
use crate::gpu::copy::GpuCopy;
use glam::{IVec3, Mat3, Vec3};

/// Bounced light from the irradiance field's probes, traced round the
/// camera and in the live regions ([`crate::PostEffects::gi`]), and the
/// screen's near-field bounce over it where the quality draws it
/// (`RenderQuality::ssgi`, ssgi.rs). The cascades and rays are the
/// quality's (`RenderQuality::gi_cascades`, `gi_rays`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlobalIllumination {
    /// The finest cascade's distance between probes, in metres (each next
    /// cascade's is twice its).
    pub spacing: f32,
    /// Scales the light surfaces bounce (1 physical); the sky's light and
    /// emission are not scaled.
    pub intensity: f32,
}

impl Default for GlobalIllumination {
    fn default() -> Self {
        GlobalIllumination {
            spacing: 1.0,
            intensity: 1.0,
        }
    }
}

/// What the probe GI traces this frame: its settings with the quality's
/// cascades (0: the live regions alone) and rays.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Trace {
    pub spacing: f32,
    pub cascades: u32,
    /// Rays a probe casts each time it is updated, 32 to 256.
    pub rays: u32,
    pub intensity: f32,
}

/// The most cascades.
pub const CASCADES: usize = 4;
/// The live region probes a frame updates, over every region: past it,
/// each region updates a share of its probes a frame (a power of two).
const REGION_BUDGET: u32 = 2048;
/// How far ahead of the camera a cascade's centre lies, as a share of its
/// extent along each axis ([`plan`]): looking along an axis, five of its
/// sixteen cells, so the camera sits three to four cells in from the face
/// behind it, clear of the fade over a cascade's outer two cells, and the
/// cascade reaches nine cells ahead at full weight.
const AHEAD: f32 = 0.3125;
/// Each cascade's probes along x, y and z.
pub const COUNTS: [u32; 3] = [16, 8, 16];
/// The radiance map's texels (`GI_RADIANCE`²) and the estimator's vec4 a
/// texel (`gi_blend.wgsl`), and the moments' texels a probe.
const RADIANCE_TEXELS: usize = 36;
const ESTIMATOR_WORDS: usize = 3;
const MOMENT_TEXELS: usize = crate::field_moments::MOMENTS * crate::field_moments::MOMENTS;
/// The radiance's short window blend (Wicked's blendSpeed) and the
/// distance maps' blend a frame.
const SHORT_BLEND: f32 = 0.08;
const DEPTH_BLEND: f32 = 0.05;

/// Capture startup: let the short mean, its variance (half its blend) and
/// depth moments each retain less than 1% of their first sample, even in
/// the slowest cascade. The adaptive long mean remains a stochastic
/// estimate, not a guarantee of noise-free or fully converged transport.
pub(crate) fn capture_frames(trace: &Trace, regions: &[IrradianceRegion]) -> u64 {
    let blend = (SHORT_BLEND * 0.5).min(DEPTH_BLEND);
    let updates = (0.01_f32.ln() / (1.0 - blend).ln()).ceil() as u64;
    let cascades = 1u64 << (trace.cascades.clamp(1, CASCADES as u32) - 1);
    // A probe's first sample lands within its entry's period of the start.
    (1 + updates) * cascades.max(region_period(regions) as u64)
}

/// The share of their probes the live regions update a frame (one in this
/// many): no more than [`REGION_BUDGET`] traced a frame over them all.
fn region_period(regions: &[IrradianceRegion]) -> u32 {
    let probes: usize = regions.iter().map(|r| r.grid().probes()).sum();
    (probes as u32).div_ceil(REGION_BUDGET).next_power_of_two()
}

/// The parameters' stride: one per slice, at dynamic offsets.
const PARAMS_STRIDE: u64 = 256;
/// The slices a frame can hold: one per region and per cascade.
const MAX_SLICES: usize = crate::field::REGIONS + CASCADES;

/// The probes of one cascade.
const fn probes_per_cascade() -> usize {
    (COUNTS[0] * COUNTS[1] * COUNTS[2]) as usize
}

/// The probes of an entry one frame updates: those whose slot index is
/// `phase` mod `period`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Slice {
    pub entry: usize,
    pub period: u32,
    pub phase: u32,
    pub probes: u32,
    /// The slice's first ray in the ray buffer.
    pub first_ray: u32,
}

/// The live entries for `regions` and `trace`'s cascades (none: the
/// regions alone) for the camera at `eye` looking along unit `forward`,
/// their probes from vec4 `live_at`, a visibility tile each, and the
/// slices frame `frame` updates. The regions' probes are stored in an
/// order of their boxes ([`stored`]), whatever order the scene lists
/// them in, so a region keeps its probes when the list is reordered;
/// the entries stay in the scene's order, which is their priority.
///
/// Each cascade is centred [`AHEAD`] of its extent ahead of the eye,
/// not on it: what the frame shows lies ahead, so a camera-centred grid
/// spends half its probes behind the camera and lights the surfaces it
/// looks at from the next, twice as coarse cascade. A camera 8 m from a
/// room's back wall lit it from 1.5 m probes instead of 0.75 m ones and
/// lost a third of the red wall's bleed on the floor and walls beside it.
/// The regions update a share of their probes a frame so that no more
/// than [`REGION_BUDGET`] of theirs are traced.
pub(crate) fn plan(
    trace: &Trace,
    regions: &[IrradianceRegion],
    eye: Vec3,
    forward: Vec3,
    live_at: usize,
    frame: u64,
) -> (Vec<Entry>, Vec<Slice>) {
    let n = trace.cascades.min(CASCADES as u32) as usize;
    let mut entries = Vec::with_capacity(regions.len() + n);
    let mut push = |grid: Grid, probe: usize, region: bool, bounce: f32| {
        entries.push(Entry {
            grid,
            first: live_at + probe * RECORD,
            tile: Some(probe),
            region,
            bounce,
        });
    };
    let mut probe = 0;
    let mut firsts = vec![0; regions.len()];
    for k in stored(regions) {
        firsts[k] = probe;
        probe += regions[k].grid().probes();
    }
    for (r, first) in regions.iter().zip(firsts) {
        push(r.grid(), first, true, r.intensity.max(0.0));
    }
    let counts = IVec3::from_array(COUNTS.map(|c| c as i32));
    for c in 0..n {
        let spacing = trace.spacing.max(0.05) * (1 << c) as f32;
        let ahead = forward * Vec3::from(COUNTS.map(|c| c as f32)) * (spacing * AHEAD);
        let centre = ((eye + ahead) / spacing).floor().as_ivec3();
        let grid = Grid {
            start: centre - counts / 2,
            spacing,
            counts,
        };
        push(grid, probe, false, trace.intensity.max(0.0));
        probe += grid.probes();
    }
    let region_period = region_period(regions);
    let rays = rays(trace);
    let mut slices = Vec::with_capacity(entries.len());
    let mut first_ray = 0u32;
    for (k, e) in entries.iter().enumerate() {
        let probes = e.grid.probes() as u32;
        // After a restart too: a probe starts from its first update's
        // rays whenever that comes, so nothing traces them all at once.
        let period = if e.region {
            region_period
        } else {
            1u32 << (k - regions.len())
        };
        let phase = (frame % period as u64) as u32;
        let probes = (probes - phase.min(probes)).div_ceil(period);
        slices.push(Slice {
            entry: k,
            period,
            phase,
            probes,
            first_ray,
        });
        first_ray += probes * rays;
    }
    (entries, slices)
}

fn rays(trace: &Trace) -> u32 {
    trace.rays.clamp(32, 256)
}

/// The regions' indices in the order their probes are stored: by their
/// boxes and spacing, which is all a region's probes depend on.
fn stored(regions: &[IrradianceRegion]) -> Vec<usize> {
    let key = |r: &IrradianceRegion| [r.min.to_array(), r.max.to_array(), [r.spacing; 3]];
    let mut order: Vec<usize> = (0..regions.len()).collect();
    order.sort_by(|&a, &b| {
        let (a, b) = (key(&regions[a]), key(&regions[b]));
        (a.as_flattened().iter())
            .zip(b.as_flattened())
            .map(|(x, y)| x.total_cmp(y))
            .find(|o| o.is_ne())
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    order
}

/// Whether the probes traced for `a` hold for `b`: the same grids, rays
/// and storage. Their intensities scale a bounce as it is traced
/// ([`Entry::bounce`]) and the scene's order of the regions is their
/// priority, neither of which a probe's history depends on.
fn same_probes(a: (&Trace, &[IrradianceRegion]), b: (&Trace, &[IrradianceRegion])) -> bool {
    let grid = |r: &IrradianceRegion| (r.min, r.max, r.spacing);
    (a.0.spacing, a.0.cascades, a.0.rays) == (b.0.spacing, b.0.cascades, b.0.rays)
        && a.1.len() == b.1.len()
        && (stored(a.1).into_iter())
            .zip(stored(b.1))
            .all(|(x, y)| grid(&a.1[x]) == grid(&b.1[y]))
}

/// The live probes `trace` and `regions` hold.
pub(crate) fn live_probes(trace: &Trace, regions: &[IrradianceRegion]) -> usize {
    let regions: usize = regions.iter().map(|r| r.grid().probes()).sum();
    trace.cascades.min(CASCADES as u32) as usize * probes_per_cascade() + regions
}

/// A rotation drawn from frame `frame` alone (the rays turn every frame,
/// the same way on every run): a unit quaternion from a hash of it.
fn rotation(frame: u64) -> Mat3 {
    let mut s = frame.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ 0xd1b5_4a32_d192_ed03;
    let mut next = || {
        s ^= s >> 33;
        s = s.wrapping_mul(0xff51_afd7_ed55_8ccd);
        s ^= s >> 33;
        (s >> 40) as f32 / (1u64 << 24) as f32
    };
    // Shoemake's uniform random rotation.
    let (u1, u2, u3) = (next(), next(), next());
    let (a, b) = ((1.0 - u1).sqrt(), u1.sqrt());
    let tau = std::f32::consts::TAU;
    let q = glam::Quat::from_xyzw(
        a * (tau * u2).sin(),
        a * (tau * u2).cos(),
        b * (tau * u3).sin(),
        b * (tau * u3).cos(),
    );
    Mat3::from_quat(q.normalize())
}

/// The instances the GI traces: every opaque mesh instance that casts
/// shadows, every terrain with its heights on the CPU and its stamps, the nearest
/// [`crate::gi_scene::MAX_INSTANCES`] to `eye`. Returns `(placed, over_limit)`
/// where `over_limit` is true when truncation by distance to `eye` occurred.
fn placed(scene: &crate::RenderScene, gi: &mut GiScene, eye: Vec3) -> (Vec<Placed>, bool) {
    let mut out = Vec::with_capacity(scene.objects.instances.len() + scene.world.terrains.len());
    let mean = |gi: &mut GiScene, slot: u32| {
        crate::TextureHandle::from_slot(slot).map_or(Vec3::ONE, |t| {
            scene.texture_mean(t).unwrap_or_else(|| {
                gi.texture_mean(t.index(), scene.texture_revision(t.index()), || {
                    scene.texture(t)
                })
            })
        })
    };
    let mut surface = |handle: crate::MeshHandle, material, tint: Vec3| {
        let m = scene.standard_material(material)?;
        if m.transparent != 0 && m.opacity < 0.5 || m.transmission > 0.5 {
            return None;
        }
        let mesh = scene.mesh(handle).filter(|d| !d.indices.is_empty())?;
        let source = Source::Mesh(handle.index(), scene.mesh_revision(handle.index()));
        let mut albedo = m.color * mean(gi, m.map) * (1.0 - m.metalness.clamp(0.0, 1.0));
        if m.foliage > 0.0 {
            // A plant's leaf atlas is white under its vertex pigment. A probe
            // hit needs that pigment even when its BVH uses a coarser mesh.
            let pigment = gi.leaf_colors.entry(source).or_insert_with(|| {
                let sum: Vec3 = mesh
                    .vertices
                    .iter()
                    .map(|v| Vec3::from_slice(&v.color))
                    .sum();
                sum / mesh.vertices.len() as f32
            });
            albedo *= *pigment;
        }
        // Bark, stone and leaf litter return the instance's colour too.
        albedo *= tint;
        let emissive = m.emissive * m.emissiveIntensity.max(0.0) * mean(gi, m.emissiveMap);
        Some(Placed {
            source,
            transform: glam::Mat4::IDENTITY,
            albedo: albedo.clamp(Vec3::ZERO, Vec3::ONE),
            foliage: m.foliage.clamp(0.0, 1.0),
            emissive,
            two_sided: m.side != 0,
        })
    };
    for inst in &scene.objects.instances {
        if inst.cast_shadows
            && let Some(hit) = surface(inst.mesh, inst.material, inst.fx.tint)
        {
            out.push(Placed {
                transform: inst.transform,
                ..hit
            });
        }
    }
    // Use the set, not the camera's culled list: the tree behind the
    // camera can shade a probe in front of it. Parts share one placement.
    let draws = &scene.world.scatters;
    for (i, draw) in draws.iter().enumerate() {
        let Some(inst) = draws[crate::ScatterDraw::placed_by(draws, i)].instances else {
            continue;
        };
        let Some(set) = scene.world.instance_sets.get(inst.set) else {
            continue;
        };
        let Some(hit) = surface(draw.mesh, draw.material, Vec3::ONE) else {
            continue;
        };
        let model = inst.transform
            * glam::Mat4::from_translation(Vec3::from_array(set.origin.map(|x| x as f32)));
        for copy in set.instances.iter().filter(|copy| copy.kind == inst.kind) {
            out.push(Placed {
                transform: model * copy.transform(),
                ..hit
            });
        }
    }
    let layer_albedo = |gi: &mut GiScene, l: &crate::TerrainLayer| {
        l.color
            * l.albedo.map_or(Vec3::ONE, |h| {
                scene.texture_mean(h).unwrap_or_else(|| {
                    gi.texture_mean(h.index(), scene.texture_revision(h.index()), || {
                        scene.texture(h)
                    })
                })
            })
    };
    let terrain_albedo = |gi: &mut GiScene, t: &crate::Terrain| {
        if t.layers.is_empty() {
            return Vec3::splat(0.5);
        }
        if t.layers.len() > 1
            && let Some(data) = scene.terrain(t.terrain)
            && let Some(ctrl) = &data.control
        {
            let pages = ctrl.pages() as usize;
            let texels = (ctrl.width as usize).saturating_mul(ctrl.height as usize);
            let page_bytes = texels.saturating_mul(4);
            if texels > 0 && page_bytes > 0 {
                let layer_count = t.layers.len().min(pages * 4);
                let step = (texels / 4096).max(1);
                let mut sums = [0.0f64; crate::MAX_TERRAIN_LAYERS];
                for p in 0..pages {
                    let base = p * page_bytes;
                    if base + page_bytes > ctrl.rgba.len() {
                        break;
                    }
                    let slice = &ctrl.rgba[base..base + page_bytes];
                    for i in (0..texels).step_by(step) {
                        let o = i * 4;
                        for c in 0..4 {
                            let idx = p * 4 + c;
                            if idx < layer_count {
                                sums[idx] += f64::from(slice[o + c]);
                            }
                        }
                    }
                }
                let total: f64 = sums[..layer_count].iter().sum();
                if total > 0.0 {
                    let mut weighted = Vec3::ZERO;
                    for (idx, layer) in t.layers[..layer_count].iter().enumerate() {
                        if sums[idx] > 0.0 {
                            weighted += layer_albedo(gi, layer) * (sums[idx] / total) as f32;
                        }
                    }
                    return weighted.clamp(Vec3::ZERO, Vec3::ONE);
                }
            }
        }
        layer_albedo(gi, &t.layers[0]).clamp(Vec3::ZERO, Vec3::ONE)
    };
    for t in &scene.world.terrains {
        if !t.visible || scene.terrain(t.terrain).is_none() {
            continue;
        }
        let index = t.terrain.index();
        out.push(Placed {
            source: Source::Terrain(index, scene.terrain_revision(index)),
            transform: t.transform,
            albedo: terrain_albedo(gi, t),
            foliage: 0.0,
            emissive: Vec3::ZERO,
            two_sided: false,
        });
    }
    // A terrain's stamps are its ground where its holes are cut (a cave,
    // an arch, an overhang): without them the probes under the holes see
    // the heightfield's back faces and nothing of the light in the cave.
    for st in &scene.world.terrain_stamps {
        let Some(t) = scene.world.terrains.get(st.terrain) else {
            continue;
        };
        if !t.visible || scene.mesh(st.mesh).is_none_or(|d| d.indices.is_empty()) {
            continue;
        }
        // Its faces under the ground take the layers that are not the
        // surface's alone (a cave's rock, not the grass over it).
        let under: Vec<_> = t.layers.iter().filter(|l| !l.surface_only).collect();
        let albedo = if under.is_empty() {
            terrain_albedo(gi, t)
        } else {
            let sum = under
                .iter()
                .fold(Vec3::ZERO, |a, l| a + layer_albedo(gi, l));
            (sum / under.len() as f32).clamp(Vec3::ZERO, Vec3::ONE)
        };
        out.push(Placed {
            source: Source::Mesh(st.mesh.index(), scene.mesh_revision(st.mesh.index())),
            transform: st.transform,
            albedo,
            foliage: 0.0,
            emissive: Vec3::ZERO,
            two_sided: false,
        });
    }
    let over_limit = out.len() > crate::gi_scene::MAX_INSTANCES;
    if over_limit {
        let d = |p: &Placed| p.transform.w_axis.truncate().distance_squared(eye);
        out.sort_by(|a, b| d(a).total_cmp(&d(b)));
        out.truncate(crate::gi_scene::MAX_INSTANCES);
    }
    (out, over_limit)
}

#[test]
fn probe_hits_keep_leaf_pigment_and_track_mesh_revisions() {
    let mut scene = crate::RenderScene::new();
    let mut gi = GiScene::default();
    let leaf = |green| crate::MeshData {
        vertices: [[0., 0., 0.], [1., 0., 0.], [0., 1., 0.]]
            .map(|position| crate::Vertex {
                position,
                color: [0.25, green, 0.125, 1.0],
                ..Default::default()
            })
            .to_vec(),
        indices: vec![0, 1, 2],
    };
    let mesh = scene.add_mesh(leaf(0.5));
    let material = scene.add_standard_material(crate::StandardMaterial {
        foliage: 0.75,
        color: Vec3::ONE,
        ..Default::default()
    });
    scene.add_instance(mesh, material, glam::Mat4::IDENTITY);
    scene.objects.instances[0].fx.tint = Vec3::new(0.5, 1.0, 0.25);
    let first = placed(&scene, &mut gi, Vec3::ZERO).0[0];
    assert_eq!(first.albedo, Vec3::new(0.125, 0.5, 0.03125));
    assert_eq!(first.foliage, 0.75);
    assert!(scene.set_mesh(mesh, leaf(0.25)));
    assert_eq!(placed(&scene, &mut gi, Vec3::ZERO).0[0].albedo.y, 0.25);

    use og_render_data::instances::{Instance, InstanceSet};
    scene.world.instance_sets.push(
        InstanceSet {
            origin: [5., 0., -2.],
            instances: [0, 1]
                .map(|kind| Instance::new(Vec3::X, glam::Quat::IDENTITY, Vec3::ONE, kind, 0))
                .to_vec(),
        }
        .into(),
    );
    let draw = crate::ScatterDraw {
        id: 1,
        terrain: 0,
        mesh,
        material,
        scatter: Default::default(),
        impostor: None,
        with: None,
        lods: [None; 2],
        lod_materials: [None; 2],
        instances: Some(crate::ScatterInstances {
            set: 0,
            kind: 1,
            transform: glam::Mat4::from_scale(Vec3::splat(2.)),
        }),
    };
    scene.world.scatters.extend([
        draw,
        crate::ScatterDraw {
            with: Some(0),
            instances: None,
            ..draw
        },
    ]);
    let hits = placed(&scene, &mut gi, Vec3::ZERO).0;
    assert_eq!(hits.len(), 3);
    assert_eq!(hits[1], hits[2]);
    assert_eq!(hits[1].transform.w_axis.truncate(), Vec3::new(12., 0., -4.));
    assert_eq!(hits[1].albedo, Vec3::new(0.25, 0.25, 0.125));

    let bark = scene.add_standard_material(crate::StandardMaterial {
        color: Vec3::new(0.5, 0.25, 0.125),
        ..Default::default()
    });
    scene.objects.instances[0].material = bark;
    let trunk = placed(&scene, &mut gi, Vec3::ZERO).0[0];
    assert_eq!(trunk.albedo, Vec3::new(0.25, 0.25, 0.03125));
    assert_eq!(trunk.foliage, 0.0);
}

fn terrain_placed_hash(scene: &crate::RenderScene) -> u64 {
    let mut words = Vec::with_capacity(
        2 + scene.world.terrains.len() * 24 + scene.world.terrain_stamps.len() * 18,
    );
    words.push(scene.world.terrains.len() as u64);
    for t in &scene.world.terrains {
        words.push(u64::from(t.visible));
        let idx = t.terrain.index();
        words.push(idx as u64);
        words.push(scene.terrain_revision(idx));
        for f in t.transform.to_cols_array() {
            words.push(u64::from(f.to_bits()));
        }
        words.push(t.layers.len() as u64);
        for l in &t.layers {
            for f in l.color.to_array() {
                words.push(u64::from(f.to_bits()));
            }
            words.push(l.albedo.map_or(u64::MAX, |h| h.index() as u64));
            words.push(u64::from(l.surface_only));
        }
    }
    words.push(scene.world.terrain_stamps.len() as u64);
    for st in &scene.world.terrain_stamps {
        words.push(st.terrain as u64);
        words.push(st.mesh.index() as u64);
        for f in st.transform.to_cols_array() {
            words.push(u64::from(f.to_bits()));
        }
    }
    og_core::hash::hash_words(words)
}

/// `GiParams` (gi_trace.wgsl, gi_blend.wgsl), one per slice.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct GiParams {
    rotation: [[f32; 4]; 3],
    grid0: [f32; 4],
    grid1: [f32; 4],
    slice: [u32; 4],
    trace: [f32; 4],
    blend: [f32; 4],
    misc: [u32; 4],
    tiles: [u32; 4],
}

/// A storage buffer grown to fit (in bytes, to a power of two).
struct Grown {
    label: &'static str,
    usage: wgpu::BufferUsages,
    buffer: Option<wgpu::Buffer>,
    /// Bumped when the buffer is made again.
    generation: u64,
}

impl Grown {
    fn new(label: &'static str, extra_usage: wgpu::BufferUsages) -> Grown {
        Grown {
            label,
            usage: wgpu::BufferUsages::STORAGE | extra_usage,
            buffer: None,
            generation: 0,
        }
    }

    /// The buffer, at least `bytes` long; true when it was made again.
    fn fit(&mut self, device: &wgpu::Device, bytes: u64) -> bool {
        if self.buffer.as_ref().is_some_and(|b| b.size() >= bytes) {
            return false;
        }
        self.buffer = Some(crate::traffic::create_buffer(
            device,
            &wgpu::BufferDescriptor {
                label: Some(self.label),
                size: bytes.max(256).next_power_of_two(),
                usage: self.usage,
                mapped_at_creation: false,
            },
        ));
        self.generation += 1;
        true
    }

    fn get(&self) -> &wgpu::Buffer {
        self.buffer.as_ref().expect("fitted first")
    }

    fn bytes(&self) -> u64 {
        self.buffer.as_ref().map_or(0, wgpu::Buffer::size)
    }
}

/// The trace module (`crate::shaders` validates it): the frame group with
/// the probe sampling, the light tables, the trace.
pub(crate) fn trace_source() -> String {
    format!(
        "{}{}{}{}{}",
        crate::FRAME_WGSL,
        crate::SHADOW_SUN_WGSL,
        crate::clusters::wgsl(),
        wgsl!("foliage_bsdf.wgsl"),
        wgsl!("gi_trace.wgsl")
    )
}

/// The blend module.
pub(crate) fn blend_source() -> String {
    wgsl_library!("gi_common.wgsl", "gi_blend.wgsl").to_string()
}

/// Inputs to gi_trace beyond the grids, BVH and baked field. Compare the
/// actual light records, not just their count, and exclude TAA and clocks.
#[derive(Clone, PartialEq)]
struct Illumination {
    environment: Option<super::environment::EnvironmentKey>,
    scale: f32,
    sun: [f32; 4],
    color: [f32; 4],
    anchor: [f32; 4],
    bias: [[f32; 4]; crate::frame::CASCADES],
    origin: [f32; 4],
    clouds: [[f32; 4]; crate::clouds::CLOUD_VEC4S],
}

#[derive(Clone, Default)]
struct Convergence {
    stable: u64,
    light: Option<Illumination>,
    locals: Vec<u8>,
}

/// The probe GI's GPU side.
pub(crate) struct GiProbes {
    /// The frame group's bindings the trace reads (0 to 4, 6, 7, 8, 12),
    /// visible to compute.
    pub frame_layout: wgpu::BindGroupLayout,
    trace_layout: wgpu::BindGroupLayout,
    blend_layout: wgpu::BindGroupLayout,
    trace: crate::deferred::Deferred<wgpu::ComputePipeline>,
    blend: crate::deferred::Deferred<wgpu::ComputePipeline>,
    params: wgpu::Buffer,
    bvh: Grown,
    rays: Grown,
    estimator: Grown,
    /// The live probes' distance moments in time (gi_blend.wgsl), the
    /// blend's alone: the lit passes read them from the moments atlas.
    history: Grown,
    scene: GiScene,
    /// What the probes were traced with (another starts them again): the
    /// trace, the live regions and where their probes start.
    trace_desc: Option<Trace>,
    sky_light: Option<f32>,
    regions: Vec<IrradianceRegion>,
    live_at: usize,
    /// Frames traced since the last start.
    frame: u64,
    /// This frame's live entries and slices.
    entries: Vec<Entry>,
    slices: Vec<Slice>,
    convergence: Convergence,
    /// The checkpoint restores irradiance, not the scratch BVH. Compare
    /// the first frame after restore to the saved scene, not the scratch.
    restored: Option<Vec<Placed>>,
    /// Key of the last `placed()` + BVH update:
    /// `(scene_id, kept_list, instance_count, asset_rev, terrain_hash, over_limit, eye_bits)`.
    last_placed_key: Option<PlacedKey>,
    params_bytes: Vec<u8>,
    trace_bind:
        std::cell::RefCell<crate::gpu::bind_cache::SingleBindCache<(wgpu::Buffer, wgpu::Buffer)>>,
    blend_bind: std::cell::RefCell<crate::gpu::bind_cache::SingleBindCache<GiBlendBindKey>>,
    frame_bind: std::cell::RefCell<crate::gpu::bind_cache::SingleBindCache<GiFrameBindKey>>,
}

type PlacedKey = (u64, u64, usize, u64, u64, bool, [u32; 3]);

type GiFrameBindKey = (
    wgpu::Buffer,
    wgpu::TextureView,
    wgpu::Sampler,
    wgpu::TextureView,
    wgpu::TextureView,
    wgpu::Buffer,
    wgpu::Buffer,
    wgpu::TextureView,
);

type GiBlendBindKey = (
    wgpu::Buffer,
    wgpu::Buffer,
    wgpu::Buffer,
    wgpu::Buffer,
    wgpu::TextureView,
);

/// Probe records, estimator, moments (their history and atlas) and
/// rotation phase kept across a capture or presentation checkpoint. The
/// trace's scratch rays are overwritten.
pub(crate) struct GiSave {
    trace: Trace,
    regions: Vec<IrradianceRegion>,
    sky_light: Option<f32>,
    convergence: Convergence,
    placed: Vec<Placed>,
    entries: Vec<Entry>,
    baked: Vec<crate::field::BakedRegion>,
    live_at: usize,
    frame: u64,
    gpu: GpuCopy,
}

impl GiSave {
    pub(crate) fn bytes(&self) -> u64 {
        self.gpu.bytes()
    }
}

impl GiProbes {
    pub(crate) fn save(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        field: &crate::field::Field,
    ) -> Option<GiSave> {
        Some(GiSave {
            trace: self.trace_desc?,
            regions: self.regions.clone(),
            sky_light: self.sky_light,
            convergence: self.convergence.clone(),
            placed: self
                .restored
                .as_ref()
                .unwrap_or(&self.scene.last_placed)
                .clone(),
            entries: self.entries.clone(),
            baked: field.baked.clone(),
            live_at: self.live_at,
            frame: self.frame,
            gpu: GpuCopy::of(
                device,
                encoder,
                &[&field.moments.texture],
                &[&field.buffer, self.estimator.get(), self.history.get()],
            ),
        })
    }

    pub(crate) fn restore(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        field: &mut crate::field::Field,
        saved: Option<&GiSave>,
    ) -> bool {
        self.restart();
        let Some(s) = saved else { return true };
        let (Some(estimator), Some(history)) = (&self.estimator.buffer, &self.history.buffer)
        else {
            return false;
        };
        if !s.gpu.back(
            encoder,
            &[&field.moments.texture],
            &[&field.buffer, estimator, history],
        ) {
            return false;
        }
        self.trace_desc = Some(s.trace);
        self.sky_light = s.sky_light;
        self.convergence.clone_from(&s.convergence);
        self.restored = Some(s.placed.clone());
        self.entries.clone_from(&s.entries);
        field.restore(&s.baked);
        self.regions = s.regions.clone();
        self.live_at = s.live_at;
        self.frame = s.frame;
        true
    }

    // A guarded entry into the engine's `render3d` module (wasm-modules.json).
    #[inline(never)]
    pub fn new(device: &wgpu::Device) -> GiProbes {
        let compute = wgpu::ShaderStages::COMPUTE;
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: compute,
            ty,
            count: None,
        };
        let storage = |read_only| wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Storage { read_only },
            has_dynamic_offset: false,
            min_binding_size: None,
        };
        let params = wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: true,
            min_binding_size: wgpu::BufferSize::new(std::mem::size_of::<GiParams>() as u64),
        };
        let frame_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("gi probes frame"),
            entries: &[
                entry(
                    0,
                    wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                ),
                crate::shadow_atlas::atlas_layout_entry(1, compute),
                crate::shadow_atlas::compare_layout_entry(2, compute),
                // The reflection atlas (reflection_atlas.rs): the sky a ray
                // that hits nothing sees.
                crate::reflection_atlas::layout_entry(3, compute),
                // The field's moments (field_moments.rs): the bounce a hit
                // takes from the field is tested for visibility.
                crate::field_moments::layout_entry(4, compute),
                entry(
                    6,
                    wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                ),
                entry(7, storage(true)),
                entry(8, storage(true)),
                crate::clouds::CloudShadow::layout_entry(12, compute),
            ],
        });
        let trace_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("gi probes trace"),
            entries: &[
                entry(0, storage(true)),
                entry(1, storage(false)),
                entry(2, params),
            ],
        });
        let blend_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("gi probes blend"),
            entries: &[
                entry(0, storage(true)),
                entry(1, storage(false)),
                entry(2, storage(false)),
                entry(3, params),
                entry(4, storage(false)),
                crate::field_moments::storage_layout_entry(5),
            ],
        });
        let pipeline = |label: &'static str,
                        layouts: &[Option<&wgpu::BindGroupLayout>],
                        source: String,
                        entry: &'static str| {
            let module = crate::gpu::shader_module(
                device,
                wgpu::ShaderModuleDescriptor {
                    label: Some(label),
                    source: wgpu::ShaderSource::Wgsl(source.into()),
                },
            );
            let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(label),
                bind_group_layouts: layouts,
                immediate_size: 0,
            });
            let pipeline = crate::deferred::Deferred::from_compute_desc(
                device,
                crate::deferred::OwnedComputePipelineDesc {
                    label: label.into(),
                    layout: Some(layout),
                    module,
                    entry_point: entry.into(),
                    overrides: Vec::new(),
                },
            );
            crate::deferred::Start::start(&pipeline);
            pipeline
        };
        let trace = pipeline(
            "gi probes trace",
            &[Some(&frame_layout), Some(&trace_layout)],
            trace_source(),
            "cs_trace",
        );
        let blend = pipeline(
            "gi probes blend",
            &[Some(&blend_layout)],
            blend_source(),
            "cs_blend",
        );
        let params = crate::traffic::create_buffer(
            device,
            &wgpu::BufferDescriptor {
                label: Some("gi probes params"),
                size: PARAMS_STRIDE * MAX_SLICES as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            },
        );
        GiProbes {
            frame_layout,
            trace_layout,
            blend_layout,
            trace,
            blend,
            params,
            bvh: Grown::new("gi probes scene", wgpu::BufferUsages::COPY_DST),
            rays: Grown::new("gi probes rays", wgpu::BufferUsages::empty()),
            estimator: Grown::new(
                "gi probes estimator",
                wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::COPY_SRC,
            ),
            history: Grown::new(
                "gi probes moments",
                wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::COPY_SRC,
            ),
            scene: GiScene::default(),
            trace_desc: None,
            sky_light: None,
            regions: Vec::new(),
            live_at: 0,
            frame: 0,
            entries: Vec::new(),
            slices: Vec::new(),
            convergence: Convergence::default(),
            restored: None,
            last_placed_key: None,
            params_bytes: Vec::new(),
            trace_bind: Default::default(),
            blend_bind: Default::default(),
            frame_bind: Default::default(),
        }
    }

    /// Starts the probes again on the next frame (the buffer or atlas
    /// holding them was made again).
    pub fn restart(&mut self) {
        self.trace_desc = None;
        self.restored = None;
        self.last_placed_key = None;
    }

    /// Keep the estimator, visibility and rotation phase on ordinary edits.
    pub fn wake(&mut self) {
        self.convergence.stable = 0;
    }

    /// Mesh, terrain and texture revisions are local to one scene.
    pub fn reset_scene(&mut self) {
        self.scene = GiScene::default();
        self.restart();
    }

    /// Turns the probes off: the lit passes stop reading them.
    pub fn disable(&mut self) {
        self.restart();
        self.entries.clear();
        self.slices.clear();
    }

    /// This frame's live entries, for the field's header.
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// Plan the field before the frame bindings are made. Only commit the
    /// slices once the light and shadow plans are known (`relight`).
    // A guarded entry into the engine's `render3d` module (wasm-modules.json).
    #[allow(clippy::too_many_arguments)]
    #[inline(never)]
    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        scene: &crate::RenderScene,
        trace: Trace,
        regions: &[IrradianceRegion],
        live_at: usize,
        resource_key: (u64, u64),
    ) {
        // A time jump must not bounce yesterday's irradiance back into the
        // field and then freeze it in a room capture. Gradual changes still blend.
        let sky_light = crate::sky_clear::live_light(scene);
        let kept = !crate::sky_clear::light_changed(self.sky_light, sky_light)
            && self.live_at == live_at
            && (self.trace_desc.as_ref())
                .is_some_and(|was| same_probes((was, &self.regions), (&trace, regions)));
        self.sky_light = sky_light;
        if !kept {
            self.frame = 0;
        }
        self.trace_desc = Some(trace);
        self.regions = regions.to_vec();
        self.live_at = live_at;
        let eye = scene.frame.camera.position;
        let forward = (scene.frame.camera.target - eye).normalize_or_zero();
        let eye_bits = eye.to_array().map(f32::to_bits);
        let terrain_hash = terrain_placed_hash(scene);
        let inst_n = scene.objects.instances.len();
        let kept_inst = scene.objects.kept;
        // The kept list tracks ordinary objects only. Instance sets can
        // move or be replaced independently, even at equal count.
        let cacheable = kept_inst.list != 0 && scene.world.instance_sets.is_empty();
        let steady_placed = self.restored.is_none()
            && self.bvh.buffer.is_some()
            && cacheable
            && scene.objects.dirty_instances.is_empty()
            && kept_inst.count >= inst_n
            && self.last_placed_key.is_some_and(
                |(prev_scene, prev_list, prev_n, prev_asset, prev_terrain, prev_over, prev_eye)| {
                    (prev_scene, prev_n, prev_asset, prev_terrain)
                        == (resource_key.0, inst_n, resource_key.1, terrain_hash)
                        && (prev_list == kept_inst.list
                            || (kept_inst.from != 0 && prev_list == kept_inst.from))
                        && (!prev_over || prev_eye == eye_bits)
                },
            );
        let moved = if steady_placed {
            if let Some((_, list, _, _, _, _, _)) = self.last_placed_key.as_mut() {
                *list = kept_inst.list;
            }
            self.scene.tlas_dirty = false;
            false
        } else {
            let (placed, over_limit) = placed(scene, &mut self.scene, eye);
            self.scene.update(&placed, |s| match s {
                Source::Mesh(i, _) => scene
                    .mesh_handle(i)
                    .and_then(|h| scene.mesh(h))
                    .map(|m| {
                        let p: Vec<Vec3> =
                            m.vertices.iter().map(|v| Vec3::from(v.position)).collect();
                        crate::gi_scene::mesh_triangles(
                            &p,
                            &m.indices,
                            crate::gi_scene::MAX_BLAS_TRIANGLES,
                        )
                    })
                    .unwrap_or_default(),
                Source::Terrain(i, _) => scene
                    .world
                    .terrains
                    .iter()
                    .find(|t| t.terrain.index() == i)
                    .and_then(|t| scene.terrain(t.terrain))
                    .map(crate::gi_scene::terrain_triangles)
                    .unwrap_or_default(),
            });
            let words = &self.scene.words;
            // A new buffer, or the bottom levels laid out again: all of it.
            // Else the slots written since, and the top level after them.
            if self.bvh.fit(device, (words.len() * 16) as u64) || self.scene.static_dirty {
                crate::traffic::write_buffer(queue, self.bvh.get(), 0, bytemuck::cast_slice(words));
            } else {
                let tail = self.scene.static_len..words.len();
                let top = self.scene.tlas_dirty.then_some(tail);
                for span in self.scene.dirty_ranges.iter().cloned().chain(top) {
                    crate::traffic::write_buffer(
                        queue,
                        self.bvh.get(),
                        (span.start * 16) as u64,
                        bytemuck::cast_slice(&words[span]),
                    );
                }
            }
            self.scene.dirty_ranges.clear();
            self.scene.static_dirty = false;
            self.last_placed_key = cacheable.then_some((
                resource_key.0,
                kept_inst.list,
                inst_n,
                resource_key.1,
                terrain_hash,
                over_limit,
                if over_limit { eye_bits } else { [0; 3] },
            ));
            let moved = self
                .restored
                .take()
                .map_or(self.scene.tlas_dirty, |saved| saved != placed);
            self.scene.tlas_dirty = false;
            moved
        };
        let (entries, slices) = plan(&trace, regions, eye, forward, live_at, self.frame);
        if !kept || moved || self.entries != entries {
            self.wake();
        }
        let rays = rays(&trace);
        let probes: usize = entries.iter().map(|e| e.grid.probes()).sum();
        // A frame's most rays: every entry's largest slice, its first.
        let traced: usize = (slices.iter())
            .map(|s| entries[s.entry].grid.probes().div_ceil(s.period as usize))
            .sum();
        self.rays.fit(device, (traced * rays as usize * 16) as u64);
        self.estimator.fit(
            device,
            (probes * RADIANCE_TEXELS * ESTIMATOR_WORDS * 16) as u64,
        );
        self.history
            .fit(device, (probes * MOMENT_TEXELS * 8) as u64);
        self.entries = entries;
        self.slices = slices;
    }

    /// All entries feed one another through gi_gather. Wait for the slowest
    /// slice to receive the same history as a reference capture, then leave
    /// the field bound and omit both dispatches until an input changes.
    pub fn relight(
        &mut self,
        queue: &wgpu::Queue,
        frame: &crate::frame::FrameUniform,
        lights: &[crate::frame::LightGpu],
        environment: Option<super::environment::EnvironmentKey>,
        changing: bool,
    ) {
        let Some(trace) = self.trace_desc else { return };
        let c = &mut self.convergence;
        if changing {
            c.stable = 0;
        } else {
            let light = Illumination {
                environment,
                scale: frame.params[0],
                sun: frame.light_dir,
                color: frame.light_color,
                anchor: frame.cascade_anchor,
                bias: frame.cascade_bias,
                origin: frame.origin,
                clouds: frame.atmosphere.clouds,
            };
            let locals = bytemuck::cast_slice(lights);
            if c.light.as_ref() != Some(&light) || c.locals != locals {
                c.stable = 0;
                c.light = Some(light);
                c.locals.clear();
                c.locals.extend_from_slice(locals);
            }
            if c.stable >= capture_frames(&trace, &self.regions) {
                self.slices.clear();
                return;
            }
            c.stable += 1;
        }
        self.write_params(queue, lights.len());
    }

    pub fn write_params(&mut self, queue: &wgpu::Queue, kept_lights: usize) {
        let rays = rays(&self.trace_desc.expect("a traced frame"));
        let entries = &self.entries;
        let slices = &self.slices;
        let r = rotation(self.frame);
        let reach = entries
            .iter()
            .map(|e| e.grid.spacing * e.grid.counts.max_element() as f32)
            .fold(0.0, f32::max);
        let bytes = &mut self.params_bytes;
        bytes.resize(PARAMS_STRIDE as usize * slices.len(), 0);
        for (k, s) in slices.iter().enumerate() {
            let e = &entries[s.entry];
            let tile = e.tile.expect("a live entry has tiles");
            let p = GiParams {
                rotation: [
                    r.x_axis.extend(0.0).to_array(),
                    r.y_axis.extend(0.0).to_array(),
                    r.z_axis.extend(0.0).to_array(),
                ],
                grid0: e.grid.start.as_vec3().extend(e.grid.spacing).to_array(),
                grid1: e.grid.counts.as_vec3().extend(e.first as f32).to_array(),
                slice: [s.period, s.phase, s.probes, rays],
                trace: [
                    f32::from_bits(self.scene.root as u32),
                    self.scene.instances as f32,
                    e.bounce,
                    // Far enough to leave the largest entry.
                    2.0 * reach,
                ],
                blend: [1.5 * e.grid.spacing, SHORT_BLEND, DEPTH_BLEND, 0.0],
                misc: [
                    (self.frame % (1 << 24)) as u32,
                    s.first_ray,
                    (tile * RADIANCE_TEXELS * ESTIMATOR_WORDS) as u32,
                    kept_lights.min(crate::MAX_LIGHTS) as u32,
                ],
                tiles: [tile as u32, 0, 0, 0],
            };
            let o = k * PARAMS_STRIDE as usize;
            bytes[o..o + std::mem::size_of::<GiParams>()].copy_from_slice(bytemuck::bytes_of(&p));
        }
        crate::traffic::write_buffer(queue, &self.params, 0, bytes);
        self.frame += 1;
    }

    #[cfg(target_arch = "wasm32")]
    pub(crate) fn ahead(&self) -> bool {
        self.trace.ahead() & self.blend.ahead()
    }

    /// Whether this frame traces.
    pub fn due(&self) -> bool {
        !self.slices.is_empty()
    }

    /// Records this frame's trace and blend, caching the frame bind group
    /// over the frame uniform, the shadow atlas, the reflection atlas, the
    /// field, light tables and the clouds' shadow.
    // A guarded entry into the engine's `render3d` module (wasm-modules.json).
    #[allow(clippy::too_many_arguments)]
    #[inline(never)]
    pub fn record(
        &self,
        device: &wgpu::Device,
        encoder: &mut crate::Encoder,
        frame_buffer: &wgpu::Buffer,
        (atlas, compare): (&wgpu::TextureView, &wgpu::Sampler),
        (reflections, ibl_sampler): (&wgpu::TextureView, &wgpu::Sampler),
        light_tables: &wgpu::Buffer,
        field: &crate::field::Field,
        cloud_shadow: &wgpu::TextureView,
    ) {
        let probes = &field.buffer;
        let moments = &field.moments.view;
        let mut frame_cache = self.frame_bind.borrow_mut();
        let frame = frame_cache.get_or_insert_with(
            (
                frame_buffer.clone(),
                atlas.clone(),
                compare.clone(),
                reflections.clone(),
                moments.clone(),
                light_tables.clone(),
                probes.clone(),
                cloud_shadow.clone(),
            ),
            || {
                crate::volumetric::bind_at(
                    device,
                    "gi probes frame",
                    &self.frame_layout,
                    &[
                        (0, frame_buffer.as_entire_binding()),
                        (1, wgpu::BindingResource::TextureView(atlas)),
                        (2, wgpu::BindingResource::Sampler(compare)),
                        (3, wgpu::BindingResource::TextureView(reflections)),
                        (4, wgpu::BindingResource::TextureView(moments)),
                        (6, wgpu::BindingResource::Sampler(ibl_sampler)),
                        (7, light_tables.as_entire_binding()),
                        (8, probes.as_entire_binding()),
                        (12, wgpu::BindingResource::TextureView(cloud_shadow)),
                    ],
                )
            },
        );
        let params = wgpu::BindingResource::Buffer(wgpu::BufferBinding {
            buffer: &self.params,
            offset: 0,
            size: wgpu::BufferSize::new(std::mem::size_of::<GiParams>() as u64),
        });
        let bvh_buf = self.bvh.get();
        let rays_buf = self.rays.get();
        let est_buf = self.estimator.get();
        let history_buf = self.history.get();
        let mut trace_cache = self.trace_bind.borrow_mut();
        let trace = trace_cache.get_or_insert_with((bvh_buf.clone(), rays_buf.clone()), || {
            crate::volumetric::bind_at(
                device,
                "gi probes trace",
                &self.trace_layout,
                &[
                    (0, bvh_buf.as_entire_binding()),
                    (1, rays_buf.as_entire_binding()),
                    (2, params.clone()),
                ],
            )
        });
        let mut blend_cache = self.blend_bind.borrow_mut();
        let blend = blend_cache.get_or_insert_with(
            (
                rays_buf.clone(),
                probes.clone(),
                est_buf.clone(),
                history_buf.clone(),
                moments.clone(),
            ),
            || {
                crate::volumetric::bind_at(
                    device,
                    "gi probes blend",
                    &self.blend_layout,
                    &[
                        (0, rays_buf.as_entire_binding()),
                        (1, probes.as_entire_binding()),
                        (2, est_buf.as_entire_binding()),
                        (3, params),
                        (4, history_buf.as_entire_binding()),
                        (5, wgpu::BindingResource::TextureView(moments)),
                    ],
                )
            },
        );
        let rays = self.trace_desc.map_or(64, |d| rays(&d));
        // A restart must not trace a first bounce through the previous
        // run's irradiance or carry over stale estimator/moments history:
        // the live probes start from zero (the baked regions before them stay).
        if self.frame == 1 {
            let live: usize = self.entries.iter().map(|e| e.grid.probes()).sum();
            encoder.clear_buffer(
                probes,
                (self.live_at * 16) as u64,
                Some((live * RECORD * 16) as u64),
            );
            encoder.clear_buffer(est_buf, 0, None);
            encoder.clear_buffer(history_buf, 0, None);
        }
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("gi probes"),
            timestamp_writes: None,
        });
        pass.set_pipeline(self.trace.wait());
        pass.set_bind_group(0, frame, &[]);
        for (k, s) in self.slices.iter().enumerate() {
            pass.set_bind_group(1, trace, &[(k as u64 * PARAMS_STRIDE) as u32]);
            pass.dispatch_workgroups(s.probes.div_ceil(64), rays, 1);
        }
        pass.set_pipeline(self.blend.wait());
        for (k, s) in self.slices.iter().enumerate() {
            pass.set_bind_group(0, blend, &[(k as u64 * PARAMS_STRIDE) as u32]);
            pass.dispatch_workgroups(s.probes, 1, 1);
        }
    }

    /// The GPU memory it holds, in bytes.
    pub fn bytes(&self) -> u64 {
        self.bvh.bytes()
            + self.rays.bytes()
            + self.estimator.bytes()
            + self.history.bytes()
            + self.params.size()
    }
}
