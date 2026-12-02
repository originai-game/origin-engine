//! Per-frame math: camera matrices (with the TAA jitter), the local
//! lights' shadow views, frustum culling,
//! and the frame uniform the lit shaders read (`shaders/frame.wgsl`).

pub(crate) mod auto_quality;
pub(crate) mod fx;
pub mod graph;
mod group;
pub(crate) use group::FrameGroupParts;
pub(crate) mod origin;
pub(crate) mod projection;
pub(crate) mod quality;
pub(crate) mod timing;
pub(crate) mod views;

use crate::scene::{Camera, LightDesc, LightKind, Projection};
use crate::shadows::{LOCAL_SHADOW_LAYERS, PARABOLOID_SCALE, PointShadows};
use glam::{Mat4, Vec2, Vec3, Vec4};

/// The most cascades of the directional light's shadow map (the uniform's array size).
pub(crate) const CASCADES: usize = 4;

#[repr(C)]
#[derive(Clone, Copy, Default, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct LightGpu {
    pub position_range: [f32; 4],
    pub color_kind: [f32; 4],
    pub direction_slot: [f32; 4],
    pub cone: [f32; 4],
    pub source: [f32; 4],
}

/// `struct Frame` in frame.wgsl: only vec4 and mat4 members, so the Rust and
/// WGSL layouts agree without padding.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct FrameUniform {
    pub view_proj: [[f32; 4]; 4],
    pub inv_view_proj: [[f32; 4]; 4],
    pub view_pos: [f32; 4],
    pub light_dir: [f32; 4],
    pub light_color: [f32; 4],
    pub params: [f32; 4],
    pub view_forward: [f32; 4],
    pub cascade_view_proj: [[[f32; 4]; 4]; CASCADES],
    pub cascade_bias: [[f32; 4]; CASCADES],
    /// xyz: the point the cascades are nested round (`shadow_fit.rs`), w
    /// unused.
    pub cascade_anchor: [f32; 4],
    /// The light clusters' screen and depth mapping (`clusters.rs`).
    pub cluster: [f32; 4],
    pub local_view_proj: [[[f32; 4]; 4]; LOCAL_SHADOW_LAYERS],
    /// Fog, the drawn sky's look and the clock (`atmosphere.rs`).
    pub atmosphere: crate::atmosphere::AtmosphereGpu,
    /// The water's caustics: (height, strength, scale, fade), then the
    /// surface's xz rectangle, then the frame's origin in a lake's ripple
    /// tile (a sea: its curvature grid, 1 in the next row's w); then the
    /// shore a sea's surf wets (its level, the band's height, how wet) and
    /// its seabed's xz rectangle (`water.rs`).
    pub caustics: [[f32; 4]; 6],
    /// x: the sun's shadow softness (0: hard PCF), y: 1 when point lights'
    /// shadows are paraboloid hemispheres, z, w: unused.
    pub shadow: [f32; 4],
    /// Stylisation (`stylise.rs`, `Retro3d`): xy: the screen grid vertices
    /// snap to, in cells across and down (0: none), z: affine texturing
    /// (0 perspective-correct, 1 affine), w: depth bits (0: full precision).
    pub stylise: [f32; 4],
    /// `MaterialStyle`: rgb: the linear colour shadowed light moves
    /// towards, w: how far (0: off).
    pub shadow_tint: [f32; 4],
    /// `MaterialStyle`: x: the distance at which outlines are their width
    /// (0: constant), y: the shadow darkness (0: off), z: toon terrain,
    /// w: the near-camera outline width cap as a multiple of its base width.
    pub outline_style: [f32; 4],
    /// `MaterialStyle`: rgb: the outline's colour, w: its width in pixels
    /// (0: none), for the surfaces no material carries it to (the terrain).
    pub style_line: [f32; 4],
    /// The reflection probe of the frame group a draw binds (`probes.rs`):
    /// the box's min corner (w: 1 with a probe), its max corner (w: the
    /// probe's intensity), the capture point (w: the blend distance).
    /// Zero in the frame's own group.
    pub probe: [[f32; 4]; 3],
    /// The camera's right and up in the world (w unused): billboards
    /// (`RenderScene::sprite_facing`) face the camera of the group they
    /// are drawn with, a view's or a probe face's included.
    pub view_right: [f32; 4],
    pub view_up: [f32; 4],
    /// The hemisphere light (`RenderScene::hemisphere`): rgb sky colour,
    /// w intensity over pi over the IBL intensity (the shaders add it to
    /// the irradiance the IBL scale multiplies); rgb ground colour.
    pub hemi_sky: [f32; 4],
    pub hemi_ground: [f32; 4],
    /// `MaterialStyle`'s surface (`MaterialStyle::surface_uniform`): x the
    /// surface (0 none, 1 clay, 2 paper, 3 plastic), y its strength, z its
    /// scale in metres, w unused.
    pub material_surface: [f32; 4],
    /// xyz: where the zero of the frame's coordinates is in the world
    /// (`RenderScene::origin`): the shaders that read a world position for
    /// its look (layer uvs, normal maps, caustics, wind) add it back.
    pub origin: [f32; 4],
    /// The grounded dome the environment is drawn on and reflected from
    /// (`GroundProjection::gpu`; zero: at infinity).
    pub env_dome: [[f32; 4]; 2],
    /// Current and previous drawn foliage winds, packed as seven vec4s each.
    pub foliage_wind: [crate::foliage::FoliageWind; 2],
    /// `MaterialStyle`'s toon model: x the band edges' softness in pixels
    /// (`toon_softness`, 0: hard steps), y how smooth a toon material's
    /// ambient light stays (`toon_ambient`), z flat normals for generated
    /// surfaces without a material, w unused.
    pub toon: [f32; 4],
    /// Screen-space reflections (`ssr.rs`): x 1 when the frame group's
    /// `ssr_tex` holds this camera's reflections (the main camera's; 0 for
    /// views, probe faces and planar reflections).
    pub ssr: [f32; 4],
    /// x: the frames the renderer drew before this one (its frame index as
    /// u32, which counts on while the clock is paused), which a material's
    /// shader parameters compare their stamp with (frame.wgsl
    /// `params_moved`); y: 1 when a view tints clustered instances by level
    /// (`View::lod_debug`); z: 1 in a cube face (probes.rs `face_uniform`),
    /// whose sky under the horizon is the ground's light round the point,
    /// not land far off (sky.wgsl `land_fog`); w: the frames drawn since
    /// the last capture, the dither's turn (common.wgsl `dither_cut`).
    pub drawn: [u32; 4],
    /// The year the seasonal leaves are drawn in (foliage.wgsl
    /// `LeafYear`, `LeafCalendar::gpu`; zero: as modelled).
    pub leaf_year: [[f32; 4]; 2],
    /// The view ray through a pixel ([`view_rays`], frame.wgsl `pixel_ray`).
    pub view_rays: [[f32; 4]; 3],
    /// Main camera's integrated 3D volumetric froxel volume params:
    /// x: max distance (0: inactive), y: slice count, z: 1/width, w: 1/height.
    pub vol_froxel: [f32; 4],
    /// Ocean-connected coastal horizontal proximity mask (64x64 4-bit texels,
    /// `water::shore_wet_mask`), preventing inland depressions below sea level
    /// from picking up coastal surf wetness.
    pub shore_mask: [[u32; 4]; 128],
    /// The material maps' level of detail (frame.wgsl `texture_grad_scale`,
    /// `texture_lod_bias`): x the scale on their sampling gradients, y its
    /// log2, the level bias of the samples that take none; zw unused. 1 and
    /// 0 but in the main camera's own copy under a temporal upscale
    /// (frame_uniform.rs `texture_lod`).
    pub texture_lod: [f32; 4],
    /// The physical sky's air between the eye and the scene (aerial.wgsl,
    /// `aerial::frame_row`): x 0 none, 1 every surface takes it itself, 2 the
    /// air's volume pass takes it for the main camera's opaque surfaces; y
    /// the most samples a surface's own march takes; zw unused.
    pub aerial: [f32; 4],
}

