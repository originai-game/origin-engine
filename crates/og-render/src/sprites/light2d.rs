//! The 2D light map: ambient plus every [`Light2d`], shadowed by
//! [`Occluder2d`]s with soft penumbrae (`shaders/light2d.wgsl`). Lit sprite
//! layers multiply their colour with it in the sprite shader.
//!
//! Shadows: each shadow-casting light has a row of a polar shadow map
//! (`shaders/light2d_shadow.wgsl`, [`Lighting2d::shadow_angles`] texels
//! wide), traced once a frame against the edges of the occluders on its
//! layers that reach its radius ([`shadow_edges`]): rectangles and
//! polygons alike, concave ones too, at a cost per light-map pixel that
//! does not grow with the occluders. A pixel inside the first occluder a
//! ray meets is not shadowed by it.
//!
//! Light layers: each different light mask of the frame's lit receivers
//! ([`crate::RenderScene::sprite_light_masks`], the sprite meshes' and
//! tile layers' `light_mask`; at most [`MAX_LIGHT_MASKS_2D`]) has a strip
//! of its own, side by side in one
//! target, lit by the lights whose `layers` share a bit with it; a
//! receiver samples its strip ([`LightSlots`]). Mask 1 (layer 0, every
//! receiver without a mask) is always strip 0, so a frame without masks
//! draws one strip, as before there were any.
//!
//! Budget ([`select`]): a frame draws the lights whose radius reaches a
//! camera that takes the light map (the main one and every view), and the
//! occluders that reach one of their shadows; past [`MAX_LIGHTS_2D`] and
//! [`MAX_OCCLUDERS_2D`] it keeps those that light the screen most (ties by
//! submission order), counts the rest in `FrameStats` and warns once.

use crate::HDR_FORMAT;
use crate::deferred::{AsModule, Deferred};
use crate::effects::{
    Light2d, Light2dKind, MAX_LIGHT_MASKS_2D, MAX_LIGHTS_2D, MAX_OCCLUDERS_2D, Occluder2d,
};
use crate::frame::Frustum;
use glam::{Mat4, Vec2, Vec3};
use std::cell::Cell;

pub(crate) const LIGHT2D_WGSL: &str = wgsl_library!("light2d.wgsl");
pub(crate) const LIGHT2D_SHADOW_WGSL: &str = wgsl_library!("light2d_shadow.wgsl");

/// The most occluder edges one frame's shadow rows trace, over all lights
/// (an edge reaching two lights counts twice); further ones are dropped.
pub(crate) const MAX_SHADOW_EDGES_2D: usize = 16384;
const SHADOW_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rg32Float;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Lights2dUniform {
    view_proj: [[f32; 4]; 4],
    /// x: the shadow map's angles.
    info: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
struct ShadowUniform {
    /// x: angles, y: rows.
    info: [u32; 4],
    /// Per row: the light's centre, radius and the distance to its nearest
    /// edge.
    rows: [[f32; 4]; MAX_LIGHTS_2D],
    /// Per row: its first edge and how many.
    ranges: [[u32; 4]; MAX_LIGHTS_2D],
}

/// One occluder edge a row traces: its ends, and its occluder (`id.x`).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct ShadowEdge {
    ab: [f32; 4],
    id: [u32; 4],
}

/// What the frame's shadow rows trace: the edges, each light's row (-1
/// for a light that casts none) and each row's light (centre, radius, the
/// distance to its nearest edge: no blocker is nearer, so it bounds the
/// soft shadow's blocker search) and edge range.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct ShadowEdges {
    pub edges: Vec<ShadowEdge>,
    pub row_of: Vec<i32>,
    pub rows: Vec<([f32; 4], [u32; 4])>,
}

/// Whether `p` is inside the closed polygon `poly` (even-odd).
fn contains(poly: &[Vec2], p: Vec2) -> bool {
    let mut inside = false;
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
        if (a.y > p.y) != (b.y > p.y) && p.x < a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x) {
            inside = !inside;
        }
    }
    inside
}

/// The distance from `p` to the segment ab.
fn to_segment(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    og_core::math::closest_on_segment(p, a, b).distance(p)
}

