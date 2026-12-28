//! Trails, ribbons and beams: camera-facing strips drawn blended in the 3D
//! pass (one draw per texture and blend), or in the sprite order at a 2D
//! trail's layer. Where the device has compute, the trails' histories and
//! every strip's expansion run on the GPU (`ribbons_gpu.rs`); this module's
//! [`Trails`] is the path for devices without it, and the description the
//! GPU path follows.
//!
//! - A [`Trail`] is a per-entity history: the renderer remembers the
//!   positions it was given tick by tick (by `id`) for its style's
//!   lifetime, so the game only moves the head. Width and colour follow the
//!   style's curves over the trail's length (0 at the head, 1 at the tail).
//! - A [`Ribbon`] is an explicit polyline with a width and colour per point.
//! - A [`Beam`] joins two points (lasers, lightning, tethers): its texture
//!   scrolls along it with the scene's clock and it can jitter and fork.

use crate::particles::{ColorCurve, Curve, hash_seed};
use crate::scene::TextureHandle;
use glam::{Vec3, Vec4};
use og_render_data::{BeamPath, FxBlend, FxLook};
use std::collections::{HashMap, VecDeque};

/// How a strip's texture runs along it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RibbonUv {
    /// Once over the whole length.
    Stretch,
    /// Repeating every `length` world units.
    Tile { length: f32 },
}

/// The look of a trail: an asset ([`crate::RenderScene::add_trail_style`]).
#[derive(Clone, Debug, PartialEq)]
pub struct TrailStyle {
    /// How long a remembered position lasts, in seconds.
    pub lifetime: f32,
    /// A new point is kept when the head has moved this far since the last.
    pub min_distance: f32,
    /// Width in world units over the length (head 0, tail 1).
    pub width: Curve,
    /// Linear RGBA over the length; above 1 blooms.
    pub color: ColorCurve,
    pub texture: Option<TextureHandle>,
    pub uv: RibbonUv,
    /// How it draws (a glow by default; a lit medium for smoke trails and
    /// tyre marks; an emissive look that hides what lies behind draws its
    /// colour solid).
    pub look: FxLook,
    /// An effect material drawing the strip ([`crate::EffectMaterial`]):
    /// its life runs from the head (0) to the tail (1).
    pub effect: Option<crate::EffectMaterialHandle>,
}

impl Default for TrailStyle {
    fn default() -> Self {
        TrailStyle {
            lifetime: 0.4,
            min_distance: 0.05,
            width: Curve::linear(0.15, 0.0),
            color: ColorCurve::new(&[(0.0, [1.0; 4]), (1.0, [1.0, 1.0, 1.0, 0.0])]),
            texture: None,
            uv: RibbonUv::Stretch,
            look: FxLook::EMISSIVE,
            effect: None,
        }
    }
}

impl TrailStyle {
    /// Refuses a style a trail cannot be drawn with, naming why: a finite
    /// lifetime and spacing of 0 or more, curves of 1 to
    /// [`crate::particles::MAX_CURVE_KEYS`] finite keys, a tile of a
    /// positive length and a look that can draw.
    pub fn validate(&self) -> Result<(), String> {
        if !(self.lifetime.is_finite() && self.lifetime >= 0.0) {
            return Err(format!(
                "lifetime {}: write seconds of 0 or more",
                self.lifetime
            ));
        }
        if !(self.min_distance.is_finite() && self.min_distance >= 0.0) {
            return Err(format!(
                "min_distance {}: write a distance of 0 or more",
                self.min_distance
            ));
        }
        self.width.validate("width")?;
        self.color.validate("color")?;
        if let RibbonUv::Tile { length } = self.uv
            && !(length.is_finite() && length > 0.0)
        {
            return Err(format!("uv tile {length}: write a length above 0"));
        }
        self.look.validate()
    }
}

/// The style of trail `t`, refused when `styles` has none of its handle
/// or it cannot be drawn ([`TrailStyle::validate`]).
pub(crate) fn trail_style<'a>(
    styles: &'a [TrailStyle],
    t: &Trail,
) -> Result<&'a TrailStyle, String> {
    let style = styles
        .get(t.style.index())
        .ok_or_else(|| format!("trail {}: style {}", t.id, t.style.index()))?;
    style
        .validate()
        .map_err(|m| format!("trail {}: style {}: {m}", t.id, t.style.index()))?;
    Ok(style)
}

/// A handle to a trail style of a [`crate::RenderScene`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TrailStyleHandle(pub(crate) u32);

impl TrailStyleHandle {
    pub fn index(self) -> usize {
        self.0 as usize
    }
}