/// The frame uniform's `view_rays` for `view_proj`: the world direction of
/// the view ray through ndc (x, y) is along `[0] * x + [1] * y + [2]`
/// (frame.wgsl `pixel_ray`). A direction `v` reaches the pixel where its
/// clip x and y are x and y times its clip w, and the view-projection's
/// rows give that without its translation: `v` is across both
/// `row 0 - x row 3` and `row 1 - y row 3`. So the ray is exact however
/// far from the frame's zero the camera stands, where the difference of a
/// near and a far point unprojected through the inverse is not. It points
/// in front of a perspective camera and along an orthographic one's view
/// (towards growing depth).
pub(crate) fn view_rays(view_proj: Mat4) -> [[f32; 4]; 3] {
    let row = |i| view_proj.row(i).truncate().as_dvec3();
    let (x, y, depth, w) = (row(0), row(1), row(2), row(3));
    let middle = x.cross(y);
    // In Reverse-Z orthographic projection, clip z decreases along +forward.
    let ahead = if w.length_squared() > 1e-12 {
        w
    } else {
        -depth
    };
    let scale = middle.dot(ahead).signum() / middle.length().max(1e-300);
    [y.cross(w), w.cross(x), middle].map(|d| (d * scale).as_vec3().extend(0.0).to_array())
}

