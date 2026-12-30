//! Material shader hooks (the E5 round): a [`MaterialShader`] is a WGSL
//! snippet that defines any of nine fixed hooks of the lit shader, with
//! uniforms it declares. A material given the shader draws with a pipeline
//! built from the lit shader and the snippet; every other material keeps
//! the built-in hooks (identities, so its frames are unchanged).
//!
//! ```wgsl
//! // Every hook sees the fragment (or vertex) and the shader's parameters.
//! struct Hook { world: vec3<f32>, local: vec3<f32>, normal: vec3<f32>,
//!               uv: vec2<f32>, color: vec4<f32>, time: f32, eye: vec3<f32>,
//!               front: f32, origin: vec3<f32>, wind: vec4<f32> }
//! fn vertex_offset(h: Hook, p: Params) -> vec3<f32>                // world-space offset (0)
//! fn surface_color(h: Hook, p: Params, c: vec4<f32>) -> vec4<f32>  // base colour and alpha (c)
//! fn surface_normal(h: Hook, p: Params, n: vec3<f32>) -> vec3<f32> // world normal (n)
//! fn surface_emissive(h: Hook, p: Params, e: vec3<f32>) -> vec3<f32> // emitted light (e)
//! fn surface_roughness(h: Hook, p: Params, r: f32) -> f32          // roughness in 0.04..1 (r)
//! fn surface_metalness(h: Hook, p: Params, m: f32) -> f32          // metalness in 0..1 (m)
//! fn surface_ao(h: Hook, p: Params, ao: f32) -> f32                // ambient occlusion in 0..1 (ao)
//! fn medium_at(h: Hook, p: Params) -> Medium                       // what fills an effect mesh's unit box (nothing)
//! fn shape_at(h: Hook, p: Params) -> f32                           // distance to the surface drawn in the mesh's box in the mesh's place (shape.wgsl)
//! fn hook_texel(uv: vec2<f32>) -> vec4<f32> // base or effect texture, constrained to the current sheet cell
//! fn hook_frame_texel(uv: vec2<f32>) -> vec4<f32> // UV in the current cell
//! fn hook_mask_texel(uv: vec2<f32>) -> vec4<f32> // also hook_noise_texel and hook_flow_texel
//! fn hook_interior(h: Hook, uv: vec2<f32>, size: vec3<f32>) -> vec4<f32> // room UV, depth, metres to frame
//! ```
//!
//! `Params` holds the declared parameters by name (`p.amount`), at most
//! [`MAX_SHADER_PARAMS`], read from the material's uniform; `h.time` is the
//! scene clock in seconds; `h.eye` the camera's position (in the shadow
//! passes the origin: no view there); `h.origin` where the zero of `world`
//! and `eye` is in the world (the render origin, `origin.rs`: zero until
//! the camera is kilometres from the world's zero; add it for a pattern
//! laid in the world); `h.front` +1 on a triangle's front face and -1
//! on its back (three.js's `gl_FrontFacing`; the lit normal `n` is already turned
//! towards the eye, which differs from it for normals bent away from the face); `h.wind` og.Wind as the
//! frame draws it (`foliage::FoliageWind`'s first row, which every pass already has): xyz where it
//! blows (horizontal, normalised), w its lean per metre of height (0.05 for each m/s of og.Wind's speed, 0 in still air), the previous drawn frame's
//! where the prepass evaluates the previous position. An alpha below the material's `alphaTest`
//! discards the fragment (a dissolve). A material without one, whose shader
//! has no `discard` of its own, is solid: the GPU tests its depth before it
//! shades it. The prepass cuts by the lit pass's `c`; the shadows by one
//! without the season's and the instance's tint, so where an alpha follows
//! `c.rgb` they part from it. The hooks apply to static and
//! skinned meshes alike, and the shadow passes and the depth prepass see
//! the mesh where `vertex_offset` moved it and cut where `surface_color`'s
//! alpha falls below the alpha test (the shadow shader is built with the
//! same hooks, `shadow_source`). The prepass evaluates `vertex_offset` again
//! with the previous drawn frame's parameters, position and clock for motion
//! vectors; unchanged parameters settle on the next frame even when no tick
//! advances. `og-cook` compiles every shader asset with naga
//! (WGSL, SPIR-V, MSL and HLSL) and refuses the asset
//! with naga's message when it does not.