/// Each shadow-casting light's row and edges: the edges of the occluders
/// on its layers that come within its radius, without an occluder that
/// holds it (as before polar maps, it lights out of a box it sits in).
pub(crate) fn shadow_edges(lights: &[Light2d], occluders: &[Occluder2d]) -> ShadowEdges {
    let outlines: Vec<Vec<Vec2>> = occluders.iter().map(Occluder2d::outline).collect();
    let mut out = ShadowEdges::default();
    for l in lights {
        if !l.cast_shadows || l.kind == Light2dKind::Global {
            out.row_of.push(-1);
            continue;
        }
        let start = out.edges.len() as u32;
        let radius = l.radius.max(1e-3);
        let mut near = f32::MAX;
        for (id, (o, outline)) in occluders.iter().zip(&outlines).enumerate() {
            if o.layers & l.layers == 0 || contains(outline, l.position) {
                continue;
            }
            // All of an outline that reaches the radius, or none of it: a ray
            // that enters through an edge in range may leave through one
            // past it, and without that edge the occluder's inside reads as
            // its shadow (light2d_shadow.wgsl's exit).
            let edge = |i: usize| (outline[i], outline[(i + 1) % outline.len()]);
            let reaches = (0..outline.len()).any(|i| {
                let (a, b) = edge(i);
                to_segment(l.position, a, b) < radius
            });
            if !reaches || out.edges.len() + outline.len() > MAX_SHADOW_EDGES_2D {
                continue;
            }
            for i in 0..outline.len() {
                let (a, b) = edge(i);
                near = near.min(to_segment(l.position, a, b));
                out.edges.push(ShadowEdge {
                    ab: [a.x, a.y, b.x, b.y],
                    id: [id as u32, 0, 0, 0],
                });
            }
        }
        out.row_of.push(out.rows.len() as i32);
        out.rows.push((
            [l.position.x, l.position.y, radius, near],
            [start, out.edges.len() as u32 - start, 0, 0],
        ));
    }
    out
}

/// The 2D lights and occluders a frame draws ([`select`]), in submission
/// order, and how many in view the budget left out.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Selected2d {
    pub lights: Vec<Light2d>,
    pub occluders: Vec<Occluder2d>,
    pub lights_dropped: u32,
    pub occluders_dropped: u32,
}

/// What [`Light2dRenderer::write`] drew: the lights and occluders, and
/// those in view past the budget.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Written2d {
    pub lights: u32,
    pub occluders: u32,
    pub lights_dropped: u32,
    pub occluders_dropped: u32,
}

/// A light's radius as drawn.
fn reach(l: &Light2d) -> f32 {
    l.radius.max(1e-3)
}

/// How much of the screen a light lights, at its brightest over `cameras`
/// (clip from world): its brightest channel times the square of its
/// radius on screen (in NDC, at most the screen's). A global light lights
/// all of it. Not finite: 0.
fn screen_weight(l: &Light2d, cameras: &[Mat4]) -> f32 {
    let bright = (l.color * l.intensity).max_element().max(0.0);
    let area = if l.kind == Light2dKind::Global {
        4.0
    } else {
        let r = reach(l);
        let p = l.position.extend(0.0);
        cameras
            .iter()
            .map(|m| {
                let ndc = |q: Vec3| {
                    let c = *m * q.extend(1.0);
                    (c.w > 1e-6).then(|| c.truncate().truncate() / c.w)
                };
                let (Some(c), Some(x), Some(y)) = (
                    ndc(p),
                    ndc(p + Vec3::new(r, 0.0, 0.0)),
                    ndc(p + Vec3::new(0.0, r, 0.0)),
                ) else {
                    // At or behind the eye: as large as the screen.
                    return 4.0;
                };
                let side = c.distance(x).max(c.distance(y)).min(2.0);
                side * side
            })
            .fold(0.0, f32::max)
    };
    let w = bright * area;
    if w.is_finite() { w } else { 0.0 }
}