/// One trailing entity this frame: its head and its clock. The renderer
/// keeps the history by `id` (an entity absent from a frame loses it; a tick
/// that goes backwards restarts it).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Trail {
    pub id: u64,
    pub style: TrailStyleHandle,
    /// After release only the recorded path remains, ageing in place.
    pub sampling: bool,
    /// The head at the tick: what the history remembers.
    pub position: glam::Vec3,
    /// Where the frame draws the head, from `position`: on a display frame
    /// between ticks the blend of the tick before's place and the tick's
    /// less `position`, zero at the tick. The strip starts there, behind
    /// the points the head passed since the drawn instant; never remembered.
    pub drawn: glam::Vec3,
    pub tick: u64,
}

/// One point of a [`Ribbon`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RibbonPoint {
    pub position: Vec3,
    /// Unit direction across an oriented strip, or zero to face the view.
    pub axis: Vec3,
    pub width: f32,
    /// Linear RGBA.
    pub color: [f32; 4],
}

/// An explicit strip through `points`.
#[derive(Clone, Debug, PartialEq)]
pub struct Ribbon {
    pub points: Vec<RibbonPoint>,
    pub texture: Option<TextureHandle>,
    pub uv: RibbonUv,
    /// How it draws (a glow, solid, a lit medium, a multiply or a
    /// subtraction: `StripLook::of`).
    pub look: FxLook,
    /// An effect material drawing it: its life runs from the first point
    /// (0) to the last (1).
    pub effect: Option<crate::EffectMaterialHandle>,
}

/// A strip between two points whose texture scrolls along it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Beam {
    pub start: Vec3,
    pub end: Vec3,
    pub width: f32,
    /// Linear RGBA (above 1 blooms).
    pub color: [f32; 4],
    pub texture: Option<TextureHandle>,
    /// How the texture runs along the beam: repeated every `length` metres,
    /// as a trail's, or stretched once from start to end.
    pub uv: RibbonUv,
    /// Texture scroll in repeats per second (by the scene's tick).
    pub scroll: f32,
    /// Straight, or the way of lightning.
    pub path: BeamPath,
    pub seed: u64,
    pub look: FxLook,
    /// An effect material drawing it: its life runs from `start` (0) to
    /// `end` (1), its random value from `seed`.
    pub effect: Option<crate::EffectMaterialHandle>,
    /// The layer it draws at in the 2D sprite order; `None`: with the 3D scene.
    pub layer: Option<i32>,
}

impl Default for Beam {
    fn default() -> Self {
        Beam {
            start: Vec3::ZERO,
            end: Vec3::Y,
            width: 0.1,
            color: [1.0; 4],
            texture: None,
            uv: RibbonUv::Tile { length: 1.0 },
            scroll: 0.0,
            path: BeamPath::default(),
            seed: 0,
            look: FxLook::EMISSIVE,
            effect: None,
            layer: None,
        }
    }
}

/// `struct RibbonIn` in ribbon.wgsl.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct RibbonVertex {
    position_v: [f32; 4],
    color: [f32; 4],
    /// x: u, y: 1 when textured plus [`Strip::cap`] plus twice
    /// [`Strip::weight`] in 255ths, z: the life along the strip, w: its
    /// random bits (24, exact in a float).
    extra: [f32; 4],
}

impl RibbonVertex {
    /// A vertex at `position` with strip coordinates (`u`, `v`); textured
    /// vertices multiply the run's texture (white without one), others get
    /// the soft edge across v. Its light is the scene's (weight 1).
    pub(crate) fn new(
        position: glam::Vec3,
        u: f32,
        v: f32,
        color: [f32; 4],
        textured: bool,
    ) -> Self {
        RibbonVertex {
            position_v: position.extend(v).to_array(),
            color,
            extra: [u, f32::from(textured) + 2.0 * 255.0, 0.0, 0.0],
        }
    }
}

pub(crate) const RIBBON_LAYOUT: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
    array_stride: std::mem::size_of::<RibbonVertex>() as u64,
    step_mode: wgpu::VertexStepMode::Vertex,
    attributes: &wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4],
};

/// A run of strips drawn with one texture and look.
#[derive(Clone, Copy)]
pub(crate) struct RibbonRun {
    pub texture: Option<TextureHandle>,
    pub look: StripLook,
    /// Drawn in the sprite order at this layer (a 2D trail), not with the 3D scene.
    pub layer: Option<i32>,
    /// `first`/`count` are [`StripPoint`]s of the strip point buffer, each
    /// joined to the next in the vertex shader (`vs_strip`), not vertices
    /// of the strip vertex buffer.
    pub points: bool,
    pub first: u32,
    pub count: u32,
    /// The effect material the run draws with (`effect.rs`).
    pub effect: Option<crate::EffectMaterialHandle>,
    /// The shader hook index of `effect`, if any.
    pub hook: Option<usize>,
}

/// The points a trail remembers at most: a lifetime past this many ticks
/// drops its oldest points early.
pub const MAX_TRAIL_POINTS: u32 = 1024;

