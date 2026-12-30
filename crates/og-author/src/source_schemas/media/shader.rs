//! Raw WGSL or an ordered graph compiled into a surface colour hook.
use super::*;

#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Param {
    Float {
        name: String,
        default: Option<f32>,
    },
    Vec2 {
        name: String,
        default: Option<[f32; 2]>,
    },
    Vec3 {
        name: String,
        default: Option<[f32; 3]>,
    },
    Vec4 {
        name: String,
        default: Option<[f32; 4]>,
    },
    /// Linear RGB; not a display-space hex colour.
    Color {
        name: String,
        default: Option<[f32; 3]>,
    },
}

#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Mode {
    Hooks,
    Sprite,
    Full { lit: bool },
}

#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(untagged)]
pub enum Code {
    Wgsl(String),
    Graph(Graph),
}

/// A literal or the name of a parameter, earlier node or built-in:
/// uv (vec2), world, local, normal, eye, origin (vec3), wind (vec4), front
/// (+1 or -1), time (seconds), life, random, gap or custom1/custom2 (vec4).
/// Gap is the metres from an effect to the opaque scene behind it: a shield
/// glows where it meets the ground by smoothstep over it. It is 1e6 in a
/// lit material, in 2D and in views other than the main camera's.
/// World and eye are relative to the render origin; local.xy is shape UV
/// on effects. Life, random and custom data are zero outside effects.
/// Select components with xyzw or rgba, e.g. world.xz, tex.rgb, tex.a.
#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(untagged)]
pub enum Value<T> {
    Literal(T),
    Reference(String),
}

type Scalar = Value<f32>;
type Uv = Value<[f32; 2]>;
type Color = Value<[f32; 3]>;