/// The indices of `weights` the budget keeps when more than `max` are
/// given: the heaviest (ties by index), in index order.
fn heaviest(weights: &[(usize, f32)], max: usize) -> Vec<usize> {
    let mut order: Vec<(usize, f32)> = weights.to_vec();
    if order.len() > max {
        og_core::sort::sort_by(&mut order, |a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        order.truncate(max);
        og_core::sort::sort_by_key(&mut order, |w| w.0);
    }
    order.into_iter().map(|w| w.0).collect()
}

/// The lights and occluders a frame draws for `cameras` (clip from world:
/// the main camera's, then each view's). A light is drawn when it is
/// global or its radius reaches a camera's frustum (on the plane: what it
/// lights is inside its radius, so one that reaches none adds nothing to
/// any light map); past [`MAX_LIGHTS_2D`] those that light the screen most
/// ([`screen_weight`]). An occluder is drawn when it reaches a drawn
/// shadow-casting light's radius on a layer it blocks (no other shades a
/// pixel); past [`MAX_OCCLUDERS_2D`] those nearest the brightest of those
/// lights. Both keep submission order, so a frame within the budget draws
/// what it would with every light and occluder; equal input, equal choice.
pub(crate) fn select(lights: &[Light2d], occluders: &[Occluder2d], cameras: &[Mat4]) -> Selected2d {
    let frusta: Vec<Frustum> = cameras
        .iter()
        .map(|m| Frustum::from_view_proj(*m))
        .collect();
    let seen: Vec<(usize, f32)> = lights
        .iter()
        .enumerate()
        .filter(|(_, l)| {
            l.kind == Light2dKind::Global
                || frusta
                    .iter()
                    .any(|f| f.intersects_sphere(l.position.extend(0.0), reach(l)))
        })
        .map(|(i, l)| (i, screen_weight(l, cameras)))
        .collect();
    let kept = heaviest(&seen, MAX_LIGHTS_2D);
    let lights_dropped = (seen.len() - kept.len()) as u32;
    let lights: Vec<Light2d> = kept.iter().map(|&i| lights[i]).collect();
    let casters: Vec<(&Light2d, f32)> = lights
        .iter()
        .filter(|l| l.cast_shadows && l.kind != Light2dKind::Global)
        .map(|l| (l, screen_weight(l, cameras)))
        .collect();
    let near: Vec<(usize, f32)> = occluders
        .iter()
        .enumerate()
        .filter_map(|(i, o)| {
            // A circle round its outline.
            let bound = if o.point_count >= 3 {
                o.points[..o.point_count as usize]
                    .iter()
                    .map(|p| p.length())
                    .fold(0.0, f32::max)
            } else {
                o.half_size.length()
            };
            let mut weight: Option<f32> = None;
            for (l, w) in &casters {
                let r = reach(l);
                let gap = o.center.distance(l.position) - bound;
                if o.layers & l.layers != 0 && gap < r {
                    let k = w * (1.0 - (gap / r).clamp(0.0, 1.0));
                    weight = Some(weight.map_or(k, |m| m.max(k)));
                }
            }
            weight.map(|w| (i, if w.is_finite() { w } else { 0.0 }))
        })
        .collect();
    let kept = heaviest(&near, MAX_OCCLUDERS_2D);
    Selected2d {
        lights,
        occluders: kept.iter().map(|&i| occluders[i]).collect(),
        lights_dropped,
        occluders_dropped: (near.len() - kept.len()) as u32,
    }
}

/// The polar shadow map and its pass.
struct Shadows {
    format: wgpu::TextureFormat,
    pipeline: Deferred<wgpu::RenderPipeline>,
    uniform: wgpu::Buffer,
    edges: wgpu::Buffer,
    group: wgpu::BindGroup,
    /// The map at its width (angles), 64 rows.
    map: (u32, wgpu::Texture, wgpu::TextureView),
    rows: u32,
    /// Traced already this frame (the first light map to draw traces it;
    /// views share it).
    traced: Cell<bool>,
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct LightInstance {
    pos_radius: [f32; 4],
    color_source: [f32; 4],
    /// x: casts shadows, y: kind (0 point, 1 spot, 2 global), z, w: a
    /// spot's cosines of its outer and inner half-angles.
    flags: [f32; 4],
    /// xy: the axis, z: height, w: the shadow row (-1: none).
    direction: [f32; 4],
    /// x: the distance from the light to its nearest occluder edge.
    shadow: [f32; 4],
}

const LIGHT_LAYOUT: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
    array_stride: std::mem::size_of::<LightInstance>() as u64,
    step_mode: wgpu::VertexStepMode::Instance,
    attributes: &wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4, 4 => Float32x4],
};

