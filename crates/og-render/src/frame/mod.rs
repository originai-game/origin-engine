//! Per-frame math: camera matrices (with the TAA jitter), the local
//! lights' shadow views, frustum culling,
//! and the frame uniform the lit shaders read (`shaders/frame.wgsl`).

pub(crate) mod auto_quality;
pub(crate) mod fx;
mod group;
pub(crate) use group::FrameGroupParts;
pub(crate) mod origin;
pub(crate) mod projection;
pub(crate) mod quality;
pub(crate) mod timing;
pub(crate) mod views;

use crate::scene::{Camera, LightDesc, LightKind, Projection};
use glam::{Mat4, Vec2, Vec3, Vec4};

/// The most cascades of the directional light's shadow map (the uniform's array size).
pub(crate) const CASCADES: usize = 4;

/// How many shores the frame wets ([`FrameUniform::shores`]).
pub(crate) const SHORES: usize = 4;

/// How many reaches of the rivers the frame wets the banks of
/// ([`FrameUniform::river_shores`]).
pub(crate) const RIVER_SHORES: usize = 16;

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
    /// The sun's far static view past the cascades (`shadow_fit.rs`
    /// `fit_far`; shadow_sun.wgsl `far_shadow`).
    pub far_view_proj: [[f32; 4]; 4],
    /// x: its texel in metres, y: in its normalized depth, z: its square's
    /// side in the atlas's uv (0: none), w: its layer.
    pub far_shadow: [f32; 4],
    /// The light clusters' screen and depth mapping (`clusters.rs`).
    pub cluster: [f32; 4],
    /// Fog, the drawn sky's look and the clock (`atmosphere.rs`).
    pub atmosphere: crate::atmosphere::AtmosphereGpu,
    /// The water's caustics: (height, strength, scale, fade), then the
    /// surface's xz rectangle, then the frame's origin in a lake's ripple
    /// tile (a sea: its curvature grid, 1 in the next row's w)
    /// (`water::caustics`).
    pub caustics: [[f32; 4]; 4],
    /// The shores the water wets (`water::shores`, weather_surface.wgsl
    /// `shore_wetness`): two rows each, for the bodies nearest the eye.
    pub shores: [[f32; 4]; 2 * SHORES],
    /// Recent sea impacts: centre in frame coordinates and drying radius.
    pub wet_faces: [[f32; 4]; 8],
    /// The rivers' banks the water wets (`water::river_shores`,
    /// weather_surface.wgsl `shore_wetness`): three rows each, for the
    /// reaches nearest the eye.
    pub river_shores: [[f32; 4]; 3 * RIVER_SHORES],
    /// x: the tangent of the sun's angular radius (0: a point),
    /// y: the tangent of the half angle of the cone a cover scattered its
    /// light into, z: how much of its shadow that light fills, w: 1 + the
    /// drawn frame of 16 under TAA (0: not temporal).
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
    /// x: 1 when a halftone prints where the sun does not reach
    /// (`Stylise::prints_shadow`), w: `MaterialStyle`'s outline's width in pixels (0: none), for the
    /// surfaces no material carries it to (the terrain).
    pub style_line: [f32; 4],
    /// The camera's right and up in the world: billboards
    /// (`RenderScene::sprite_facing`) face the camera of the group they
    /// are drawn with, a view's or a probe face's included. The right's w:
    /// 1 + the view's table of decal clusters (`clusters::DecalBins`: the
    /// main camera's 0, then the planar reflections'; 0: it has none).
    pub view_right: [f32; 4],
    pub view_up: [f32; 4],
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
    /// surfaces without a material, w how softly the bands run into each
    /// other (`toon_blend`).
    pub toon: [f32; 4],
    /// Screen-space reflections (`ssr.rs`): x 1 when the frame group's
    /// `ssr_tex` holds this camera's reflections (the main camera's; 0 for
    /// views, probe faces and planar reflections).
    pub ssr: [f32; 4],
    /// x: the frames the renderer drew before this one (its frame index as
    /// u32, which counts on while the clock is paused), which a material's
    /// shader parameters compare their stamp with (frame.wgsl
    /// `params_moved`); y: 1 when a view tints clustered instances by level
    /// (`View::lod_debug`), 2 for live sky capture; z: 2 in a planar reflection, 1 in a cube face (probes.rs `face_uniform`),
    /// whose sky under the horizon is the ground's light round the point,
    /// not land far off (sky.wgsl `land_fog`); w: the frames drawn since
    /// the last capture, the dither's turn (common.wgsl `dither_cut`).
    pub drawn: [u32; 4],
    pub sightlines: [[f32; 4]; 3],
    /// The year the seasonal leaves are drawn in (foliage_season.wgsl
    /// `LeafYear`, `LeafCalendar::gpu`; zero: as modelled).
    pub leaf_year: [[f32; 4]; 2],
    /// The view ray through a pixel ([`view_rays`], frame.wgsl `pixel_ray`).
    pub view_rays: [[f32; 4]; 3],
    /// Main camera's integrated 3D volumetric froxel volume params:
    /// x: max distance (0: inactive), y: slice count, z: 1/width, w: 1/height.
    pub vol_froxel: [f32; 4],
    /// The seabed sea's beaches over its seabed (64 × 64 16-bit texels,
    /// `water::shore_mask`): the square root of the slope the swash runs up
    /// at each (none inland of the sea-connected water: basins below sea
    /// level stay dry), then how much of the swash rises there (all of it on
    /// the beach, fading seaward).
    pub shore_mask: [[u32; 4]; 512],
    /// Its shore trains (`water::shore_trains`): x their wavenumber
    /// (rad/m), y amplitude (m), z phase now (rad).
    pub shore_trains: [f32; 4],
    /// The material maps' level of detail (frame.wgsl `texture_grad_scale`,
    /// `texture_lod_bias`): x the scale on their sampling gradients, y its
    /// log2, z the colour sample count, w 1 where height maps shift the maps
    /// (the main camera's, above the lowest `RenderQuality::terrain`). xy are 1 and
    /// 0 but in the main camera's own copy under a temporal upscale
    /// (frame_uniform.rs `texture_lod`).
    pub texture_lod: [f32; 4],
    /// The physical sky's air between the eye and the scene (aerial.wgsl,
    /// `aerial::frame_row`): x 0 none, 1 every surface takes it itself, 2 the
    /// air's volume pass takes it for the main camera's opaque surfaces; y
    /// the most samples a surface's own march takes; zw unused.
    pub aerial: [f32; 4],
    /// The main camera's froxel light grid (`froxel_light.rs`,
    /// froxel_light.wgsl): x its reach in view depth (0: none this frame),
    /// z 1/width, w 1/height. y, every view's own: how much of the sky a roof
    /// hides from its eye, 0 as the renderer writes it, the GPU's where the
    /// view has the sky's air (`media/roof.rs`).
    pub vol_light: [f32; 4],
    /// The exposure the view's HDR target is written in (frame.wgsl
    /// `exposed`): x the scale, y its inverse, z the inverse of the frame
    /// before's, w what an effect of no exposure weight is scaled by
    /// (frame.wgsl `unmetered`, `metered_light`). [`UNEXPOSED`] as the renderer writes it; the main
    /// camera's own copy takes the frame's from the GPU
    /// (`post::pre_exposure`), which alone knows the adapted exposure.
    pub exposure: [f32; 4],
    /// The puffs' optical depth towards the sun (particles/puff_depth.rs
    /// `Fit::rows`, frame.wgsl `puff_depth`; zero: none cast this frame).
    pub puffs: [[f32; 4]; 4],
    /// The map along the wind (`SceneAtmosphere::lee`): its view projection,
    /// then x: its layer plus one (0: no map), y: how much of the dust walls
    /// keep out they do keep out, z: its depth over half its square's side,
    /// w: the depth bias.
    pub lee: [[f32; 4]; 5],
    /// rgb: `SceneAtmosphere::window_light`, w: `SceneLighting::light_cutoff`
    /// in the main camera's own copy, 0 in the views that keep their radiance
    /// as it is.
    pub window_light: [f32; 4],
}