/// What a strip draws as (og_render_data's `FxLook`, as a strip takes it:
/// a lit medium, its colour solid (an emissive look that hides what lies
/// behind), a glow that hides nothing, a multiply or a subtraction): its
/// pipelines and its fragment entry (ribbon.wgsl) differ by it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) enum StripLook {
    Medium,
    Solid,
    Emissive,
    Multiply,
    Subtract,
    /// Bends the image behind it, after every other effect.
    Distort,
}

impl StripLook {
    pub(crate) const ALL: [StripLook; 6] = [
        StripLook::Medium,
        StripLook::Solid,
        StripLook::Emissive,
        StripLook::Multiply,
        StripLook::Subtract,
        StripLook::Distort,
    ];

    /// The strip look of `fx` (an emissive look hiding at least half of
    /// what lies behind draws solid; a surface, which strips have not, draws
    /// as a medium).
    pub(crate) fn of(fx: FxLook) -> StripLook {
        match fx {
            FxLook::Emissive { opacity, .. } if opacity >= 0.5 => StripLook::Solid,
            FxLook::Emissive { .. } => StripLook::Emissive,
            FxLook::Distortion { .. } => StripLook::Distort,
            FxLook::Medium { .. } | FxLook::Surface { .. } => StripLook::Medium,
            FxLook::Multiply => StripLook::Multiply,
            FxLook::Subtract => StripLook::Subtract,
        }
    }

    /// The look of a strip of look `own` drawn with effect material
    /// `effect`: the material's, else its own.
    pub(crate) fn of_strip(
        own: FxLook,
        effect: Option<crate::EffectMaterialHandle>,
        materials: &[crate::EffectMaterial],
    ) -> StripLook {
        let material = effect.and_then(|h| materials.get(h.index()));
        StripLook::of(material.and_then(|m| m.look).unwrap_or(own))
    }

    /// A strip's colour as its look draws it. A distortion shows none of
    /// its own: its strength rides in the red, its alpha is its coverage.
    pub(crate) fn color(
        own: FxLook,
        effect: Option<crate::EffectMaterialHandle>,
        materials: &[crate::EffectMaterial],
        color: [f32; 4],
    ) -> [f32; 4] {
        let material = effect.and_then(|h| materials.get(h.index()));
        match material.and_then(|m| m.look).unwrap_or(own) {
            FxLook::Distortion { strength } => [strength, 0.0, 0.0, color[3]],
            _ => color,
        }
    }

    /// The exposure weight of a strip's light (an emissive look's; the other
    /// looks have none to weigh).
    pub(crate) fn weight(
        own: FxLook,
        effect: Option<crate::EffectMaterialHandle>,
        materials: &[crate::EffectMaterial],
    ) -> f32 {
        let material = effect.and_then(|h| materials.get(h.index()));
        match material.and_then(|m| m.look).unwrap_or(own) {
            FxLook::Emissive {
                exposure_weight, ..
            } => exposure_weight,
            _ => 1.0,
        }
    }

    pub(crate) fn blend(self) -> FxBlend {
        match self {
            StripLook::Medium | StripLook::Solid | StripLook::Emissive => FxBlend::Ordered,
            StripLook::Multiply => FxBlend::Multiply,
            StripLook::Subtract => FxBlend::Subtract,
            StripLook::Distort => FxBlend::Distort,
        }
    }

    /// Whether it composites in depth order (the OIT pass on the main camera).
    pub(crate) fn ordered(self) -> bool {
        self.blend() == FxBlend::Ordered
    }

    /// Its fragment entry in ribbon.wgsl (the OIT and reactive entries add
    /// to it).
    pub(crate) fn fs(self) -> &'static str {
        match self {
            StripLook::Medium => "fs_medium",
            StripLook::Solid => "fs_solid",
            StripLook::Emissive => "fs",
            StripLook::Multiply => "fs_multiply",
            StripLook::Subtract => "fs_subtract",
            StripLook::Distort => "fs_distort",
        }
    }
}

/// What the strips of the 3D scene read of what lies behind them. (The sprite
/// order has neither.)
#[derive(Default)]
pub(crate) struct StripReads {
    /// The image: one bends it.
    pub image: bool,
    /// The scene's depth: one's hook asks for it.
    pub depth: bool,
}

pub(crate) fn reads(scene: &crate::RenderScene) -> StripReads {
    let materials = scene.effect_materials();
    let mut out = StripReads::default();
    let mut of = |look, effect: Option<crate::EffectMaterialHandle>| {
        out.image |= StripLook::of_strip(look, effect, materials) == StripLook::Distort;
        out.depth |= effect
            .and_then(|h| materials.get(h.index()))
            .is_some_and(|m| crate::effect::reads_gap(scene, m));
    };
    let fx = &scene.effects;
    fx.ribbons.iter().for_each(|r| of(r.look, r.effect));
    let beams = fx.beams.iter().filter(|b| b.layer.is_none());
    beams.for_each(|b| of(b.look, b.effect));
    for t in &fx.trails {
        if trail_layer(&fx.trail_layers, t.id).is_none()
            && let Ok(s) = trail_style(scene.trail_styles(), t)
        {
            of(s.look, s.effect);
        }
    }
    out
}