/// The camera's matrices for one frame.
pub(crate) struct CameraFrame {
    pub view: Mat4,
    /// The projection alone (no jitter).
    pub proj: Mat4,
    /// Without jitter: culling, cascades, TAA reprojection.
    pub view_proj: Mat4,
    /// With the TAA jitter (equal to `view_proj` without TAA): rasterization.
    pub jittered_view_proj: Mat4,
    pub forward: Vec3,
    pub orthographic: bool,
}

pub(crate) fn camera_frame(cam: &Camera, aspect: f32, jitter_ndc: Vec2) -> CameraFrame {
    let view = glam::camera::rh::view::look_at_mat4(cam.position, cam.target, cam.up);
    let proj = projection::matrix(&cam.projection, aspect, cam.near, cam.far);
    let orthographic = matches!(cam.projection, Projection::Orthographic { .. });
    let view_proj = proj * view;
    let jittered_view_proj = if jitter_ndc == Vec2::ZERO {
        view_proj
    } else {
        // A clip-space translation: shifts every pixel by the same sub-pixel
        // amount for perspective and orthographic projections alike.
        Mat4::from_translation(jitter_ndc.extend(0.0)) * view_proj
    };
    CameraFrame {
        view,
        proj,
        view_proj,
        jittered_view_proj,
        forward: (cam.target - cam.position).normalize_or(og_core::facing::CAMERA_FORWARD),
        orthographic,
    }
}

impl CameraFrame {
    /// The camera's right and up in the world (`FrameUniform::view_right`,
    /// `view_up`): the view matrix's first two rows.
    pub fn axes(&self) -> ([f32; 4], [f32; 4]) {
        let t = self.view.transpose();
        (
            t.x_axis.truncate().extend(0.0).to_array(),
            t.y_axis.truncate().extend(0.0).to_array(),
        )
    }
}

/// How many frames the jitter cycles over for a scene drawn at `scene`
/// and resolved by TAA to `out`: 8 at one scene pixel per output pixel,
/// and 8 per output pixel a scene pixel covers below that (TAAU: each
/// output pixel is sampled about as often as without upscaling), at most
/// 32 (render scale 0.5).
pub(crate) fn jitter_phases(scene: (u32, u32), out: (u32, u32)) -> u64 {
    let area =
        f64::from(out.0) * f64::from(out.1) / (f64::from(scene.0) * f64::from(scene.1)).max(1.0);
    ((8.0 * area).round() as u64).clamp(8, 32)
}