/// [`FrameUniform::exposure`] of a view that keeps its radiance as it is.
pub(crate) const UNEXPOSED: [f32; 4] = [1.0; 4];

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
/// still finds work (coarser tasks measured slower at every count).
pub(crate) const CULL_GRAIN: usize = 1024;

/// Bounds from which [`Frustum::test_spheres`] splits across the lanes.
/// Waking the pool and joining it costs 50 to 600 µs a call on an idle
/// machine, milliseconds under load, against 5 ns a bound serially: the
/// split lost at every count to 65,536 bounds idle and at every count
/// loaded, and first won at every thread count to eight from 131,072
/// bounds idle.
pub(crate) const CULL_LANES_FROM: usize = 131_072;

/// A shadowed local light and its views (six cube faces for a point light,
/// and a close view after them for a far one: [`close_view`];
/// one for a spot, one a side for a rect light), listed in the frame's
/// shadow views (clusters.rs `shadow_tile`, `Shadows::tiles`) in the order
/// of the lights, from its record's `direction_slot.w`.
pub(crate) struct LocalShadow {
    /// Its light's index in the scene's lights, and its record's in the
    /// frame's light records.
    pub light: usize,
    pub record: usize,
    pub position: Vec3,
    pub range: f32,
    pub faces: Vec<LocalView>,
}