/// How many ticks a point of `style` lasts at `tick_rate`.
pub(crate) fn life_ticks(style: &TrailStyle, tick_rate: f32) -> u64 {
    (style.lifetime.max(0.0) * tick_rate).ceil() as u64
}

/// The layer a 2D trail draws at in the sprite order (`None`: with the 3D scene).
pub(crate) fn trail_layer(trail_layers: &[(u64, i32)], id: u64) -> Option<i32> {
    trail_layers.iter().find(|(t, _)| *t == id).map(|(_, l)| *l)
}

/// [`StripPoint::flags`]: the point before is of the same strip.
pub(crate) const POINT_PREV: u32 = 1;
/// [`StripPoint::flags`]: the point after is of the same strip (a segment
/// joins them).
pub(crate) const POINT_NEXT: u32 = 2;
/// [`StripPoint::flags`]: the strip is textured.
pub(crate) const POINT_TEXTURED: u32 = 4;

/// The [`StripPoint::flags`] every point of a strip has: whether it is
/// textured, and in bits 8 to 15 its exposure weight.
pub(crate) fn point_flags(texture: Option<TextureHandle>, weight: f32) -> u32 {
    let textured = if texture.is_some() { POINT_TEXTURED } else { 0 };
    textured | weight_step(weight) << 8
}

/// An exposure weight in 255ths.
fn weight_step(weight: f32) -> u32 {
    (weight.clamp(0.0, 1.0) * 255.0).round() as u32
}

/// [`StripPoint::flags`] from bit 16: [`Strip::cap`] in steps of this.
const CAP_STEPS: f32 = 131_070.0;

/// `struct StripPoint` in ribbon.wgsl and trails.wgsl: one point of a
/// strip, which the vertex shader turns into its edge across the view.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct StripPoint {
    pub position: [f32; 3],
    pub width: f32,
    pub color: [f32; 4],
    /// The texture coordinate along the strip.
    pub u: f32,
    /// [`POINT_PREV`], [`POINT_NEXT`], [`POINT_TEXTURED`]; 0: no segment.
    /// Bits 8 to 15 hold its exposure weight, from bit 16 the strip's end cap ([`CAP_STEPS`]).
    pub flags: u32,
    /// Its life along the strip for an effect material: 0 at the first
    /// point (a trail's head), 1 at the last.
    pub life: f32,
    /// The strip's random bits (an effect material's random values).
    pub seed: u32,
}

/// `s` as strip points: u along its length (or its tiles) from the first
/// point, as [`Trails::emit`] lays it.
pub(crate) fn strip_points(s: &Strip, out: &mut Vec<StripPoint>) {
    let n = s.points.len();
    let lengths = cumulative(&s.points.iter().map(|p| p.position).collect::<Vec<_>>());
    let total = lengths.last().copied().unwrap_or(0.0).max(1e-6);
    let all = point_flags(s.texture, s.weight)
        | (((s.cap.clamp(0.0, 0.5) * CAP_STEPS).round() as u32) << 16);
    for (i, (p, &l)) in s.points.iter().zip(&lengths).enumerate() {
        let u = match s.uv {
            RibbonUv::Stretch => l / total,
            RibbonUv::Tile { length } => l / length.max(1e-6),
        } + s.u_offset;
        let mut flags = all;
        if i > 0 {
            flags |= POINT_PREV;
        }
        if i + 1 < n {
            flags |= POINT_NEXT;
        }
        // Explicit ribbons have a zero material seed. Reuse its word for
        // the signed unit axis without growing the point texture for all trails.
        let seed = if p.axis == Vec3::ZERO {
            s.seed
        } else {
            flags |= 8;
            let [x, y, z] = (p.axis * 127.0).round().to_array().map(|v| v as i8 as u8);
            u32::from_le_bytes([x, y, z, 0])
        };
        out.push(StripPoint {
            position: p.position.to_array(),
            width: p.width,
            color: p.color,
            u,
            flags,
            life: s.life_at(l / total),
            seed,
        });
    }
}

#[derive(Default)]
pub(crate) struct RibbonFrame {
    pub vertices: Vec<RibbonVertex>,
    pub runs: Vec<RibbonRun>,
    pub strips: u32,
    pub segments: u32,
}

struct TrailHistory {
    points: VecDeque<(Vec3, u64)>,
    last_tick: u64,
    seen: u64,
}