/// The TAA jitter for frame `index`: Halton(2, 3) over `phases` frames
/// ([`jitter_phases`]), in pixels (-0.5..0.5).
pub(crate) fn halton_jitter(index: u64, phases: u64) -> Vec2 {
    fn halton(mut i: u64, base: u64) -> f32 {
        let (mut f, mut r) = (1.0f32, 0.0f32);
        while i > 0 {
            f /= base as f32;
            r += f * (i % base) as f32;
            i /= base;
        }
        r
    }
    let i = index % phases.max(1) + 1;
    Vec2::new(halton(i, 2) - 0.5, halton(i, 3) - 0.5)
}

/// SMAA T2x's image displacement and area layer, in pixels (y down).
/// Reference SMAA.cpp getJitter/JitteredMatrix, not the opposite-signed
/// sample positions in the HLSL table. MIT, third_party/smaa/LICENSE.txt.
pub(crate) fn smaa_sample(index: u64) -> (Vec2, f32) {
    if index.is_multiple_of(2) {
        (Vec2::splat(-0.25), 1.0)
    } else {
        (Vec2::splat(0.25), 2.0)
    }
}

/// The six planes of a view-projection with depth 0..1 (Gribb and
/// Hartmann), normalized, `n · p + d >= 0` inside.
pub(crate) fn frustum_planes(m: Mat4) -> [Vec4; 6] {
    let (r0, r1, r2, r3) = (m.row(0), m.row(1), m.row(2), m.row(3));
    [r3 + r0, r3 - r0, r3 + r1, r3 - r1, r2, r3 - r2].map(|p| p / p.truncate().length().max(1e-20))
}

/// A convex volume as planes `(n, d)` with `n · p + d >= 0` inside.
#[derive(Clone)]
pub(crate) struct Frustum(pub(crate) Vec<Vec4>);

impl Frustum {
    pub fn from_view_proj(m: Mat4) -> Frustum {
        Frustum(frustum_planes(m).to_vec())
    }

    /// Its planes (inside: `dot(xyz, p) + w >= 0`).
    pub fn planes(&self) -> &[Vec4] {
        &self.0
    }

    /// Whether a sphere touches the volume (conservative).
    #[inline]
    pub fn intersects_sphere(&self, center: Vec3, radius: f32) -> bool {
        self.0
            .iter()
            .all(|p| p.truncate().dot(center) + p.w >= -radius)
    }

    /// Whether a box (min, max corner) touches the volume (conservative:
    /// each plane against the box's corner farthest inside it).
    pub fn intersects_box(&self, lo: Vec3, hi: Vec3) -> bool {
        self.0.iter().all(|p| {
            let n = p.truncate();
            n.dot(Vec3::select(n.cmpge(Vec3::ZERO), hi, lo)) + p.w >= 0.0
        })
    }