/// The frame's receiver masks, by strip: mask 1 first, then each other
/// mask in the order receivers name it, at most [`MAX_LIGHT_MASKS_2D`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct LightSlots(Vec<u32>);

impl LightSlots {
    pub(crate) fn new(masks: impl IntoIterator<Item = u32>) -> LightSlots {
        let mut slots = vec![1u32];
        for m in masks {
            if slots.len() < MAX_LIGHT_MASKS_2D && !slots.contains(&m) {
                slots.push(m);
            }
        }
        LightSlots(slots)
    }

    /// The masks of `scene`'s receivers in its lit layers: the sprites',
    /// then the sprite meshes', then the tile layers'.
    pub(crate) fn of(scene: &crate::RenderScene) -> LightSlots {
        let Some(l) = scene.sprite.lighting_2d else {
            return LightSlots::new([]);
        };
        let lit = |layer: i32| (l.min_layer..=l.max_layer).contains(&layer);
        let sprites = scene
            .sprite
            .sprite_light_masks
            .iter()
            .zip(&scene.sprite.sprites)
            .filter(|(_, s)| lit(s.layer))
            .map(|(m, _)| *m);
        let meshes = scene
            .sprite
            .sprite_meshes
            .iter()
            .filter(|m| lit(m.layer))
            .map(|m| m.light_mask);
        let tiles = scene
            .sprite
            .tile_layers
            .iter()
            .filter(|t| t.lit && lit(t.layer))
            .map(|t| t.light_mask);
        LightSlots::new(sprites.chain(meshes).chain(tiles))
    }

    /// A receiver's light: 0 outside `range` (no lighting, or a layer it
    /// does not light), else 1 + the strip of `mask` (the sprite shaders'
    /// `lit`).
    pub(crate) fn lit(&self, range: Option<(i32, i32)>, layer: i32, mask: u32) -> f32 {
        match range {
            Some((lo, hi)) if (lo..=hi).contains(&layer) => 1.0 + self.slot(mask) as f32,
            _ => 0.0,
        }
    }

    /// The strips the light map holds.
    pub(crate) fn count(&self) -> u32 {
        self.0.len() as u32
    }

    /// Receiver mask `mask`'s strip (0, mask 1's, past the limit).
    pub(crate) fn slot(&self, mask: u32) -> u32 {
        self.0.iter().position(|&m| m == mask).unwrap_or(0) as u32
    }
}

pub(crate) struct Light2dRenderer {
    pipeline: Deferred<wgpu::RenderPipeline>,
    /// The same into the light map and its directions (`fs_dir`), for
    /// frames with normal-mapped receivers.
    pipeline_dir: Deferred<wgpu::RenderPipeline>,
    shadows: Shadows,
    layout: wgpu::BindGroupLayout,
    uniform: wgpu::Buffer,
    instances: wgpu::Buffer,
    group: wgpu::BindGroup,
    count: u32,
    /// Each strip's instances (`instances` holds them strip after strip).
    ranges: Vec<std::ops::Range<u32>>,
    /// The frame's uniform as written, which each view's copy takes with
    /// its own camera.
    written: Lights2dUniform,
    /// A uniform and group per view (`views.rs`), by its place in the
    /// frame's plans.
    views: Vec<(wgpu::Buffer, wgpu::BindGroup)>,
    /// Whether the lights' and the occluders' budget was said to be passed.
    warned: (bool, bool),
}

impl Light2dRenderer {
    /// Makes its next pipeline no frame used yet (Renderer::warm); the
    /// directions' only with `dir` (two targets blended each their own
    /// way: never without [`crate::Caps::INDEPENDENT_BLEND`], which the
    /// device would refuse).
    pub(crate) fn warm(&self, dir: bool) -> bool {
        crate::deferred::warm_one(&[&self.pipeline, &self.shadows.pipeline])
            || (dir && crate::deferred::warm_one(&[&self.pipeline_dir]))
    }