/// The renderer's trail histories, by id, and the frame's strips (each
/// camera, a view's included, emits them facing its own eye).
#[derive(Default)]
pub(crate) struct Trails {
    histories: HashMap<u64, TrailHistory>,
    scene_id: u64,
    frame: u64,
    strips: Vec<Strip>,
}

/// A strip of the frame: a trail's path (the CPU path), a ribbon or a beam.
pub(crate) struct Strip {
    pub layer: Option<i32>,
    pub texture: Option<TextureHandle>,
    pub look: StripLook,
    pub uv: RibbonUv,
    pub points: Vec<RibbonPoint>,
    /// Added to u (beam scroll).
    pub u_offset: f32,
    pub effect: Option<crate::EffectMaterialHandle>,
    /// Shader hook index of `effect`, if any.
    pub hook: Option<usize>,
    /// Its random bits for an effect material (24 bits: they ride a float).
    pub seed: u32,
    /// The share of its life an effect material fades in over at each end,
    /// 0 to 0.5 (a beam's: one width of its length; 0 for trails and
    /// ribbons, whose ends are their curves').
    pub cap: f32,
    /// How far auto exposure scales its light ([`StripLook::weight`]).
    pub weight: f32,
    /// Its life at its first and its last point (0 to 1; a fork's starts
    /// where it leaves its beam).
    pub life: [f32; 2],
}

impl Strip {
    /// The life `along` it (0 to 1).
    fn life_at(&self, along: f32) -> f32 {
        self.life[0] + (self.life[1] - self.life[0]) * along
    }
}

/// Resolves the shader hook index for an effect material handle.
pub(crate) fn effect_hook(
    effect: Option<crate::EffectMaterialHandle>,
    materials: &[crate::EffectMaterial],
) -> Option<usize> {
    effect
        .and_then(|h| materials.get(h.index()))
        .and_then(|m| m.shader)
        .map(|s| s.index())
}

/// Centroid view-space depth along `forward`, for back-to-front sorting of
/// non-OIT alpha 3D strips.
pub(crate) fn strip_depth(points: &[RibbonPoint], eye: Vec3, forward: Vec3) -> f32 {
    if points.is_empty() {
        return 0.0;
    }
    let sum = points.iter().fold(Vec3::ZERO, |acc, p| acc + p.position);
    (sum / points.len() as f32 - eye).dot(forward)
}

/// Draw sort order shared by CPU and GPU strip builders: 3D before 2D (2D by
/// layer); within 3D, the ordered looks first (without OIT back to front
/// by depth, a medium before a glow at the same depth; with it grouped by
/// draw state), then the multiplies and subtractions grouped by draw state.
#[allow(clippy::too_many_arguments)]
pub(crate) fn cmp_strip_order(
    a_layer: Option<i32>,
    a_look: StripLook,
    a_tex: Option<TextureHandle>,
    a_effect: Option<crate::EffectMaterialHandle>,
    a_hook: Option<usize>,
    a_depth: f32,
    b_layer: Option<i32>,
    b_look: StripLook,
    b_tex: Option<TextureHandle>,
    b_effect: Option<crate::EffectMaterialHandle>,
    b_hook: Option<usize>,
    b_depth: f32,
    oit_order_free: bool,
) -> std::cmp::Ordering {
    a_layer.cmp(&b_layer).then_with(|| {
        let state = (a_look, a_tex, a_effect, a_hook).cmp(&(b_look, b_tex, b_effect, b_hook));
        if a_layer.is_some() {
            return state;
        }
        let (a_ordered, b_ordered) = (a_look.ordered(), b_look.ordered());
        b_ordered.cmp(&a_ordered).then_with(|| {
            if a_ordered && !oit_order_free {
                b_depth.total_cmp(&a_depth).then(state)
            } else {
                state
            }
        })
    })
}

impl Trails {
    /// Carries the histories across a move of the render origin
    /// (`origin.rs`): `d`, the old origin minus the new, is added to every
    /// point.
    pub(crate) fn shift(&mut self, d: Vec3) {
        for h in self.histories.values_mut() {
            for (p, _) in &mut h.points {
                *p += d;
            }
        }
    }