/// One view of a shadowed local light: its view and projection, what it
/// sees, the angle a texel of its tile spans at its centre (metres per
/// metre from the light), and its tile in the shadow atlas (shadow_atlas.rs;
/// `None`: not drawn this frame, a cube face the camera cannot see).
pub(crate) struct LocalView {
    pub view_proj: Mat4,
    pub frustum: Frustum,
    pub lens: f32,
    pub near: f32,
    pub far: f32,
    pub slot: Option<usize>,
}

/// Whether what a light at `position` sees through `view_proj` out to
/// `range` can touch `seen` (the camera's frustum): false when its apex and
/// its far square lie outside one of the camera's planes.
fn view_seen(view_proj: Mat4, seen: &Frustum) -> bool {
    let inv = view_proj.inverse();
    let mut corners = [Vec3::ZERO; 8];
    for (k, c) in corners.iter_mut().enumerate() {
        let ndc = Vec3::new(
            if k & 1 == 0 { -1.0 } else { 1.0 },
            if k & 2 == 0 { -1.0 } else { 1.0 },
            if k & 4 == 0 { 0.0 } else { 1.0 },
        );
        *c = inv.project_point3(ndc);
    }
    !seen
        .planes()
        .iter()
        .any(|p| corners.iter().all(|c| p.truncate().dot(*c) + p.w < 0.0))
}

/// How far round the camera a far point light's close view reaches (m), and
/// the cell its aim is held to, so that it stays put as the camera moves.
const CLOSE_REACH: f32 = 32.0;
const CLOSE_CELL: f32 = 8.0;
/// How far from the camera a point light has a close view (m): there its cube
/// face's texel, 25 cm wide in a tile of 512, lets light in under a ceiling.
pub(crate) const CLOSE_FROM: f32 = 64.0;

/// Where a point light at `position` aims its close view for a camera at
/// `eye`, and how wide it opens (degrees); `None` for a light near enough, or
/// one that does not reach the camera.
fn close_view(position: Vec3, range: f32, eye: Vec3) -> Option<(Vec3, f32)> {
    let to = ((eye / CLOSE_CELL).floor() + 0.5) * CLOSE_CELL - position;
    let far = to.length();
    (far > CLOSE_FROM && far < range + CLOSE_REACH)
        .then(|| (to / far, 2.0 * (CLOSE_REACH / far).atan().to_degrees()))
}

const CUBE_FACES: [(Vec3, Vec3); 6] = [
    (Vec3::X, Vec3::NEG_Y),
    (Vec3::NEG_X, Vec3::NEG_Y),
    (Vec3::Y, Vec3::Z),
    (Vec3::NEG_Y, Vec3::NEG_Z),
    (Vec3::Z, Vec3::NEG_Y),
    (Vec3::NEG_Z, Vec3::NEG_Y),
];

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

/// The local shadows a frame draws: at most `max_shadowed` lights, in
/// tiles of `tile_side` texels, a point light's faces only where `seen`
/// (the camera's frustum) can see them.
#[derive(Clone, Copy)]
pub(crate) struct LocalShadowBudget<'a> {
    pub max_shadowed: usize,
    pub tile_side: u32,
    pub seen: Option<&'a Frustum>,
}

/// The records of `lights` without their shadows and cookies.
pub(crate) fn unshadowed(lights: &[LightDesc]) -> Vec<LightGpu> {
    let budget = LocalShadowBudget {
        max_shadowed: 0,
        tile_side: 1,
        seen: None,
    };
    let all: Vec<usize> = (0..lights.len()).collect();
    local_lights(lights, &all, Vec3::ZERO, budget).0
}

/// A secondary view's light records, for `view_kept` (its own selection,
/// scene indices): a light the main view kept takes the main record
/// (`main_kept`, `main_records`), with its shadow and cookie; a
/// light only the view sees is unshadowed and without its cookie, as the
/// frame's shadow and cookie layers are the main view's.
pub(crate) fn view_records(
    scene: &crate::RenderScene,
    main_kept: &[usize],
    main_records: &[LightGpu],
    view_kept: &[usize],
) -> Vec<LightGpu> {
    let lights = &scene.lighting.lights;
    view_kept
        .iter()
        .map(|&i| match main_kept.iter().position(|&m| m == i) {
            Some(k) if k < main_records.len() => main_records[k],
            _ => unshadowed(&lights[i..=i])[0],
        })
        .collect()
}