    pub fn new(device: &wgpu::Device, rg32_renderable: bool) -> Light2dRenderer {
        let shadow_format = if rg32_renderable {
            SHADOW_FORMAT
        } else {
            wgpu::TextureFormat::Rgba16Float
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("lights 2d"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
            ],
        });
        let uniform = crate::traffic::create_buffer(
            device,
            &wgpu::BufferDescriptor {
                label: Some("lights 2d"),
                size: std::mem::size_of::<Lights2dUniform>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            },
        );
        let instances = crate::traffic::create_buffer(
            device,
            &wgpu::BufferDescriptor {
                label: Some("lights 2d"),
                size: (std::mem::size_of::<LightInstance>() * MAX_LIGHTS_2D * MAX_LIGHT_MASKS_2D)
                    as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            },
        );
        let shadows = Shadows::new(device, shadow_format);
        let group = light_group(device, &layout, &uniform, &shadows.map.2);
        // Made when a frame first draws 2D lights (deferred.rs).
        let module = crate::deferred::module(device, "lights 2d", LIGHT2D_WGSL.into());
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("lights 2d"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let sum = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Add,
        };
        let add = Some(wgpu::BlendState {
            color: sum,
            alpha: wgpu::BlendComponent::REPLACE,
        });
        // The directions add their weight in alpha too.
        let add_all = Some(wgpu::BlendState {
            color: sum,
            alpha: sum,
        });
        let pipeline_with = |fs: &'static str, dir: bool| {
            let (device, pl, module) = (device.clone(), pl.clone(), module.clone());
            Deferred::anywhere(move || {
                let module = module.module();
                let target = |blend| {
                    Some(wgpu::ColorTargetState {
                        format: HDR_FORMAT,
                        blend,
                        write_mask: wgpu::ColorWrites::ALL,
                    })
                };
                let targets = [target(add), target(add_all)];
                crate::traffic::create_render_pipeline(
                    &device,
                    &wgpu::RenderPipelineDescriptor {
                        label: Some("lights 2d"),
                        layout: Some(&pl),
                        vertex: wgpu::VertexState {
                            module,
                            entry_point: Some("vs"),
                            compilation_options: Default::default(),
                            buffers: &[Some(LIGHT_LAYOUT)],
                        },
                        primitive: Default::default(),
                        depth_stencil: None,
                        multisample: Default::default(),
                        fragment: Some(wgpu::FragmentState {
                            module,
                            entry_point: Some(fs),
                            compilation_options: Default::default(),
                            targets: &targets[..if dir { 2 } else { 1 }],
                        }),
                        multiview_mask: None,
                        cache: crate::pipeline_cache::of(&device).as_ref(),
                    },
                )
            })
        };
        Light2dRenderer {
            pipeline: pipeline_with("fs", false),
            pipeline_dir: pipeline_with("fs_dir", true),
            shadows,
            layout,
            uniform,
            instances,
            group,
            count: 0,
            ranges: Vec::new(),
            written: bytemuck::Zeroable::zeroed(),
            views: Vec::new(),
            warned: (false, false),
        }
    }

    /// Writes the frame's lights and occluders as [`select`] keeps them for
    /// `view_proj` (the main camera) and `views` (each view's camera) for
    /// the strips of `slots`, with shadow rows `angles` wide.
    #[allow(clippy::too_many_arguments)]
    pub fn write(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        view_proj: Mat4,
        views: &[Mat4],
        lights: &[Light2d],
        occluders: &[Occluder2d],
        slots: &LightSlots,
        angles: u32,
    ) -> Written2d {
        let angles = angles.clamp(64, 4096);
        if self.shadows.map.0 != angles {
            self.shadows.map = shadow_map(device, angles, self.shadows.format);
            self.group = light_group(device, &self.layout, &self.uniform, &self.shadows.map.2);
            // The views' groups name the old map: made again by write_view.
            self.views.clear();
        }
        let cameras: Vec<Mat4> = std::iter::once(view_proj)
            .chain(views.iter().copied())
            .collect();
        let selected = select(lights, occluders, &cameras);
        if selected.lights_dropped > 0 && !self.warned.0 {
            self.warned.0 = true;
            log::warn!(
                "og-render: {} 2D lights reach the view, past the {MAX_LIGHTS_2D} a frame draws: \
                 the {MAX_LIGHTS_2D} that light the screen most are drawn \
                 (FrameStats.lights_2d_dropped counts the rest)",
                selected.lights.len() + selected.lights_dropped as usize
            );
        }
        if selected.occluders_dropped > 0 && !self.warned.1 {
            self.warned.1 = true;
            log::warn!(
                "og-render: {} 2D occluders shade the drawn lights, past the {MAX_OCCLUDERS_2D} \
                 a frame draws: those nearest the brightest lights are drawn \
                 (FrameStats.occluders_2d_dropped counts the rest)",
                selected.occluders.len() + selected.occluders_dropped as usize
            );
        }
        let (lights, occ) = (&selected.lights[..], &selected.occluders[..]);
        let mut u: Lights2dUniform = bytemuck::Zeroable::zeroed();
        u.view_proj = view_proj.to_cols_array_2d();
        u.info = [angles as f32, 0.0, 0.0, 0.0];
        crate::traffic::write_buffer(queue, &self.uniform, 0, bytemuck::bytes_of(&u));
        self.written = u;
        let traced = shadow_edges(lights, occ);
        self.shadows.write(queue, &traced, angles);
        let mut instances: Vec<LightInstance> = Vec::new();
        self.ranges.clear();
        for &mask in &slots.0 {
            let start = instances.len() as u32;
            instances.extend(
                lights
                    .iter()
                    .zip(&traced.row_of)
                    .filter(|(l, _)| l.layers & mask != 0)
                    .map(|(l, &row)| {
                        let near = usize::try_from(row).map_or(f32::MAX, |r| traced.rows[r].0[3]);
                        instance(l, row, near)
                    }),
            );
            self.ranges.push(start..instances.len() as u32);
        }
        if !instances.is_empty() {
            crate::traffic::write_buffer(
                queue,
                &self.instances,
                0,
                bytemuck::cast_slice(&instances),
            );
        }
        self.count = instances.len() as u32;
        Written2d {
            lights: lights.len() as u32,
            occluders: occ.len() as u32,
            lights_dropped: selected.lights_dropped,
            occluders_dropped: selected.occluders_dropped,
        }
    }

    /// Writes view `k`'s uniform: the frame's lights and occluders seen
    /// through `view_proj` (a view's camera, `views.rs`).
    pub fn write_view(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        k: usize,
        view_proj: Mat4,
    ) {
        while self.views.len() <= k {
            let uniform = crate::traffic::create_buffer(
                device,
                &wgpu::BufferDescriptor {
                    label: Some("lights 2d (view)"),
                    size: std::mem::size_of::<Lights2dUniform>() as u64,
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                },
            );
            let group = light_group(device, &self.layout, &uniform, &self.shadows.map.2);
            self.views.push((uniform, group));
        }
        let mut u = self.written;
        u.view_proj = view_proj.to_cols_array_2d();
        crate::traffic::write_buffer(queue, &self.views[k].0, 0, bytemuck::bytes_of(&u));
    }

    /// Clears `target` (`size`: its strips side by side) to `ambient`,
    /// and `dir` (the lights' directions, the same size) to zero, and adds
    /// the lights as view `k` sees them ([`Light2dRenderer::write_view`]).
    pub fn encode_view(
        &self,
        encoder: &mut crate::Encoder,
        target: &wgpu::TextureView,
        dir: Option<&wgpu::TextureView>,
        size: (u32, u32),
        ambient: Vec3,
        k: usize,
    ) {
        self.encode_with(encoder, (target, dir), size, ambient, &self.views[k].1);
    }

    /// Clears `target` (`size`: its strips side by side) to `ambient`,
    /// and `dir` to zero, and adds the lights.
    pub fn encode(
        &self,
        encoder: &mut crate::Encoder,
        target: &wgpu::TextureView,
        dir: Option<&wgpu::TextureView>,
        size: (u32, u32),
        ambient: Vec3,
    ) {
        self.encode_with(encoder, (target, dir), size, ambient, &self.group);
    }

    fn encode_with(
        &self,
        encoder: &mut crate::Encoder,
        (target, dir): (&wgpu::TextureView, Option<&wgpu::TextureView>),
        size: (u32, u32),
        ambient: Vec3,
        group: &wgpu::BindGroup,
    ) {
        self.shadows.trace(encoder);
        let attachment = |view, c: Vec3, a: f64| {
            Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color {
                        r: c.x as f64,
                        g: c.y as f64,
                        b: c.z as f64,
                        a,
                    }),
                    store: wgpu::StoreOp::Store,
                },
            })
        };
        let attachments = [
            attachment(target, ambient, 1.0),
            dir.and_then(|d| attachment(d, Vec3::ZERO, 0.0)),
        ];
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("lights 2d"),
            color_attachments: &attachments[..1 + dir.is_some() as usize],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        if self.count == 0 {
            return;
        }
        let Some(pipeline) = (if dir.is_some() {
            &self.pipeline_dir
        } else {
            &self.pipeline
        })
        .get() else {
            return;
        };
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, group, &[]);
        pass.set_vertex_buffer(0, self.instances.slice(..));
        let strips = self.ranges.len().max(1) as u32;
        let width = size.0 / strips;
        for (s, r) in self.ranges.iter().enumerate() {
            if r.is_empty() {
                continue;
            }
            if strips > 1 {
                pass.set_viewport(
                    (s as u32 * width) as f32,
                    0.0,
                    width as f32,
                    size.1 as f32,
                    0.0,
                    1.0,
                );
            }
            pass.draw(0..6, r.clone());
        }
    }
}