    /// Updates the histories and builds every strip of the frame. `eye` and
    /// `forward` orient the strips (an orthographic camera faces along
    /// `forward` everywhere).
    #[allow(clippy::too_many_arguments)]
    pub fn build(
        &mut self,
        scene_id: u64,
        styles: &[TrailStyle],
        effect_materials: &[crate::EffectMaterial],
        trails: &[Trail],
        trail_layers: &[(u64, i32)],
        ribbons: &[Ribbon],
        beams: &[Beam],
        tick: u64,
        tick_rate: f32,
        eye: Vec3,
        forward: Vec3,
        orthographic: bool,
        oit_order_free: bool,
    ) -> Result<RibbonFrame, String> {
        self.frame += 1;
        if self.scene_id != scene_id {
            self.scene_id = scene_id;
            self.histories.clear();
        }
        let tick_rate = tick_rate.max(1e-3);
        let mut strips: Vec<Strip> = Vec::new();
        for t in trails {
            let style = trail_style(styles, t)?;
            let life_ticks = life_ticks(style, tick_rate);
            let h = self.histories.entry(t.id).or_insert_with(|| TrailHistory {
                points: VecDeque::new(),
                last_tick: t.tick,
                seen: 0,
            });
            if t.tick < h.last_tick {
                h.points.clear();
            }
            h.seen = self.frame;
            if t.sampling && h.points.is_empty() {
                h.points.push_back((t.position, t.tick));
            } else if t.sampling && t.tick > h.last_tick {
                // One sample per elapsed tick along the path since the last frame.
                let (from, _) = *h.points.back().expect("non-empty");
                let steps = (t.tick - h.last_tick).min(life_ticks.max(1) + 1);
                for s in 1..=steps {
                    let f = s as f32 / steps as f32;
                    let p = from.lerp(t.position, f);
                    let at = t.tick - (steps - s);
                    let last = h.points.back().expect("non-empty").0;
                    if p.distance(last) >= style.min_distance {
                        h.points.push_back((p, at));
                    }
                }
            }
            h.last_tick = t.tick;
            while h
                .points
                .front()
                .is_some_and(|&(_, at)| t.tick.saturating_sub(at) > life_ticks)
                || h.points.len() > MAX_TRAIL_POINTS as usize
            {
                h.points.pop_front();
            }
            // Head first: where the frame draws it, then the history newest
            // to oldest, less the points of the tick ahead of a head drawn
            // between ticks.
            let between = t.sampling && t.drawn != Vec3::ZERO;
            let mut path = Vec::with_capacity(h.points.len() + 1);
            if t.sampling {
                path.push(t.position + t.drawn);
            }
            for &(p, at) in h.points.iter().rev() {
                if between && at >= t.tick {
                    continue;
                }
                if path.last().is_none_or(|last| p.distance(*last) > 1e-5) {
                    path.push(p);
                }
            }
            if path.len() < 2 {
                continue;
            }
            let lengths = cumulative(&path);
            let total = lengths.last().copied().unwrap_or(0.0).max(1e-6);
            let points = path
                .iter()
                .zip(&lengths)
                .map(|(&p, &s)| {
                    let f = s / total;
                    RibbonPoint {
                        axis: Vec3::ZERO,
                        position: p,
                        width: style.width.eval(f),
                        color: StripLook::color(
                            style.look,
                            style.effect,
                            effect_materials,
                            style.color.eval(f),
                        ),
                    }
                })
                .collect();
            strips.push(Strip {
                layer: trail_layer(trail_layers, t.id),
                texture: style.texture,
                look: StripLook::of_strip(style.look, style.effect, effect_materials),
                uv: style.uv,
                points,
                u_offset: 0.0,
                effect: style.effect,
                hook: effect_hook(style.effect, effect_materials),
                seed: strip_seed(t.id),
                cap: 0.0,
                weight: StripLook::weight(style.look, style.effect, effect_materials),
                life: [0.0, 1.0],
            });
        }
        let frame = self.frame;
        self.histories.retain(|_, h| h.seen == frame);
        strips.extend(fixed_strips(
            ribbons,
            beams,
            effect_materials,
            tick,
            tick_rate,
        ));
        let mut keyed: Vec<(f32, Strip)> = strips
            .into_iter()
            .map(|s| (strip_depth(&s.points, eye, forward), s))
            .collect();
        og_core::sort::sort_by(&mut keyed, |a, b| {
            cmp_strip_order(
                a.1.layer,
                a.1.look,
                a.1.texture,
                a.1.effect,
                a.1.hook,
                a.0,
                b.1.layer,
                b.1.look,
                b.1.texture,
                b.1.effect,
                b.1.hook,
                b.0,
                oit_order_free,
            )
        });
        self.strips = keyed.into_iter().map(|(_, s)| s).collect();
        Ok(self.emit(eye, forward, orthographic))
    }