/// The most parameters a shader declares.
pub const MAX_SHADER_PARAMS: usize = 8;

/// The hooks a snippet may define, in the order the module documentation
/// lists them.
pub const SHADER_HOOKS: [&str; 9] = [
    "vertex_offset",
    "surface_color",
    "surface_normal",
    "surface_emissive",
    "surface_roughness",
    "surface_metalness",
    "surface_ao",
    "medium_at",
    "shape_at",
];

/// A parameter's WGSL type.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ParamKind {
    Float,
    Vec2,
    Vec3,
    /// A vec4; also a linear rgba colour.
    Vec4,
}

impl ParamKind {
    pub fn wgsl(self) -> &'static str {
        match self {
            ParamKind::Float => "f32",
            ParamKind::Vec2 => "vec2<f32>",
            ParamKind::Vec3 => "vec3<f32>",
            ParamKind::Vec4 => "vec4<f32>",
        }
    }

    /// How many numbers it takes.
    pub fn count(self) -> usize {
        match self {
            ParamKind::Float => 1,
            ParamKind::Vec2 => 2,
            ParamKind::Vec3 => 3,
            ParamKind::Vec4 => 4,
        }
    }

    fn swizzle(self) -> &'static str {
        match self {
            ParamKind::Float => ".x",
            ParamKind::Vec2 => ".xy",
            ParamKind::Vec3 => ".xyz",
            ParamKind::Vec4 => "",
        }
    }
}

/// A declared uniform: its name in `Params`, its type, its default.
#[derive(Clone, Debug, PartialEq)]
pub struct ShaderParam {
    pub name: String,
    pub kind: ParamKind,
    pub default: [f32; 4],
}

/// A material shader. See the module documentation.
#[derive(Clone, Debug, PartialEq)]
pub struct MaterialShader {
    pub name: String,
    /// The WGSL that defines the hooks (and any helpers they call), or a
    /// full shader's `vertex` and `fragment` entries (`custom.rs`).
    pub code: String,
    pub params: Vec<ShaderParam>,
    /// Hooks of the built-in lit shader, or a full shader (`custom.rs`).
    pub mode: ShaderMode,
}

/// How a material shader's code is used.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ShaderMode {
    /// The four hooks of the built-in lit shader (this module).
    #[default]
    Hooks,
    /// Full `vertex` and `fragment` entries over the binding contract of
    /// `custom.rs`; `lit`: the surface they return is lit by the frame's
    /// lights, else its colour is drawn as returned.
    Full { lit: bool },
    /// The hooks of the sprite shader only (`sprite_hooks.rs`): the code
    /// may also call `sprite_texel(uv)`, the sprite's texture at `uv`
    /// (distortion, chromatic splits). A mesh given one draws plain.
    Sprite,
}

impl MaterialShader {
    /// The parameter slots with their defaults.
    pub fn defaults(&self) -> [[f32; 4]; MAX_SHADER_PARAMS] {
        let mut out = [[0.0; 4]; MAX_SHADER_PARAMS];
        for (slot, p) in out.iter_mut().zip(&self.params) {
            *slot = p.default;
        }
        out
    }

    /// The index of parameter `name`.
    pub fn param(&self, name: &str) -> Option<(usize, ParamKind)> {
        self.params
            .iter()
            .position(|p| p.name == name)
            .map(|i| (i, self.params[i].kind))
    }

    /// Checks what can be checked without compiling: parameter names and
    /// count, and that the code defines at least one hook.
    pub fn check(&self) -> Result<(), String> {
        if self.params.len() > MAX_SHADER_PARAMS {
            return Err(format!(
                "{} parameters (at most {MAX_SHADER_PARAMS})",
                self.params.len()
            ));
        }
        for (i, p) in self.params.iter().enumerate() {
            let ok = p
                .name
                .chars()
                .next()
                .is_some_and(|c| c.is_ascii_alphabetic())
                && p.name
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_');
            if !ok {
                return Err(format!(
                    "parameter '{}' is not a name (a letter, then letters, digits and _)",
                    p.name
                ));
            }
            if self.params[..i].iter().any(|q| q.name == p.name) {
                return Err(format!("parameter '{}' is declared twice", p.name));
            }
        }
        if let ShaderMode::Full { .. } = self.mode {
            if !["vertex", "fragment"]
                .iter()
                .any(|h| defines(&self.code, h))
            {
                return Err("a full shader defines neither `vertex` nor `fragment`".into());
            }
            return Ok(());
        }
        if !SHADER_HOOKS.iter().any(|h| defines(&self.code, h)) {
            return Err(format!(
                "the code defines none of the hooks ({})",
                SHADER_HOOKS.join(", ")
            ));
        }
        Ok(())
    }

