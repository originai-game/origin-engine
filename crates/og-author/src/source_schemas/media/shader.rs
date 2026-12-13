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
/// uv, time, life, random, custom1 or custom2. Vector components use .x/y/z/w.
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
}

#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(deny_unknown_fields)]
pub struct Shader {
    /// WGSL (including input.text), or a typed graph in hooks mode.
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