    /// The frame's strips (the last [`Trails::build`]'s) as vertices facing
    /// a camera at `eye` looking along `forward`: the main camera's, or a
    /// view's (`views.rs`).
    pub fn emit(&self, eye: Vec3, forward: Vec3, orthographic: bool) -> RibbonFrame {
        let mut out = RibbonFrame::default();
        for s in &self.strips {
            let first = out.vertices.len() as u32;
            emit_strip(s, eye, forward, orthographic, &mut out.vertices);
            let count = out.vertices.len() as u32 - first;
            if count == 0 {
                continue;
            }
            out.strips += 1;
            out.segments += count / 6;
            match out.runs.last_mut() {
                Some(r)
                    if r.texture == s.texture
                        && r.look == s.look
                        && r.layer == s.layer
                        && r.effect == s.effect
                        && r.hook == s.hook =>
                {
                    r.count += count
                }
                _ => out.runs.push(RibbonRun {
                    texture: s.texture,
                    look: s.look,
                    layer: s.layer,
                    points: false,
                    first,
                    count,
                    effect: s.effect,
                    hook: s.hook,
                }),
            }
        }
        out
    }
}

#[test]
fn released_trail_stays_where_it_ended_until_the_points_expire() {
    let mut trails = Trails::default();
    let mut frame = |tick, x, sampling| {
        let trail = Trail {
            id: 1,
            style: TrailStyleHandle(0),
            sampling,
            position: Vec3::X * x,
            drawn: Vec3::ZERO,
            tick,
        };
        let style = TrailStyle {
            lifetime: 0.5,
            ..Default::default()
        };
        trails
            .build(
                1,
                &[style],
                &[],
                &[trail],
                &[],
                &[],
                &[],
                tick,
                4.0,
                Vec3::Z,
                Vec3::NEG_Z,
                false,
                false,
            )
            .unwrap()
            .segments
    };
    assert_eq!(frame(0, 0.0, true), 0);
    assert_eq!(frame(1, 1.0, true), 1);
    assert_eq!(frame(2, 9.0, false), 1);
    assert_eq!(frame(3, 10.0, false), 0);
}

/// The fewest spans along a beam drawn with an effect material: where its
/// curves over the life (at most 8 keys) are sampled.
const EFFECT_BEAM_POINTS: u32 = 16;

/// The ribbons' and beams' strips of a frame at `tick` (a beam's jitter
/// changes every tick, its texture scrolls with the tick's time).
pub(crate) fn fixed_strips(
    ribbons: &[Ribbon],
    beams: &[Beam],
    effect_materials: &[crate::EffectMaterial],
    tick: u64,
    tick_rate: f32,
) -> Vec<Strip> {
    let mut strips = Vec::new();
    for r in ribbons.iter().filter(|r| r.points.len() >= 2) {
        strips.push(Strip {
            layer: None,
            texture: r.texture,
            look: StripLook::of_strip(r.look, r.effect, effect_materials),
            uv: r.uv,
            points: (r.points.iter())
                .map(|p| RibbonPoint {
                    color: StripLook::color(r.look, r.effect, effect_materials, p.color),
                    ..*p
                })
                .collect(),
            u_offset: 0.0,
            effect: r.effect,
            hook: effect_hook(r.effect, effect_materials),
            seed: 0,
            cap: 0.0,
            weight: StripLook::weight(r.look, r.effect, effect_materials),
            life: [0.0, 1.0],
        });
    }
    let time = tick as f32 / tick_rate;
    for b in beams {
        let color = StripLook::color(b.look, b.effect, effect_materials, b.color);
        let look = StripLook::of_strip(b.look, b.effect, effect_materials);
        let weight = StripLook::weight(b.look, b.effect, effect_materials);
        let cap = (b.width / b.start.distance(b.end).max(1e-6)).min(0.5);
        for line in b.path.lines(b.start, b.end, b.seed, tick, tick_rate) {
            // An effect material's driven values are evaluated at the strip's
            // points and interpolated between them: the two ends of a straight
            // beam miss every key of a curve over its life. A beam drawn with
            // one is cut finer along its segments; its shape stays its joints'.
            let runs = line.joints.len() as u32 - 1;
            let cuts = match b.effect {
                Some(_) => EFFECT_BEAM_POINTS.div_ceil(runs),
                None => 1,
            };
            let width = b.width * line.width;
            let points = (line.joints.windows(2).enumerate())
                .flat_map(|(i, w)| {
                    let (from, to) = (w[0], w[1]);
                    (u32::from(i > 0)..=cuts).map(move |k| {
                        let along = k as f32 / cuts as f32;
                        (from.lerp(to, along), (i as f32 + along) / runs as f32)
                    })
                })
                .map(|(position, f)| RibbonPoint {
                    axis: Vec3::ZERO,
                    position,
                    width: if line.tapers {
                        width * (1.0 - f)
                    } else {
                        width
                    },
                    color,
                })
                .collect();
            strips.push(Strip {
                layer: b.layer,
                texture: b.texture,
                look,
                uv: b.uv,
                points,
                u_offset: -time * b.scroll,
                effect: b.effect,
                hook: effect_hook(b.effect, effect_materials),
                seed: hash_seed(b.seed) & 0x00ff_ffff,
                cap,
                weight,
                life: line.life,
            });
        }
    }
    strips
}