/// The light map's size for `strips` strips of `size` side by side,
/// narrower strips when they would pass `max` texels.
pub(crate) fn strips_size(size: (u32, u32), strips: u32, max: u32) -> (u32, u32) {
    let strips = strips.max(1);
    let width = size.0.min(max / strips).max(1);
    (width * strips, size.1.min(max).max(1))
}

/// One light's instance, with its shadow row (-1: none) and the distance
/// to its nearest occluder edge.
fn instance(l: &Light2d, row: i32, near: f32) -> LightInstance {
    let c: Vec3 = l.color * l.intensity;
    let kind = match l.kind {
        Light2dKind::Point => 0.0,
        Light2dKind::Spot => 1.0,
        Light2dKind::Global => 2.0,
    };
    let outer = l
        .outer_angle
        .max(l.inner_angle)
        .clamp(0.0, std::f32::consts::PI);
    let inner = l.inner_angle.clamp(0.0, outer);
    let d = l.direction.normalize_or(glam::Vec2::X);
    let height = if l.height.is_finite() {
        l.height.max(0.0)
    } else {
        0.0
    };
    LightInstance {
        pos_radius: [l.position.x, l.position.y, l.radius.max(1e-3), l.falloff],
        color_source: c.extend(l.source_radius.max(0.0)).to_array(),
        flags: [
            (l.cast_shadows && l.kind != Light2dKind::Global) as u32 as f32,
            kind,
            outer.cos(),
            inner.cos(),
        ],
        direction: [d.x, d.y, height, row as f32],
        shadow: [near, 0.0, 0.0, 0.0],
    }
}