    /// The CPU cull's tests: every marked `inside[k]` becomes whether
    /// `spheres[k]` touches the volume; an unmarked one stays false and
    /// its sphere is not read. Each flag is its own sphere's, so the
    /// result is the same on any number of threads. Uses 4-wide SoA SIMD
    /// (`wide::f32x4`) per chunk on SSE2 / NEON / WASM-SIMD128, split across
    /// lanes (og-lanes' `cull` site, [`CULL_GRAIN`] bounds a task) from
    /// [`CULL_LANES_FROM`] bounds.
    pub fn test_spheres(&self, inside: &mut [bool], spheres: &[(Vec3, f32)]) {
        use wide::f32x4;
        let planes = &self.0;
        let test_chunk = |base: usize, chunk: &mut [bool]| {
            let mut i = 0;
            let n = chunk.len();
            while i + 4 <= n {
                let any = chunk[i] | chunk[i + 1] | chunk[i + 2] | chunk[i + 3];
                if !any {
                    i += 4;
                    continue;
                }
                let s0 = spheres[base + i];
                let s1 = spheres[base + i + 1];
                let s2 = spheres[base + i + 2];
                let s3 = spheres[base + i + 3];
                let cx = f32x4::new([s0.0.x, s1.0.x, s2.0.x, s3.0.x]);
                let cy = f32x4::new([s0.0.y, s1.0.y, s2.0.y, s3.0.y]);
                let cz = f32x4::new([s0.0.z, s1.0.z, s2.0.z, s3.0.z]);
                let neg_r = f32x4::new([-s0.1, -s1.1, -s2.1, -s3.1]);
                let mut mask = f32x4::from([
                    if chunk[i] {
                        f32::from_bits(u32::MAX)
                    } else {
                        0.0
                    },
                    if chunk[i + 1] {
                        f32::from_bits(u32::MAX)
                    } else {
                        0.0
                    },
                    if chunk[i + 2] {
                        f32::from_bits(u32::MAX)
                    } else {
                        0.0
                    },
                    if chunk[i + 3] {
                        f32::from_bits(u32::MAX)
                    } else {
                        0.0
                    },
                ]);
                for p in planes {
                    let dist = f32x4::splat(p.x) * cx
                        + f32x4::splat(p.y) * cy
                        + f32x4::splat(p.z) * cz
                        + f32x4::splat(p.w);
                    mask &= dist.simd_ge(neg_r);
                    if mask.to_bitmask() == 0 {
                        break;
                    }
                }
                let bits = mask.to_bitmask();
                chunk[i] = (bits & 1) != 0;
                chunk[i + 1] = (bits & 2) != 0;
                chunk[i + 2] = (bits & 4) != 0;
                chunk[i + 3] = (bits & 8) != 0;
                i += 4;
            }
            while i < n {
                if chunk[i] {
                    let (c, r) = spheres[base + i];
                    chunk[i] = self.intersects_sphere(c, r);
                }
                i += 1;
            }
        };
        if inside.len() >= CULL_LANES_FROM {
            // Split into `CULL_GRAIN`-sized tasks across lanes; each task
            // runs the 4-wide SIMD kernel over its contiguous slice.
            og_lanes::for_each_chunk_indexed(og_lanes::Site::Cull, inside, CULL_GRAIN, test_chunk);
        } else {
            test_chunk(0, inside);
        }
    }
}

/// Bounds a lane task tests in [`Frustum::test_spheres`]: a test is about
/// 5 ns, and with the split this small a pool thread that wakes late
/// still finds work (coarser tasks measured slower at every count,
/// the former test sample
pub(crate) const CULL_GRAIN: usize = 1024;

/// Bounds from which [`Frustum::test_spheres`] splits across the lanes.
/// Waking the pool and joining it costs 50 to 600 µs a call on an idle
/// machine, milliseconds under load, against 5 ns a bound serially: the
/// split lost at every count to 65,536 bounds idle and at every count
/// loaded, and first won at every thread count to eight from 131,072
/// bounds idle (the former test sample
pub(crate) const CULL_LANES_FROM: usize = 131_072;

/// A shadowed local light: its first layer in the local shadow array and
/// one view per layer it renders (six cube faces or two paraboloid
/// hemispheres for a point light, one for a spot). A paraboloid layer's
/// matrix is unused (the projection is not linear); its volume culls.
pub(crate) struct LocalShadow {
    /// Its light's index in the scene's lights, and its record's in the
    /// frame's light records.
    pub light: usize,
    pub record: usize,
    pub layer: usize,
    pub position: Vec3,
    pub range: f32,
    pub paraboloid: bool,
    pub faces: Vec<(Mat4, Frustum)>,
}

const CUBE_FACES: [(Vec3, Vec3); 6] = [
    (Vec3::X, Vec3::NEG_Y),
    (Vec3::NEG_X, Vec3::NEG_Y),
    (Vec3::Y, Vec3::Z),
    (Vec3::NEG_Y, Vec3::NEG_Z),
    (Vec3::Z, Vec3::NEG_Y),
    (Vec3::NEG_Z, Vec3::NEG_Y),
];

