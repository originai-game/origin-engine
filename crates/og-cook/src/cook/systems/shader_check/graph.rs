//! Lower each node once, in declaration order. Only hook inputs exist in
//! every target module; in particular effects can't call lit noise helpers.
use super::input::{Graph, Node, Value};
use og_render_data::{
    ParamKind::{self, *},
    ShaderParam,
};
use std::collections::BTreeMap;
use std::fmt::Write;

const NOISE: &str = "fn graph_hash(cell: vec2<f32>) -> f32 {
  let q = fract(cell.xyx * vec3<f32>(0.1031, 0.1030, 0.0973));
  let r = q + vec3<f32>(dot(q, q.yzx + vec3<f32>(33.33)));
  return fract((r.x + r.y) * r.z);
}
fn graph_noise(uv: vec2<f32>) -> f32 {
  let cell = floor(uv);
  let f = fract(uv);
  let t = f * f * (vec2<f32>(3.0) - 2.0 * f);
  let a = mix(graph_hash(cell), graph_hash(cell + vec2<f32>(1.0, 0.0)), t.x);
  let b = mix(graph_hash(cell + vec2<f32>(0.0, 1.0)), graph_hash(cell + vec2<f32>(1.0)), t.x);
  return mix(a, b, t.y);
}
";

const POLAR: &str = "fn graph_polar(uv: vec2<f32>) -> vec2<f32> {
  let d = uv - vec2<f32>(0.5);
  if (all(d == vec2<f32>(0.0))) { return vec2<f32>(0.0); }
  return vec2<f32>(atan2(d.y, d.x) / 6.2831853 + 0.5, 2.0 * length(d));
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
        } else if *kind != Float
            && component.len() == 1
            && "xyzw"[..kind.count()].contains(component)
        {
            (Float, format!("{expr}.{component}"))
        } else {
            return Err(format!("invalid component '{name}' for {kind:?}"));
        };
        if actual != expected {
            return Err(format!(
                "shader graph reference '{name}' expects {expected:?}, got {actual:?}"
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

    fn color(&self, input: Value<[f32; 3]>) -> Result<String, String> {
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
            Node::Scroll {
                name,
                uv,
                speed,
                time,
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
            Node::Noise { name, uv } => (name, Float, format!("graph_noise({})", self.uv(uv)?)),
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
                    self.color(a)?,
                    self.color(b)?,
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
                format!("{} * {}", self.color(color)?, self.scalar(intensity)?),
            ),
        })
    }
}

pub(super) fn compile(graph: Graph, params: &[ShaderParam]) -> Result<String, String> {
    let mut symbols = Symbols::default();
    for (name, kind, expr) in [
        ("uv", Vec2, "h.uv"),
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
    if graph.nodes.iter().any(|n| matches!(n, Node::Noise { .. })) {
        code.push_str(NOISE);
    }
    if graph.nodes.iter().any(|n| matches!(n, Node::Polar { .. })) {
        code.push_str(POLAR);
    }
    code.push_str("fn surface_color(h: Hook, p: Params, c: vec4<f32>) -> vec4<f32> {\n");
    for (i, node) in graph.nodes.into_iter().enumerate() {
        let (name, kind, expr) = symbols.node(node).map_err(|e| format!("nodes[{i}]: {e}"))?;
        let local = format!("node{i}");
        writeln!(code, "  let {local} = {expr};").unwrap();
        symbols.bind(&name, kind, local)?;
    }
    let color = symbols.color(graph.color)?;
    let alpha = symbols.scalar(graph.alpha)?;
    writeln!(
        code,
        "  return c * vec4<f32>({color}, clamp({alpha}, 0.0, 1.0));\n}}"
    )
    .unwrap();
    Ok(code)
}