#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(rename_all = "lowercase")]
pub enum SampleSource {
    Main,
    Frame,
    Mask,
    Noise,
    Flow,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Node {
    /// UV × scale + offset.
    Transform {
        name: String,
        uv: Uv,
        scale: Uv,
        offset: Uv,
    },
    /// Turns around the centre and radius (one at the side of a unit quad).
    Polar {
        name: String,
        uv: Uv,
    },
    /// Interior mapping for a vertical facade. Each UV tile is a room, U right
    /// as seen from outside, V down. Size is [width, height, depth] in metres.
    /// Sample a straight-on room image at .xy (back wall in the middle half
    /// of each axis); .z is depth from the window (0) to the back wall (1).
    /// .w measures metres to the nearest window edge on the facade, for a
    /// stationary frame mask. Keep the proxy opaque.
    Interior {
        name: String,
        uv: Uv,
        size: Value<[f32; 3]>,
    },
    /// UV + speed × time. Use life instead of time for a lifetime-relative sweep.
    Scroll {
        name: String,
        uv: Uv,
        speed: Uv,
        time: Scalar,
    },
    /// Smooth 2D value noise in [0, 1]. Scale the UV to set frequency.
    Noise {
        name: String,
        uv: Uv,
    },
    /// Smooth 3D value noise in [0, 1). Scale position to set frequency.
    Noise3 {
        name: String,
        position: Value<[f32; 3]>,
        scale: Scalar,
    },
    /// Distance to the nearest Worley cell centre in scaled 3D space.
    Worley {
        name: String,
        position: Value<[f32; 3]>,
        scale: Scalar,
    },
    /// Signed vec2 curl of gradient noise. Feed into distort.offset.
    Curl {
        name: String,
        uv: Uv,
    },
    /// UV + signed vec2 offset × strength.
    Distort {
        name: String,
        uv: Uv,
        offset: Uv,
        strength: Scalar,
    },
    /// RGBA at mip 0. Main (default) reads the base map or effect main
    /// texture, falling back to the surface. On a particle sheet main clamps
    /// atlas UV to the active cell; frame maps cell-local UV (local.xy) into it.
    /// Mask, noise and flow read raw UV from file.effect's matching map or
    /// shaderMaps slot, white if absent or outside effects. Outputs multiply the surface.
    Sample {
        name: String,
        uv: Uv,
        source: Option<SampleSource>,
    },
    /// Scalar band from start to end with inward feathering on both sides.
    Mask {
        name: String,
        value: Scalar,
        start: Scalar,
        end: Scalar,
        feather: Scalar,
    },
    /// Zero at or below amount, one at amount + softness.
    Erode {
        name: String,
        value: Scalar,
        amount: Scalar,
        softness: Scalar,
    },
    Multiply {
        name: String,
        a: Scalar,
        b: Scalar,
    },
    /// Linear RGB interpolation.
    Mix {
        name: String,
        a: Color,
        b: Color,
        factor: Scalar,
    },
    Tint {
        name: String,
        color: Color,
        intensity: Scalar,
    },
}

#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(deny_unknown_fields)]
pub struct Graph {
    /// In evaluation order. Names must be unique; references cannot point forward.
    pub nodes: Vec<Node>,
    /// Linear RGB multiplier on incoming surface colour, including texture and tint.
    pub color: Color,
    /// Multiplier on incoming opacity, clamped to [0, 1].
    pub alpha: Scalar,
    /// Optional positive linear RGB peak per fragment, after texture and tint, before
    /// blending. Above half this value the highlight rolls off without changing hue
    /// or coverage. Omit for unrestricted HDR. Overlapping glows still add together.
    #[serde(rename = "highlightLimit")]
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub highlight_limit: Option<f32>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars", extend("x-og-aliases" = "custom shader, WGSL, shader hooks, ShaderMaterial, onBeforeCompile, lava, magma, molten, slime, metaballs, blobs that merge, liquid metal, raymarching, ray marched surface, signed distance function every frame, animated implicit surface, volumetric smoke, volumetric shader, density function, plasma, energy ball, nebula, tornado, dust devil, portal swirl, painted eyes, blinking eyes, face, eyelid, mouth, decal lines, sharp vector drawing on a model"))]
#[serde(deny_unknown_fields)]
/// Code that draws: what a surface looks like, smoke or a nebula that fills a box (`medium_at`), slime or
/// lava that flows and runs together (`shape_at`), eyes and signs sharp however near (`ink`).
///
/// `og.render.shaderMaterial` gives it to a mesh, `og.render.setMaterialShader` to a material a model has,
/// `shader` in `file.effect` and in a `file.vfx` element to an effect; a sprite takes one too. A typed
/// graph covers patterns, masks and fades. WGSL in hooks mode defines any of these, each returning what
/// it was given to change nothing:
///
/// ```wgsl
/// fn vertex_offset(h: Hook, p: Params) -> vec3<f32>                   // metres, in the world
/// fn surface_color(h: Hook, p: Params, c: vec4<f32>) -> vec4<f32>     // colour and alpha
/// fn surface_normal(h: Hook, p: Params, n: vec3<f32>) -> vec3<f32>
/// fn surface_emissive(h: Hook, p: Params, e: vec3<f32>) -> vec3<f32>
/// fn surface_roughness(h: Hook, p: Params, r: f32) -> f32             // also surface_metalness, surface_ao
/// ```
///
/// An effect's material calls `surface_color` and `surface_emissive` alone, or `medium_at`, which
/// fills a box with smoke, sand, plasma or a nebula instead of drawing a surface:
///
/// ```wgsl
/// fn medium_at(h: Hook, p: Params) -> Medium {
///   let r = length(h.local);                                   // metres from the box's middle, on its own axes
///   let d = max(1.0 - r + fbm3(h.local - vec3f(0.0, h.time, 0.0), 1.5, 3, 7u), 0.0);
///   return Medium(4.0 * d, vec3f(0.6, 0.5, 0.4), vec3f(0.0));  // density a metre, colour, light it gives off a metre
/// }
/// ```
///
/// Give it to an og.EffectMesh whose geometry is a box 1 m a side, scaled to the size it fills, its
/// look `medium`; a particle, a strip or a mesh's material never calls it. The sun, the lamps and
/// what stands in it light, shade and hide it, and the camera can enter; it casts no shadow. (A mini-game
/// host keeps no scene depth: there what stands inside hides all of it behind.) It is
/// asked about 40 times across the box for every pixel: return
/// `Medium(0.0, vec3f(0.0), vec3f(0.0))` early where it is empty, and keep to 3 octaves of noise.
/// It may call what `sdfGeometry`'s `shape` may (`fbm3`, `turn2`, `twist`, `sd_sphere`, ...). Take noise
/// from `fbm3`: it is read from a texture here, several times cheaper than `grad_noise3`, and
/// repeats after 8 of its largest swells.
///
/// A material's (`og.render.shaderMaterial`) may define `shape_at`, the distance to a surface it draws
/// in the place of the mesh, a box: slime that runs together, lava, liquid metal, whatever changes its
/// shape every frame. (One that keeps its shape is cheaper baked: `sdfGeometry` in og api file.model.)
///
/// ```wgsl
/// fn shape_at(h: Hook, p: Params) -> f32 {                     // metres to the surface, below 0 inside
///   let apart = 0.5 + 0.3 * sin(h.time);
///   let a = sd_sphere(h.local - vec3f(apart, 0.0, 0.0), 0.4);  // from the box's middle, on its own axes
///   return join(a, sd_sphere(h.local + vec3f(apart, 0.0, 0.0), 0.4), 0.3);
/// }
/// ```
///
/// Put the material on an og.Mesh whose geometry is a box centred on its origin (`boxGeometry`), just
/// large enough: the surface ends at its walls, and the empty box is paid for as well. The `surface_`
/// hooks see the surface: `h.local` and `h.normal` are its own, `h.uv` is 0. It is lit, casts and takes
/// shadows, hides and is hidden, and the camera can enter the box. It is always opaque, without
/// transmission, sheen or subsurface; skinned and scattered meshes draw the box itself. It is asked 10
/// to 30 times a pixel, twice: far from the surface return a distance without its noise
/// (`if (d > 0.2) { return d - 0.1; }`, the noise being at most 0.1 deep), and put fine grain in
/// `surface_normal`, `surface_color` and `surface_roughness`, which are asked once or twice. A shape
/// with holes or missing slivers returns more than the distance: multiply it by 0.7. It collides with
/// nothing: give the entity spheres or capsules that follow the same numbers.
///
/// Eyes, faces, signs and patterns that stay sharp however near are drawn from outlines instead of a
/// texture, in `surface_color` of a material, an effect or a sprite:
///
/// ```wgsl
/// fn surface_color(h: Hook, p: Params, c: vec4<f32>) -> vec4<f32> {
///   let q = h.uv - 0.5;
///   let open = 0.15 * smoothstep(0.0, 0.08, abs(fract(h.time / 3.0) - 0.5));             // blinks every 3 s
///   let lid = sd_ellipse2(q, vec2f(0.2, max(open, 0.004)));
///   let iris = both(length(q) - 0.09, lid, 0.0);
///   let brow = sd_bezier2(q, vec2f(-0.2, -0.2), vec2f(0.0, -0.3), vec2f(0.2, -0.2)) - 0.012;
///   let white = mix(c.rgb, vec3f(0.9), ink(lid, uv_pixel()));
///   return vec4f(mix(white, vec3f(0.02), ink(min(iris, brow), uv_pixel())), c.a);
/// }
/// ```
///
/// `ink(d, pixel)` is 1 inside an outline `d` away and 0 outside, over one pixel between. `uv_pixel()` is
/// a pixel's width for outlines asked at `h.uv`, `local_pixel()` in metres for ones asked at `h.local`,
/// as on a `shape_at` surface; ask at a place times k and it is k times as wide. On scattered copies and
/// in shadows both are 0 and an outline's edge is hard. Outlines and what joins and cuts them are listed
/// under `sdfGeometry` in og api file.model.
///
/// `h` holds `world`, `local`, `normal`, `uv`,
/// `color`, `time` (seconds), `eye`, `front` (+1 or -1), `origin` and `wind`; `p` the `params` by
/// name. On an effect `color` is the same as `c`, its picture through channel, ramp, tint and
/// erosion, and `local.xy` is the shape's uv, not a place on it: noise without a seam comes from
/// `world + origin`, which stays put as the effect moves. Inside, call `value_noise3(p: vec3<f32>, seed: u32) -> f32` (0 to 1), `hook_texel(uv)`,
/// and on an effect `effect_life()`, `effect_random()`, `effect_gap()` (metres to the scene
/// behind), `effect_custom1()` and `effect_custom2()`.
pub struct Shader {
    /// WGSL (`input.text` reads it from a file), or a typed graph in hooks mode.
    pub code: Code,
    pub mode: Option<Mode>,
    /// Names, reserved identifiers and backend limits are checked by the domain.
    #[serde(default)]
    #[schemars(length(max = og_render_data::MAX_SHADER_PARAMS))]
    pub params: Vec<Param>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(deny_unknown_fields)]
pub struct Post {
    /// WGSL defining fn post(f: PostInput, p: Params) -> vec4<f32>.
    pub code: String,
    #[serde(default)]
    #[schemars(length(max = og_render_data::MAX_SHADER_PARAMS))]
    pub params: Vec<Param>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(deny_unknown_fields)]
pub struct UiMaterial {
    /// WGSL defining fn material(m: MaterialInput, p: Params) -> vec4<f32>.
    pub code: String,
    #[serde(default)]
    #[schemars(length(max = og_draw::ui::UI_MATERIAL_PARAMS))]
    pub params: Vec<Param>,
}

schema!(Shader, Post, UiMaterial);