/// What one paraboloid hemisphere sees: the light's box of `range` cut by
/// the plane through the light across `axis` (-y: below, +y: above), less
/// the margin past 90° the map holds.
fn hemisphere(position: Vec3, range: f32, axis: Vec3) -> Frustum {
    let margin = range * 0.1;
    let mut planes = vec![axis.extend(-axis.dot(position) + margin)];
    for n in [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z, -axis] {
        planes.push(n.extend(-n.dot(position) + range));
    }
    Frustum(planes)
}

/// The most shadowed lights a frame draws screen-space contact shadows for
/// (contact.wgsl `cs_contact`): one each in the AO texture's g, b and a.
pub(crate) const CONTACT_LIGHTS: usize = 3;
/// The sun's row of the contact pass, after the local lights' (its mask in
/// the contact layer's r, screen_ao.wgsl `sun_contact`), and the rows the
/// pass holds with it.
pub(crate) const SUN_CONTACT: usize = CONTACT_LIGHTS;
pub(crate) const CONTACT_ROWS: usize = CONTACT_LIGHTS + 1;

/// The shadowed point and spot lights whose contact shadows a frame draws:
/// the [`CONTACT_LIGHTS`] most important at `eye` (radiance at the camera,
/// as the shadows are kept; ties in scene order). A rect light keeps its
/// map alone (its shadow is `rect_shadow`, not `local_shadow`).
pub(crate) fn contact_lights<'a>(
    shadows: &'a [LocalShadow],
    lights: &[LightDesc],
    eye: Vec3,
) -> Vec<&'a LocalShadow> {
    let mut picked: Vec<&LocalShadow> = shadows
        .iter()
        .filter(|s| !matches!(lights[s.light].kind, LightKind::Rect { .. }))
        .collect();
    let score = |s: &LocalShadow| crate::clusters::importance(&lights[s.light], eye);
    og_core::sort::sort_by(&mut picked, |a, b| {
        score(b).total_cmp(&score(a)).then(a.light.cmp(&b.light))
    });
    picked.truncate(CONTACT_LIGHTS);
    picked
}

/// The near plane of a local light's shadow views.
fn local_near(range: f32) -> f32 {
    (range * 0.01).max(0.02)
}

/// The local shadows a frame draws: at most `max_shadowed` lights,
/// point lights' shadows stored as `point` says (cube or paraboloid).
#[derive(Clone, Copy, Debug)]
pub(crate) struct LocalShadowBudget {
    pub max_shadowed: usize,
    /// Rect lights' shadows ([`crate::RenderQuality::rect_shadows`]):
    /// false leaves every rect light unshadowed.
    pub rect_shadows: bool,
    pub point: PointShadows,
    pub shadow_size: u32,
}

/// A secondary view's light records, for `view_kept` (its own selection,
/// scene indices): a light the main view kept takes the main record
/// (`main_kept`, `main_records`), with its shadow, cookie and far reach; a
/// light only the view sees is unshadowed and without its cookie, as the
/// frame's shadow and cookie layers are the main view's.
pub(crate) fn view_records(
    scene: &crate::RenderScene,
    main_kept: &[usize],
    main_records: &[LightGpu],
    view_kept: &[usize],
    eye: Vec3,
    skip_rects: bool,
) -> Vec<LightGpu> {
    let lights = &scene.lighting.lights;
    let far = crate::static_far::far_lights(scene, skip_rects);
    let unshadowed = LocalShadowBudget {
        max_shadowed: 0,
        rect_shadows: false,
        point: PointShadows::Cube,
        shadow_size: 1,
    };
    view_kept
        .iter()
        .map(|&i| match main_kept.iter().position(|&m| m == i) {
            Some(k) if k < main_records.len() => main_records[k],
            _ => {
                let mut record = local_lights(lights, &[i], eye, unshadowed).0[0];
                if far.binary_search(&i).is_ok() {
                    record.source[1] = scene.lighting.static_reach;
                }
                record
            }
        })
        .collect()
}

