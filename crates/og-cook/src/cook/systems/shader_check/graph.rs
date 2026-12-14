//! Lower each node once, in declaration order, using only the shared
//! hook contract and the noise library present in every target module.
use super::input::{Graph, Node, SampleSource, Value};
use og_render_data::{
    ParamKind::{self, *},
    ShaderParam,
};
use std::collections::BTreeMap;
use std::fmt::Write;

const POLAR: &str = "fn graph_polar(uv: vec2<f32>) -> vec2<f32> {
  let d = uv - vec2<f32>(0.5);
  if (all(d == vec2<f32>(0.0))) { return vec2<f32>(0.0); }
  return vec2<f32>(atan2(d.y, d.x) / 6.2831853 + 0.5, 2.0 * length(d));
}
";

// Trace from the window into a unit box. The horizontal normal follows each
// wall of a rotated proxy. Project the exit point back into the room photo.
const INTERIOR: &str = "fn graph_interior(h: Hook, uv: vec2<f32>, size: vec3<f32>) -> vec4<f32> {
  let window = fract(uv);
  let n = h.normal.xz / max(length(h.normal.xz), 1e-6);
  let ray = h.world - h.eye;
  let inward = -dot(ray.xz, n);
  if (inward <= 0.0 || any(size <= vec3<f32>(0.0))) { return vec4<f32>(window, 0.0, 0.0); }
  let d = vec3<f32>(dot(ray.xz, vec2<f32>(n.y, -n.x)), -ray.y, inward) / size;
  let edge = select(window, 1.0 - window, d.xy > vec2<f32>(0.0));
  let back = 1.0 / d.z;
  let speed = abs(d.xy);
  let moving = speed > vec2<f32>(0.0);
  let sides = select(vec2<f32>(back), edge / select(vec2<f32>(1.0), speed, moving), moving);
  let hit = vec3<f32>(window, 0.0) + d * min(back, min(sides.x, sides.y));
  let border = min(window, 1.0 - window) * size.xy;
  return vec4<f32>(0.5 + (hit.xy - 0.5) / (1.0 + hit.z), hit.z, min(border.x, border.y));
}
";

#[derive(Default)]
struct Symbols(BTreeMap<String, (ParamKind, String)>);

impl Symbols {
    fn bind(&mut self, name: &str, kind: ParamKind, expr: String) -> Result<(), String> {
        if name.trim().is_empty() || name.contains('.') {
            return Err(format!("invalid shader graph name '{name}'"));
        }
        if self.0.insert(name.into(), (kind, expr)).is_some() {
            return Err(format!("duplicate shader graph name '{name}'"));
        }
        Ok(())
    }

    fn reference(&self, name: &str, expected: ParamKind) -> Result<String, String> {
        let (base, component) = name.split_once('.').unwrap_or((name, ""));
        let (kind, expr) = self
            .0
            .get(base)
            .ok_or_else(|| format!("unknown or forward shader graph reference '{name}'"))?;
        let (actual, expr) = if base == name {
            (*kind, expr.clone())
        } else {
            let valid = *kind != Float
                && (1..=4).contains(&component.len())
                && ["xyzw", "rgba"]
                    .iter()
                    .any(|set| component.chars().all(|c| set[..kind.count()].contains(c)));
            if !valid {
                return Err(format!(
                    "invalid component '{name}' for {kind:?}; select 1–4 available vector components using either xyzw or rgba"
                ));
            }
            let width = [Float, Vec2, Vec3, Vec4][component.len() - 1];
            (width, format!("{expr}.{component}"))
        };
        if actual != expected {
            let hint = match (actual, expected) {
                (Vec4, Vec3) => "; select .rgb for color",
                (Vec4, Float) => "; select one component, e.g. .a for alpha",
                (Vec3 | Vec4, Vec2) => "; select two components, e.g. .xy",
                _ => "",
            };
            return Err(format!(
                "shader graph reference '{name}' expects {expected:?}, got {actual:?}{hint}"
            ));
        }
        Ok(expr)
    }