    /// Whether it draws a surface of its own in the mesh's box (`shape_at`),
    /// opaque and lit as a standard material.
    pub fn draws_shape(&self) -> bool {
        self.mode == ShaderMode::Hooks && defines(&self.code, "shape_at")
    }

    /// The hooks section of the lit shader for this snippet.
    pub fn hooks_wgsl(&self) -> String {
        hooks_section(&self.params, &self.code)
    }
}

/// Whether `code` defines function `name`.
pub fn defines(code: &str, name: &str) -> bool {
    code.match_indices(name).any(|(i, _)| {
        let before = code[..i].trim_end();
        let after = code[i + name.len()..].trim_start();
        before.ends_with("fn")
            && before[..before.len() - 2]
                .chars()
                .last()
                .is_none_or(|c| !c.is_ascii_alphanumeric() && c != '_')
            && after.starts_with('(')
    })
}

const HOOK_STRUCT: &str = "// What fills a place of an effect mesh's box (`medium_at`).
struct Medium {
  density: f32,
  color: vec3<f32>,
  glow: vec3<f32>,
};
struct Hook {
  world: vec3<f32>,
  local: vec3<f32>,
  normal: vec3<f32>,
  uv: vec2<f32>,
  color: vec4<f32>,
  time: f32,
  eye: vec3<f32>,
  front: f32,
  origin: vec3<f32>,
  wind: vec4<f32>,
};
// The fragment's facing (+1 front, -1 back), set by the fragment entry points
// that know it; 1 elsewhere (vertex stages, shadow passes).
var<private> hook_front: f32 = 1.0;
// Parallel views supply one ray for the whole draw. No view in shadow passes.
var<private> hook_parallel_ray: vec3<f32>;
// An effect material's inputs (effect.rs), set before its hook runs: the
// surface's life (0 to 1) and random value (0 to 1), and its custom data.
// 0 in a lit material and a sprite.
var<private> hook_effect: vec2<f32>;
var<private> hook_custom1: vec4<f32>;
var<private> hook_custom2: vec4<f32>;
// How far behind an effect's fragment the scene stands, set as the above.
var<private> hook_gap: f32 = 1e6;
// A pixel's width at the fragment, in the uv and in the local axes (metres):
// 0 where no hook's colour is seen. Taken before a hook runs, which may not
// take a derivative itself inside a branch.
var<private> hook_pixel: vec2<f32>;
fn hook_measure(uv_dx: vec2<f32>, uv_dy: vec2<f32>, dx: vec3<f32>, dy: vec3<f32>) {
  hook_pixel = sqrt(vec2<f32>(abs(uv_dx.x * uv_dy.y - uv_dx.y * uv_dy.x), length(cross(dx, dy))));
}
fn effect_life() -> f32 { return hook_effect.x; }
// Metres along the view from the fragment to the opaque scene behind it (a
// shield's glow where it meets the ground): 1e6 in a lit material, in 2D and
// in a view without the scene's depth.
fn effect_gap() -> f32 { return hook_gap; }
fn effect_random() -> f32 { return hook_effect.y; }
fn effect_custom1() -> vec4<f32> { return hook_custom1; }
fn effect_custom2() -> vec4<f32> { return hook_custom2; }
";

/// What a hook draws lines and patches with, beside the shape functions.
const INK: [(&str, &str); 3] = [
    (
        "ink",
        "// 1 inside an outline `d` away, 0 outside, over a pixel `pixel` wide between.
fn ink(d: f32, pixel: f32) -> f32 { return clamp(0.5 - d / max(pixel, 1e-9), 0.0, 1.0); }\n",
    ),
    (
        "uv_pixel",
        "fn uv_pixel() -> f32 { return hook_pixel.x; }\n",
    ),
    (
        "local_pixel",
        "fn local_pixel() -> f32 { return hook_pixel.y; }\n",
    ),
];