/// The lights' bind group: their uniform and the shadow map.
fn light_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    uniform: &wgpu::Buffer,
    map: &wgpu::TextureView,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("lights 2d"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(map),
            },
        ],
    })
}

/// A polar shadow map `angles` wide, a row per light.
fn shadow_map(
    device: &wgpu::Device,
    angles: u32,
    format: wgpu::TextureFormat,
) -> (u32, wgpu::Texture, wgpu::TextureView) {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("lights 2d shadows"),
        size: wgpu::Extent3d {
            width: angles,
            height: MAX_LIGHTS_2D as u32,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let view = texture.create_view(&Default::default());
    (angles, texture, view)
}

impl Shadows {
    fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Shadows {
        let buffer = |binding: u32, ty: wgpu::BufferBindingType| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("lights 2d shadows"),
            entries: &[
                buffer(0, wgpu::BufferBindingType::Uniform),
                buffer(1, wgpu::BufferBindingType::Storage { read_only: true }),
            ],
        });
        let uniform = crate::traffic::create_buffer(
            device,
            &wgpu::BufferDescriptor {
                label: Some("lights 2d shadows"),
                size: std::mem::size_of::<ShadowUniform>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            },
        );
        let edges = crate::traffic::create_buffer(
            device,
            &wgpu::BufferDescriptor {
                label: Some("lights 2d shadow edges"),
                size: (std::mem::size_of::<ShadowEdge>() * MAX_SHADOW_EDGES_2D) as u64,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            },
        );
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("lights 2d shadows"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniform.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: edges.as_entire_binding(),
                },
            ],
        });
        let module =
            crate::deferred::module(device, "lights 2d shadows", LIGHT2D_SHADOW_WGSL.into());
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("lights 2d shadows"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = {
            let device = device.clone();
            Deferred::anywhere(move || {
                let module = module.module();
                crate::traffic::create_render_pipeline(
                    &device,
                    &wgpu::RenderPipelineDescriptor {
                        label: Some("lights 2d shadows"),
                        layout: Some(&pl),
                        vertex: wgpu::VertexState {
                            module,
                            entry_point: Some("vs"),
                            compilation_options: Default::default(),
                            buffers: &[],
                        },
                        primitive: Default::default(),
                        depth_stencil: None,
                        multisample: Default::default(),
                        fragment: Some(wgpu::FragmentState {
                            module,
                            entry_point: Some("fs"),
                            compilation_options: Default::default(),
                            targets: &[Some(wgpu::ColorTargetState {
                                format,
                                blend: None,
                                write_mask: wgpu::ColorWrites::ALL,
                            })],
                        }),
                        multiview_mask: None,
                        cache: crate::pipeline_cache::of(&device).as_ref(),
                    },
                )
            })
        };
        Shadows {
            format,
            pipeline,
            uniform,
            edges,
            group,
            map: shadow_map(device, 1024, format),
            rows: 0,
            traced: Cell::new(true),
        }
    }

    /// The frame's rows and edges; the next light map traces them.
    fn write(&mut self, queue: &wgpu::Queue, traced: &ShadowEdges, angles: u32) {
        let mut u: ShadowUniform = bytemuck::Zeroable::zeroed();
        u.info = [angles, traced.rows.len() as u32, 0, 0];
        for (i, (row, range)) in traced.rows.iter().enumerate() {
            u.rows[i] = *row;
            u.ranges[i] = *range;
        }
        crate::traffic::write_buffer(queue, &self.uniform, 0, bytemuck::bytes_of(&u));
        if !traced.edges.is_empty() {
            crate::traffic::write_buffer(
                queue,
                &self.edges,
                0,
                bytemuck::cast_slice(&traced.edges),
            );
        }
        self.rows = traced.rows.len() as u32;
        self.traced.set(self.rows == 0);
    }

    /// Traces the rows into the map, once a frame.
    fn trace(&self, encoder: &mut crate::Encoder) {
        if self.traced.replace(true) {
            return;
        }
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("lights 2d shadows"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &self.map.2,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color {
                        r: 1e20,
                        g: 1e20,
                        b: 0.0,
                        a: 0.0,
                    }),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        let Some(pipeline) = self.pipeline.get() else {
            return;
        };
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &self.group, &[]);
        pass.set_viewport(0.0, 0.0, self.map.0 as f32, self.rows as f32, 0.0, 1.0);
        pass.draw(0..3, 0..1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn instance_sanitizes_non_finite_and_negative_height() {
        for bad in [f32::INFINITY, f32::NEG_INFINITY, f32::NAN, -3.5] {
            let l = Light2d {
                height: bad,
                ..Light2d::default()
            };
            let inst = instance(&l, -1, 1e20);
            assert_eq!(inst.direction[2], 0.0, "height={bad:?}");
            assert!(inst.direction[2].is_finite());
        }
        let finite = Light2d {
            height: 2.5,
            ..Light2d::default()
        };
        assert_eq!(instance(&finite, -1, 1e20).direction[2], 2.5);
    }
}