    fn scalar(&self, input: Value<f32>) -> Result<String, String> {
        match input {
            Value::Literal(x) => Ok(format!("{x:?}f")),
            Value::Reference(name) => self.reference(&name, Float),
        }
    }

    fn uv(&self, input: Value<[f32; 2]>) -> Result<String, String> {
        match input {
            Value::Literal([x, y]) => Ok(format!("vec2<f32>({x:?}, {y:?})")),
            Value::Reference(name) => self.reference(&name, Vec2),
        }
    }

    fn vec3(&self, input: Value<[f32; 3]>) -> Result<String, String> {
        match input {
            Value::Literal([r, g, b]) => Ok(format!("vec3<f32>({r:?}, {g:?}, {b:?})")),
            Value::Reference(name) => self.reference(&name, Vec3),
        }
    }

    fn node(&self, node: Node) -> Result<(String, ParamKind, String), String> {
        Ok(match node {
            Node::Transform {
                name,
                uv,
                scale,
                offset,
            } => (
                name,
                Vec2,
                format!(
                    "{} * {} + {}",
                    self.uv(uv)?,
                    self.uv(scale)?,
                    self.uv(offset)?
                ),
            ),
            Node::Polar { name, uv } => (name, Vec2, format!("graph_polar({})", self.uv(uv)?)),
            Node::Interior { name, uv, size } => {
                if let Value::Literal(dims) = &size
                    && dims.iter().any(|&v| v <= 0.0)
                {
                    return Err("interior size requires positive width, height and depth".into());
                }
                (
                    name,
                    Vec4,
                    format!("graph_interior(h, {}, {})", self.uv(uv)?, self.vec3(size)?),
                )
            }
            Node::Scroll {
                name,
                uv,
                speed,
                time,
            }
            | Node::Distort {
                name,
                uv,
                offset: speed,
                strength: time,
            } => (
                name,
                Vec2,
                format!(
                    "{} + {} * {}",
                    self.uv(uv)?,
                    self.uv(speed)?,
                    self.scalar(time)?
                ),
            ),
            Node::Sample { name, uv, source } => {
                let sampler = match source.unwrap_or(SampleSource::Main) {
                    SampleSource::Main => "hook_texel",
                    SampleSource::Frame => "hook_frame_texel",
                    SampleSource::Mask => "hook_mask_texel",
                    SampleSource::Noise => "hook_noise_texel",
                    SampleSource::Flow => "hook_flow_texel",
                };
                (name, Vec4, format!("{sampler}({})", self.uv(uv)?))
            }
            Node::Noise { name, uv } => (name, Float, format!("value_noise2({}, 0)", self.uv(uv)?)),
            Node::Curl { name, uv } => (name, Vec2, format!("grad_curl2({}, 0u)", self.uv(uv)?)),
            Node::Noise3 {
                name,
                position,
                scale,
            } => (
                name,
                Float,
                format!(
                    "value_noise3({} * {}, 0u)",
                    self.vec3(position)?,
                    self.scalar(scale)?
                ),
            ),
            Node::Worley {
                name,
                position,
                scale,
            } => (
                name,
                Float,
                format!(
                    "worley3_periodic({} * {}, vec3<i32>(0), 0u)",
                    self.vec3(position)?,
                    self.scalar(scale)?
                ),
            ),
            Node::Mask {
                name,
                value,
                start,
                end,
                feather,
            } => {
                let x = self.scalar(value)?;
                let start = self.scalar(start)?;
                let end = self.scalar(end)?;
                let width = self.scalar(feather)?;
                (
                    name,
                    Float,
                    format!("smoothstep(0.0, max({width}, 1e-6), min({x} - {start}, {end} - {x}))"),
                )
            }
            Node::Erode {
                name,
                value,
                amount,
                softness,
            } => {
                let x = self.scalar(value)?;
                let amount = self.scalar(amount)?;
                let width = self.scalar(softness)?;
                (
                    name,
                    Float,
                    format!("smoothstep(0.0, max({width}, 1e-6), {x} - {amount})"),
                )
            }
            Node::Multiply { name, a, b } => (
                name,
                Float,
                format!("{} * {}", self.scalar(a)?, self.scalar(b)?),
            ),
            Node::Mix { name, a, b, factor } => (
                name,
                Vec3,
                format!(
                    "mix({}, {}, {})",
                    self.vec3(a)?,
                    self.vec3(b)?,
                    self.scalar(factor)?
                ),
            ),
            Node::Tint {
                name,
                color,
                intensity,
            } => (
                name,
                Vec3,
                format!("{} * {}", self.vec3(color)?, self.scalar(intensity)?),
            ),
        })
    }
}