/// Whether `code` calls a function of shapes.wgsl it does not define.
fn calls_shapes(code: &str) -> bool {
    wgsl!("shapes.wgsl")
        .lines()
        .filter_map(|l| l.strip_prefix("fn ")?.split_once('('))
        .any(|(name, _)| calls(code, name) && !defines(code, name))
}

/// Whether `code` has a call of `name`, or its definition.
fn calls(code: &str, name: &str) -> bool {
    code.match_indices(name).any(|(at, _)| {
        !code[..at].ends_with(|c: char| c.is_ascii_alphanumeric() || c == '_' || c == '.')
            && code[at + name.len()..].trim_start().starts_with('(')
    })
}

const DEFAULT_HOOKS: [&str; 8] = [
    "fn vertex_offset(h: Hook, p: Params) -> vec3<f32> { return vec3<f32>(0.0); }\n",
    "fn surface_color(h: Hook, p: Params, c: vec4<f32>) -> vec4<f32> { return c; }\n",
    "fn surface_normal(h: Hook, p: Params, n: vec3<f32>) -> vec3<f32> { return n; }\n",
    "fn surface_emissive(h: Hook, p: Params, e: vec3<f32>) -> vec3<f32> { return e; }\n",
    "fn surface_roughness(h: Hook, p: Params, r: f32) -> f32 { return r; }\n",
    "fn surface_metalness(h: Hook, p: Params, m: f32) -> f32 { return m; }\n",
    "fn surface_ao(h: Hook, p: Params, ao: f32) -> f32 { return ao; }\n",
    "fn medium_at(h: Hook, p: Params) -> Medium { return Medium(0.0, vec3<f32>(1.0), vec3<f32>(0.0)); }\n",
];

/// The `Hook` and `Params` structs, `shader_params()`, the snippet, the
/// built-in hooks it leaves out and the lit vertex stage's `moved_clip`.
/// Placed after material.wgsl (it reads `material.custom`, and the previous
/// parameters only in the frame `material.stamp` names: `params_moved`,
/// frame.wgsl, false in the casters' shadow_pass.wgsl; engine s100).
pub fn hooks_section(params: &[ShaderParam], code: &str) -> String {
    section(params, code, code)
}

/// [`hooks_section`] of the hooks `code`, in a module whose colour is
/// `shading`'s: a full shader's, which has no hooks (custom.rs).
pub(crate) fn section(params: &[ShaderParam], code: &str, shading: &str) -> String {
    let mut s = hook_functions_from(
        params,
        code,
        "material.custom",
        Some(("material.previous_custom", "params_moved(material.stamp.x)")),
    );
    // The prepass asks for a snippet's colour whatever it cuts (pbr_prepass.wgsl).
    s.push_str(&format!(
        "const HOOKS_COLOR: bool = {};\n",
        defines(code, "surface_color")
    ));
    s.push_str(if defines(code, "vertex_offset") {
        MOVED_CLIP_OFFSET
    } else {
        MOVED_CLIP
    });
    s.push_str(&format!(
        "// Whether the colour here may differ from the last frame's though nothing moved:
// the shader reads the clock, the material was written in this frame, or a map
// of its is drawn anew each frame. The temporal resolve then looks for what is
// new before it trusts its history (reactive.wgsl `colour_news`).
fn colour_moves() -> bool {{
  return {} || params_moved(material.stamp.x) || (u32(material.flags.w) & 8192u) != 0u;
}}\n",
        reads_clock(shading)
    ));
    s
}

/// Whether `code` reads a clock (`h.time`, `frame.time`) anywhere but in
/// `vertex_offset`, whose motion the prepass draws.
fn reads_clock(code: &str) -> bool {
    let reads = |code: &str| {
        code.match_indices(".time").any(|(i, m)| {
            !code[i + m.len()..].starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_')
        })
    };
    let Some(start) = code.find("fn vertex_offset") else {
        return reads(code);
    };
    let mut depth = 0;
    let end = code[start..]
        .char_indices()
        .find(|&(_, c)| {
            depth += i32::from(c == '{') - i32::from(c == '}');
            c == '}' && depth == 0
        })
        .map_or(code.len(), |(i, _)| start + i);
    reads(&code[..start]) || reads(&code[end..])
}