/// A curve over a beam's life has keys between its ends (an alpha of 0 at
/// both): a straight beam with an effect material has points there to draw
/// them, and one without stays its two ends.
#[test]
fn a_beam_with_an_effect_material_has_points_along_it() {
    let beam = |effect| Beam {
        start: Vec3::ZERO,
        end: Vec3::new(0.0, 0.0, 2.0),
        effect,
        ..Default::default()
    };
    let points = |b: Beam| fixed_strips(&[], &[b], &[], 0, 60.0)[0].points.clone();
    assert_eq!(points(beam(None)).len(), 2);
    let cut = points(beam(Some(crate::EffectMaterialHandle(0))));
    assert_eq!(cut.len(), EFFECT_BEAM_POINTS as usize + 1);
    for (i, p) in cut.iter().enumerate() {
        let z = 2.0 * i as f32 / EFFECT_BEAM_POINTS as f32;
        assert!(
            p.position.distance(Vec3::new(0.0, 0.0, z)) < 1e-6,
            "{i}: {p:?}"
        );
    }
    // Lightning keeps its joints: three segments, each cut, bend only there.
    let jagged = points(Beam {
        path: BeamPath {
            segments: 3,
            jitter: 0.4,
            ..Default::default()
        },
        ..beam(Some(crate::EffectMaterialHandle(0)))
    });
    let cuts = EFFECT_BEAM_POINTS.div_ceil(3) as usize;
    assert_eq!(jagged.len(), 3 * cuts + 1);
    let mid = jagged[cuts / 2].position;
    let on_chord = jagged[0]
        .position
        .lerp(jagged[cuts].position, (cuts / 2) as f32 / cuts as f32);
    assert!(mid.distance(on_chord) < 1e-5);
}

/// A trail's random bits from its id (24 bits: they ride a float in the
/// CPU path's vertices).
pub(crate) fn strip_seed(id: u64) -> u32 {
    hash_seed(id) & 0x00ff_ffff
}

fn cumulative(points: &[Vec3]) -> Vec<f32> {
    let mut s = 0.0;
    let mut out = Vec::with_capacity(points.len());
    out.push(0.0);
    for w in points.windows(2) {
        s += w[0].distance(w[1]);
        out.push(s);
    }
    out
}

/// Two triangles per segment, each point's edge across the view.
fn emit_strip(
    s: &Strip,
    eye: Vec3,
    forward: Vec3,
    orthographic: bool,
    out: &mut Vec<RibbonVertex>,
) {
    let n = s.points.len();
    let lengths = cumulative(&s.points.iter().map(|p| p.position).collect::<Vec<_>>());
    let total = lengths.last().copied().unwrap_or(0.0).max(1e-6);
    let ends = s.texture.is_some() as u32 as f32
        + s.cap.clamp(0.0, 0.5)
        + 2.0 * weight_step(s.weight) as f32;
    let edge = |i: usize| -> (Vec3, Vec3, f32) {
        let p = s.points[i].position;
        let prev = s.points[i.saturating_sub(1)].position;
        let next = s.points[(i + 1).min(n - 1)].position;
        let tangent = (next - prev).normalize_or(Vec3::X);
        let to_eye = if orthographic {
            -forward
        } else {
            (eye - p).normalize_or(-forward)
        };
        let axis = if s.points[i].axis == Vec3::ZERO {
            tangent.cross(to_eye).normalize_or(Vec3::Y)
        } else {
            s.points[i].axis
        };
        let side = axis * (s.points[i].width * 0.5);
        let u = match s.uv {
            RibbonUv::Stretch => lengths[i] / total,
            RibbonUv::Tile { length } => lengths[i] / length.max(1e-6),
        } + s.u_offset;
        (p - side, p + side, u)
    };
    let seed = s.seed as f32;
    let vertex = |p: Vec3, v: f32, u: f32, c: [f32; 4], life: f32| RibbonVertex {
        position_v: p.extend(v).to_array(),
        color: c,
        extra: Vec4::new(u, ends, life, seed).to_array(),
    };
    let mut previous = edge(0);
    for i in 1..n {
        let current = edge(i);
        let (c0, c1) = (s.points[i - 1].color, s.points[i].color);
        let (l0, l1) = (
            s.life_at(lengths[i - 1] / total),
            s.life_at(lengths[i] / total),
        );
        let (a0, b0, u0) = previous;
        let (a1, b1, u1) = current;
        out.extend_from_slice(&[
            vertex(a0, 0.0, u0, c0, l0),
            vertex(b0, 1.0, u0, c0, l0),
            vertex(b1, 1.0, u1, c1, l1),
            vertex(a0, 0.0, u0, c0, l0),
            vertex(b1, 1.0, u1, c1, l1),
            vertex(a1, 0.0, u1, c1, l1),
        ]);
        previous = current;
    }
}