/// The records of the lights drawn (`kept`: scene indices, from the cluster
/// build) and their shadow views. Of the kept lights with `cast_shadows`,
/// the `max_shadowed` most important at `eye` (radiance at the camera, as
/// the clusters drop lights; ties in scene order) get views, listed and
/// given tiles in scene order (a cube face the camera cannot see listed
/// with none); the rest are counted in the third answer.
pub(crate) fn local_lights(
    lights: &[LightDesc],
    kept: &[usize],
    eye: Vec3,
    budget: LocalShadowBudget<'_>,
) -> (Vec<LightGpu>, Vec<LocalShadow>, u32) {
    let shadowed: Vec<usize> = (0..kept.len())
        .filter(|&k| lights[kept[k]].cast_shadows)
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
    let mut gpu = Vec::with_capacity(kept.len());
    let mut shadows: Vec<LocalShadow> = Vec::new();
    let (mut next_tile, mut next_slot) = (0usize, 0usize);
    for (k, light) in kept.iter().map(|&i| &lights[i]).enumerate() {
        let range = light.range.max(1e-3);
        let radiance = light.color * light.intensity;
        let mut slot = -1.0;
        let close = (chosen[k] && matches!(light.kind, LightKind::Point))
            .then(|| close_view(light.position, range, eye))
            .flatten();
        if chosen[k] {
            slot = next_tile as f32;
            let near = local_near(range);
            // A view of `fov` degrees along `dir` (its up `up`), and the
            // angle a texel spans at its centre (2 tan(fov / 2) / side).
            let view = |dir: Vec3, up: Vec3, fov: f32| {
                let proj = glam::camera::rh::proj::directx::perspective(
                    fov.to_radians(),
                    1.0,
                    near,
                    range,
                );
                let look =
                    glam::camera::rh::view::look_at_mat4(light.position, light.position + dir, up);
                let view_proj = proj * look;
                LocalView {
                    view_proj,
                    frustum: Frustum::from_view_proj(view_proj),
                    lens: 2.0 * (0.5 * fov).to_radians().tan() / budget.tile_side.max(1) as f32,
                    near,
                    far: range,
                    slot: None,
                }
            };
            let mut faces: Vec<LocalView> = match light.kind {
                LightKind::Point => CUBE_FACES
                    .iter()
                    .map(|&(dir, up)| view(dir, up, 90.0))
                    .chain(close.map(|(dir, fov)| {
                        let up = if dir.y.abs() > 0.99 { Vec3::Z } else { Vec3::Y };
                        view(dir, up, fov)
                    }))
                    .collect(),
                LightKind::Spot {
                    direction,
                    angle_degrees,
                    ..
                } => {
                    let dir = direction.normalize_or(Vec3::NEG_Y);
                    let up = if dir.y.abs() > 0.99 { Vec3::Z } else { Vec3::Y };
                    let fov = (angle_degrees.clamp(0.1, 89.0) * 2.0 + 4.0).min(176.0);
                    vec![view(dir, up, fov)]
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
                    let sides: &[f32] = if two_sided { &[1.0, -1.0] } else { &[1.0] };
                    sides
                        .iter()
                        .map(|&side| view(normal * side, up, crate::area::RECT_SHADOW_FOV))
                        .collect()
                }
            };
            // A point light's faces the camera cannot see are not drawn.
            let point = matches!(light.kind, LightKind::Point);
            for face in &mut faces {
                if !point
                    || budget
                        .seen
                        .is_none_or(|seen| view_seen(face.view_proj, seen))
                {
                    face.slot = Some(next_slot);
                    next_slot += 1;
                }
            }
            shadows.push(LocalShadow {
                light: kept[k],
                record: k,
                position: light.position,
                range,
                faces,
            });
            next_tile += shadows.last().map_or(0, |s| s.faces.len());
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
        gpu.push(LightGpu {
            position_range: light.position.extend(range).to_array(),
            color_kind: radiance.extend(kind).to_array(),
            direction_slot: direction.extend(slot).to_array(),
            cone: [
                cone[0],
                cone[1],
                0.0,
                1.0 - light.exposure_weight.clamp(0.0, 1.0),
            ],
            source: [
                light.radius.max(0.0),
                0.0,
                f32::from(light.sheltered),
                f32::from(close.is_some()),
            ],
        });
    }
    (gpu, shadows, dropped)
}