/// The hook functions of a module that declares a `material` uniform with
/// `custom` and draws no motion (the sprite module, `sprite_hooks.rs`):
/// [`hooks_section`]'s without `moved_clip`, its previous parameters the
/// current ones.
pub fn hook_functions(params: &[ShaderParam], code: &str) -> String {
    hook_functions_from(params, code, "material.custom", None)
}

/// The one hook contract every kind of draw takes (lit materials, sprites,
/// effect materials): the `Hook` and `Params` structs, the effect inputs,
/// `shader_params()` reading `Params` from the array `current`,
/// `previous_shader_params()` from the array of `previous` where its
/// condition holds (the frame they changed in) and from `current` elsewhere
/// (without `previous`, always: a draw without motion), the snippet and
/// the built-in hooks it leaves out. An effect draw reads its entry's
/// parameters (`effect.rs`).
pub fn hook_functions_from(
    params: &[ShaderParam],
    code: &str,
    current: &str,
    previous: Option<(&str, &str)>,
) -> String {
    let mut s = String::from("// Material shader hooks (hooks.rs).\n");
    s.push_str(HOOK_STRUCT);
    if code.contains("hook_interior") && !defines(code, "hook_interior") {
        s.push_str(wgsl!("interior.wgsl"));
    }
    if defines(code, "medium_at") || defines(code, "shape_at") || calls_shapes(code) {
        // An effect marches it through a function that asks for noise at
        // every step, and the noise worked out is most of such a function.
        s.push_str(if current == "effect.params" {
            concat!(wgsl!("shapes.wgsl"), wgsl!("effect_noise.wgsl"))
        } else {
            crate::SHAPES_WGSL
        });
    }
    // Use the draw's existing texture and sampler. Emit only on demand:
    // array-map and full shader modules reuse the default hooks without
    // the standard texture_2d bindings.
    let base = if previous.is_none() {
        "sprite_texel(uv)"
    } else {
        "textureSampleLevel(base_color_tex, material_sampler, uv, 0.0)"
    };
    let white = "vec4<f32>(1.0)";
    for (name, effect, other) in [
        ("hook_texel", "effect_texel(uv, false, sprite_tex)", base),
        (
            "hook_frame_texel",
            "effect_texel(uv, true, sprite_tex)",
            base,
        ),
        (
            "hook_mask_texel",
            "textureSampleLevel(effect_mask, effect_sampler, uv, 0.0)",
            white,
        ),
        (
            "hook_noise_texel",
            "textureSampleLevel(effect_noise, effect_sampler, uv, 0.0)",
            white,
        ),
        (
            "hook_flow_texel",
            "textureSampleLevel(effect_flow, effect_sampler, uv, 0.0)",
            white,
        ),
    ] {
        if code.contains(name) && !defines(code, name) {
            let sample = if current == "effect.params" {
                effect
            } else {
                other
            };
            s.push_str(&format!(
                "fn {name}(uv: vec2<f32>) -> vec4<f32> {{ return {sample}; }}\n"
            ));
        }
    }
    for (name, wgsl) in INK {
        if calls(code, name) && !defines(code, name) {
            s.push_str(wgsl);
        }
    }
    s.push_str("struct Params {\n");
    if params.is_empty() {
        s.push_str("  unused: f32,\n");
    }
    for p in params {
        s.push_str(&format!("  {}: {},\n", p.name, p.kind.wgsl()));
    }
    s.push_str("};\n");
    s.push_str("fn shader_params() -> Params {\n  var p: Params;\n");
    for (i, p) in params.iter().enumerate() {
        s.push_str(&format!(
            "  p.{} = {current}[{i}]{};\n",
            p.name,
            p.kind.swizzle()
        ));
    }
    s.push_str("  return p;\n}\n");
    match previous {
        Some((field, moved)) if !params.is_empty() => {
            s.push_str(&format!(
                "fn previous_shader_params() -> Params {{\n  var p: Params;\n  let moved = {moved};\n"
            ));
            for (i, p) in params.iter().enumerate() {
                s.push_str(&format!(
                    "  p.{} = select({current}[{i}], {field}[{i}], moved){};\n",
                    p.name,
                    p.kind.swizzle()
                ));
            }
            s.push_str("  return p;\n}\n");
        }
        _ => s.push_str("fn previous_shader_params() -> Params {\n  return shader_params();\n}\n"),
    }
    s.push_str(code);
    s.push('\n');
    for (name, default) in SHADER_HOOKS.iter().zip(DEFAULT_HOOKS) {
        if !defines(code, name) {
            s.push_str(default);
        }
    }
    s
}