pub(super) fn compile(graph: Graph, params: &[ShaderParam]) -> Result<String, String> {
    let mut symbols = Symbols::default();
    for (name, kind, expr) in [
        ("uv", Vec2, "h.uv"),
        ("world", Vec3, "h.world"),
        ("local", Vec3, "h.local"),
        ("normal", Vec3, "h.normal"),
        ("eye", Vec3, "h.eye"),
        ("origin", Vec3, "h.origin"),
        ("wind", Vec4, "h.wind"),
        ("front", Float, "h.front"),
        ("time", Float, "h.time"),
        ("life", Float, "effect_life()"),
        ("random", Float, "effect_random()"),
        ("custom1", Vec4, "effect_custom1()"),
        ("custom2", Vec4, "effect_custom2()"),
    ] {
        symbols.bind(name, kind, expr.into())?;
    }
    for p in params {
        symbols.bind(&p.name, p.kind, format!("p.{}", p.name))?;
    }
    let mut code = String::new();
    if graph.nodes.iter().any(|n| matches!(n, Node::Polar { .. })) {
        code.push_str(POLAR);
    }
    if graph
        .nodes
        .iter()
        .any(|n| matches!(n, Node::Interior { .. }))
    {
        code.push_str(INTERIOR);
    }
    code.push_str("fn surface_color(h: Hook, p: Params, c: vec4<f32>) -> vec4<f32> {\n");
    for (i, node) in graph.nodes.into_iter().enumerate() {
        let (name, kind, expr) = symbols.node(node).map_err(|e| format!("nodes[{i}]: {e}"))?;
        let local = format!("node{i}");
        writeln!(code, "  let {local} = {expr};").unwrap();
        symbols
            .bind(&name, kind, local)
            .map_err(|e| format!("nodes[{i}]: {e}"))?;
    }
    let color = symbols
        .vec3(graph.color)
        .map_err(|e| format!("color: {e}"))?;
    let alpha = symbols
        .scalar(graph.alpha)
        .map_err(|e| format!("alpha: {e}"))?;
    let output = format!("c * vec4<f32>({color}, clamp({alpha}, 0.0, 1.0))");
    if let Some(limit) = graph.highlight_limit {
        let knee = limit * 0.5;
        if !knee.is_normal() || knee <= 0.0 {
            return Err("highlightLimit must be a positive finite RGB peak".into());
        }
        // Peak p above k maps to 2k - k²/p, with unit slope at the join.
        // Divide by p before scaling RGB so bright channels never clip separately.
        writeln!(
            code,
            "  let shaded = {output};
  let knee = {knee:?}f;
  let peak = max(shaded.r, max(shaded.g, shaded.b));
  let ratio = knee / max(knee, peak);
  return vec4<f32>(shaded.rgb * (ratio * (2.0 - ratio)), shaded.a);
}}"
        )
        .unwrap();
    } else {
        writeln!(code, "  return {output};\n}}").unwrap();
    }
    Ok(code)
}