/// The records of the lights drawn (`kept`: scene indices, from the cluster
/// build) and their shadow views. Of the kept lights with `cast_shadows`,
/// the `max_shadowed` most important at `eye` (radiance at the camera, as
/// the clusters drop lights; ties in scene order) get layers, handed out in
/// scene order; the rest are counted in the third answer.
pub(crate) fn local_lights(
    lights: &[LightDesc],
    kept: &[usize],
    eye: Vec3,
    budget: LocalShadowBudget,
) -> (Vec<LightGpu>, Vec<LocalShadow>, u32) {
    let shadowed: Vec<usize> = (0..kept.len())
        .filter(|&k| {
            let l = &lights[kept[k]];
            l.cast_shadows && (budget.rect_shadows || !matches!(l.kind, LightKind::Rect { .. }))
        })
        .collect();
    let mut chosen = vec![false; kept.len()];
    if shadowed.len() > budget.max_shadowed {
        let score = |k: usize| crate::clusters::importance(&lights[kept[k]], eye);
        let mut by_score = shadowed.clone();
        og_core::sort::sort_by(&mut by_score, |&a, &b| {
            score(b).total_cmp(&score(a)).then(a.cmp(&b))
        });
        for &k in &by_score[..budget.max_shadowed] {
            chosen[k] = true;
        }
    } else {
        for &k in &shadowed {
            chosen[k] = true;
        }
    }
    let dropped = shadowed.len().saturating_sub(budget.max_shadowed) as u32;
    let paraboloid = budget.point == PointShadows::Paraboloid;
    let shadow_size = budget.shadow_size;
    let mut gpu = Vec::with_capacity(kept.len());
    let mut shadows: Vec<LocalShadow> = Vec::new();
    let mut next_layer = 0usize;
    for (k, light) in kept.iter().map(|&i| &lights[i]).enumerate() {
        let range = light.range.max(1e-3);
        let radiance = light.color * light.intensity;
        let mut slot = -1.0;
        let mut point_paraboloid = false;
        // tan of half the view's field: a texel at its centre spans
        // 2 tan / size radians (1 for a cube face).
        let mut half_tan = 1.0f32;
        if chosen[k] {
            slot = next_layer as f32;
            let near = local_near(range);
            let faces: Vec<(Mat4, Frustum)> = match light.kind {
                LightKind::Point if paraboloid => {
                    point_paraboloid = true;
                    [Vec3::NEG_Y, Vec3::Y]
                        .into_iter()
                        .map(|axis| (Mat4::IDENTITY, hemisphere(light.position, range, axis)))
                        .collect()
                }
                LightKind::Point => {
                    let proj = glam::camera::rh::proj::directx::perspective(
                        std::f32::consts::FRAC_PI_2,
                        1.0,
                        near,
                        range,
                    );
                    CUBE_FACES
                        .iter()
                        .map(|&(dir, up)| {
                            let view = glam::camera::rh::view::look_at_mat4(
                                light.position,
                                light.position + dir,
                                up,
                            );
                            let vp = proj * view;
                            (vp, Frustum::from_view_proj(vp))
                        })
                        .collect()
                }
                LightKind::Spot {
                    direction,
                    angle_degrees,
                    ..
                } => {
                    let dir = direction.normalize_or(Vec3::NEG_Y);
                    let up = if dir.y.abs() > 0.99 { Vec3::Z } else { Vec3::Y };
                    let fov = (angle_degrees.clamp(0.1, 89.0) * 2.0 + 4.0).min(176.0);
                    half_tan = (0.5 * fov).to_radians().tan();
                    let proj = glam::camera::rh::proj::directx::perspective(
                        fov.to_radians(),
                        1.0,
                        near,
                        range,
                    );
                    let view = glam::camera::rh::view::look_at_mat4(
                        light.position,
                        light.position + dir,
                        up,
                    );
                    let vp = proj * view;
                    vec![(vp, Frustum::from_view_proj(vp))]
                }
                LightKind::Rect {
                    half_width,
                    half_height,
                    two_sided,
                } => {
                    // From the centre along the normal (and its back when
                    // two-sided), a RECT_SHADOW_FOV view (area.rs).
                    let normal = -half_width.cross(half_height).normalize_or(Vec3::NEG_Y);
                    let up = half_height.normalize_or(Vec3::Y);
                    let proj = glam::camera::rh::proj::directx::perspective(
                        crate::area::RECT_SHADOW_FOV.to_radians(),
                        1.0,
                        near,
                        range,
                    );
                    let sides: &[f32] = if two_sided { &[1.0, -1.0] } else { &[1.0] };
                    sides
                        .iter()
                        .map(|&side| {
                            let view = glam::camera::rh::view::look_at_mat4(
                                light.position,
                                light.position + normal * side,
                                up,
                            );
                            let vp = proj * view;
                            (vp, Frustum::from_view_proj(vp))
                        })
                        .collect()
                }
            };
            shadows.push(LocalShadow {
                light: kept[k],
                record: k,
                layer: next_layer,
                position: light.position,
                range,
                paraboloid: point_paraboloid,
                faces,
            });
            next_layer += shadows.last().map_or(0, |s| s.faces.len());
        }
        if let LightKind::Rect {
            half_width,
            half_height,
            two_sided,
        } = light.kind
        {
            gpu.push(crate::area::rect_record(
                light.position,
                range,
                radiance,
                half_width,
                half_height,
                two_sided,
                slot,
            ));
            continue;
        }
        let (kind, direction, cone) = match light.kind {
            LightKind::Rect { .. } => unreachable!("recorded above"),
            LightKind::Point => (0.0, Vec3::NEG_Y, [-1.0, 1.0]),
            LightKind::Spot {
                direction,
                angle_degrees,
                penumbra,
            } => {
                let (cos_outer, cos_inner) =
                    og_render_data::light::spot_cone(angle_degrees, penumbra);
                (
                    1.0,
                    direction.normalize_or(Vec3::NEG_Y),
                    [cos_outer, 1.0 / (cos_inner - cos_outer).max(1e-4)],
                )
            }
        };
        // Per metre of distance, in texels of the map (a view's texel spans
        // 2 tan(fov / 2) / size radians at its centre: 2 / size for a 90°
        // cube face, 3.1 / size for a 55° spot's 114° view; a paraboloid's
        // 4 / (scale × size), about 2.2 times a cube face's): the normal
        // offset at a grazing light, a quarter of a texel (lighting.wgsl
        // scales it down to a quarter of that facing the light), and the
        // depth bias, a tenth of a texel, as a fraction of the distance. A
        // local map stores its closed casters' far side, so a lit surface
        // never compares against itself and needs almost no bias; what bias
        // there is lifts the shadow off a caster's base, where the far side
        // meets the floor: a texel of normal offset and half a texel of
        // depth left the floor 1 to 4 cm beside a box 26 % lit under a
        // paraboloid's tent (5 % under a cube face's), these 3 % and 0.2 %
        // (a CPU model of local_shadows_touch_their_casters' scene).
        let texel = if point_paraboloid {
            4.0 / (PARABOLOID_SCALE * shadow_size as f32)
        } else {
            2.0 * half_tan / shadow_size as f32
        };
        let (normal_offset, depth_bias) = (0.25 * texel, 0.1 * texel);
        gpu.push(LightGpu {
            position_range: light.position.extend(range).to_array(),
            color_kind: radiance.extend(kind).to_array(),
            direction_slot: direction.extend(slot).to_array(),
            cone: [cone[0], cone[1], normal_offset, depth_bias],
            source: [light.radius.max(0.0), 0.0, 0.0, 0.0],
        });
    }
    (gpu, shadows, dropped)
}