/// `moved_clip`: how the lit vertex stage projects the point a material's
/// `vertex_offset` moved (pbr.wgsl `lit_place`). Without an offset the
/// point is the instance matrix's, projected with `mul_point`
/// (instance.wgsl); moved by an offset, its xyz are later values than its
/// w, and the plain product orders the sum as before the instance matrix
/// had a literal fourth row. Either way a lit vertex lands where the full
/// 4x4 put it, bit for bit.
const MOVED_CLIP: &str =
    "fn moved_clip(m: mat4x4<f32>, p: vec4<f32>) -> vec4<f32> { return mul_point(m, p); }\n";
const MOVED_CLIP_OFFSET: &str =
    "fn moved_clip(m: mat4x4<f32>, p: vec4<f32>) -> vec4<f32> { return m * p; }\n";

/// The built-in hooks (identities).
pub fn default_hooks() -> String {
    hooks_section(&[], "")
}

/// The sprite shader module's source with `shader`'s hooks, as the
/// renderer compiles it for sprites drawn with it (`sprite_hooks.rs`). The
/// cook validates a `mode sprite` shader with this.
pub fn sprite_module_source(shader: &MaterialShader) -> String {
    crate::sprite_hooks::source(shader)
}

/// The lit shader module's source with `hooks`, as the renderer compiles
/// it. The cook validates shader assets with this.
pub fn lit_module_source(shader: &MaterialShader) -> String {
    if let ShaderMode::Full { lit } = shader.mode {
        return crate::custom::lit_source(shader, lit);
    }
    crate::lit_source(&shader.hooks_wgsl())
}

/// [`lit_module_source`] for the physical lit shader (`physical.rs`), which
/// a physical material with a material shader draws with.
pub fn physical_module_source(shader: &MaterialShader) -> String {
    // A full shader draws a physical material with its own entries.
    if let ShaderMode::Full { .. } = shader.mode {
        return lit_module_source(shader);
    }
    crate::physical_source(&shader.hooks_wgsl())
}

/// The shadow casters' module with `shader`'s hooks (vertex_offset and
/// surface_color cut the shadow as they cut the lit pass): what every
/// cascade, spot, cube-face and paraboloid pass draws casters with.
pub fn shadow_module_source(shader: &MaterialShader) -> String {
    if let ShaderMode::Full { .. } = shader.mode {
        return crate::custom::shadow_source(shader);
    }
    crate::shadow_source(&shader.hooks_wgsl())
}

/// Check `file.effect` shaders against the real effect bindings, noise
/// library and fragment hook calls, without any lit-material-only symbols.
pub fn effect_hook_module_source(shader: &MaterialShader) -> String {
    let mut s = String::from(crate::FRAME_WGSL);
    s.push_str("@group(1) @binding(0) var sprite_tex: texture_2d<f32>;\n");
    s.push_str(wgsl!("effect.wgsl"));
    s.push_str(&hook_functions_from(
        &shader.params,
        &shader.code,
        "effect.params",
        None,
    ));
    s.push_str(
        "\n@fragment fn fs_effect_hook_check(@builtin(front_facing) front: bool) -> @location(0) vec4<f32> {\n\
           var f: EffectFragment;\n\
           f.front = select(-1.0, 1.0, front);\n\
           var h: Hook;\n\
           let m = medium_at(h, shader_params());\n\
           return effect_shade(f, sprite_tex) + vec4<f32>(m.color * m.density + m.glow, 0.0);\n\
         }\n",
    );
    s
}
