//! An Effekseer node tree as the engine's own effect: each drawn node
//! becomes a native timeline element with checked TypeScript declarations
//! for its emitters, materials and meshes.
//!
//! Effekseer spawns a child's instances per instance of its parent. The
//! importer walks each drawn node's chain of ancestors: ancestors with one
//! instance become the element's place, rotation, scale and start time;
//! the deepest node with many instances is the emitter's generator (its
//! count, its spawn times, where it spawns and how it moves), the drawn node
//! gives the look (its life, size, colour, texture). What that leaves out is
//! a finding, never dropped unsaid.

use super::curve;
use super::glb;
use super::project::{AlphaCutoff, Draw, LocalForce, Node, Project, Rotation, Spawn, Uv};
use super::value::{Anim, Color, Rng, at3};
use crate::cook::source_schemas::procedural::{EffectInput, ParticlesInput, VfxInput};
use glam::{Mat3, Quat, Vec3};
use serde_json::{Value, json};

mod appearance;
mod emitter;
mod mesh;
mod trail;
use appearance::{
    blend, color_keys, effect_file, look_of, scale_keys, sheet_line, width_height_keys,
};
use emitter::{emitter, nested_finding};
use mesh::mesh;
use trail::trail;

/// Effekseer's frames per second.
pub const FPS: f32 = 60.0;
/// Elements one effect holds (og_bundle::vfx::MAX_ELEMENTS).
const MAX_ELEMENTS: usize = og_bundle::vfx::MAX_ELEMENTS;
/// Copies of a mesh element made for a node with a few instances.
const MAX_COPIES: u32 = 4;

/// Something of the source the conversion could not carry, by node.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Finding {
    /// `<path> "<name>"`, or empty for the whole effect.
    pub node: String,
    /// A short category (the same words for the same loss), then details.
    pub what: String,
}

impl std::fmt::Display for Finding {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.node.is_empty() {
            f.write_str(&self.what)
        } else {
            write!(f, "node {}: {}", self.node, self.what)
        }
    }
}

/// What a generated file is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutKind {
    Emitter,
    Effect,
    Model,
}

/// A file the conversion writes beside the effect.
#[derive(Clone, Debug, PartialEq)]
pub struct Out {
    pub id: String,
    pub kind: OutKind,
    pub bytes: Vec<u8>,
    /// Checked author input for FX; models carry only their GLB bytes.
    pub declaration: Option<Value>,
}

/// A converted effect.
#[derive(Clone, Debug, PartialEq)]
pub struct Conversion {
    pub vfx: og_bundle::vfx::Vfx,
    pub declaration: Value,
    pub files: Vec<Out>,
    /// The project's textures it uses: (path as the project names it, asset id).
    pub textures: Vec<(String, String)>,
    pub findings: Vec<Finding>,
}

/// How the conversion names and reads what it refers to.
pub struct Links<'a> {
    /// The asset id of a generated declaration by its leaf name.
    pub own: &'a dyn Fn(&str) -> String,
    /// The asset id of a file the project names (relative to it).
    pub asset: &'a dyn Fn(&str) -> String,
    /// The bytes of a file the project names, when it is there.
    pub read: &'a dyn Fn(&str) -> Option<Vec<u8>>,
}

// Preserve the importer's four-decimal quantization: the shipped native-field
// and seeded-timeline baseline was captured with it. Do not change precision
// as part of changing the author representation. JSON uses f64 so authored
// decimals do not acquire the binary f32 representation's trailing digits.
fn q(x: f32) -> f64 {
    let x = if x.abs() < 5e-5 { 0.0 } else { x };
    format!("{x:.4}").parse().expect("an imported number")
}

fn qs<const N: usize>(xs: [f32; N]) -> [f64; N] {
    xs.map(q)
}

fn reference(id: &str) -> Value {
    json!({"$ogRef": id})
}

fn curve_value(keys: &[(f32, [f32; 1])]) -> Value {
    json!(keys.iter().map(|(t, v)| qs([*t, v[0]])).collect::<Vec<_>>())
}

fn linear(c: f32) -> f32 {
    og_core::math::pow(c.clamp(0.0, 64.0), 2.2)
}

fn quat_axis(axis: Vec3, deg: f32) -> Quat {
    og_core::math::quat_from_axis_angle(axis, deg.to_radians())
}

/// Effekseer's rotation (degrees, z then x then y).
fn efk_quat(r: Vec3) -> Quat {
    quat_axis(Vec3::Y, r.y) * quat_axis(Vec3::X, r.x) * quat_axis(Vec3::Z, r.z)
}

/// A rotation as three.js's Euler XYZ, degrees (the vfx `rotate` line).
fn euler_xyz(q: Quat) -> Vec3 {
    let m = Mat3::from_quat(q);
    let m13 = m.col(2)[0].clamp(-1.0, 1.0);
    let y = og_core::math::atan2(m13, (1.0 - m13 * m13).max(0.0).sqrt());
    let (x, z) = if m13.abs() < 0.999_999 {
        (
            og_core::math::atan2(-m.col(2)[1], m.col(2)[2]),
            og_core::math::atan2(-m.col(1)[0], m.col(0)[0]),
        )
    } else {
        (og_core::math::atan2(m.col(1)[2], m.col(1)[1]), 0.0)
    };
    Vec3::new(x, y, z) * (180.0 / std::f32::consts::PI)
}

/// The rotation an Effekseer node starts with.
fn start_rotation(r: &Rotation) -> Quat {
    match r {
        Rotation::Euler(a) => efk_quat(at3(a, 0.0, 1.0)),
        Rotation::Axis { axis, angle } => quat_axis(axis.normalize_or(Vec3::Y), angle.at(0.0, 1.0)),
        Rotation::Other(_) => Quat::IDENTITY,
    }
}

/// Degrees per second a node turns about z (a billboard's roll, a ring's spin).
fn spin_z(r: &Rotation, life: f32) -> (Rng, Rng) {
    match r {
        Rotation::Euler(a) => (a[2].start(), a[2].rate(life).scaled(FPS)),
        Rotation::Axis { axis, angle } if axis.normalize_or(Vec3::Z).z.abs() > 0.9 => {
            let s = axis.z.signum();
            (angle.start().scaled(s), angle.rate(life).scaled(FPS * s))
        }
        _ => (Rng::fixed(0.0), Rng::fixed(0.0)),
    }
}

/// Degrees per second a mesh node turns about x, y, z.
fn spin_xyz(r: &Rotation, life: f32) -> Vec3 {
    match r {
        Rotation::Euler(a) => {
            Vec3::new(
                a[0].rate(life).c(),
                a[1].rate(life).c(),
                a[2].rate(life).c(),
            ) * FPS
        }
        Rotation::Axis { axis, angle } => axis.normalize_or(Vec3::Y) * (angle.rate(life).c() * FPS),
        _ => Vec3::ZERO,
    }
}

fn count(n: &Node) -> Option<u32> {
    n.max_generation
}

fn single(n: &Node) -> bool {
    n.max_generation == Some(1)
}

fn label(n: &Node) -> String {
    format!("{} \"{}\"", n.path, n.name)
}

struct Ctx<'a> {
    links: &'a Links<'a>,
    findings: Vec<Finding>,
    files: Vec<Out>,
    textures: Vec<(String, String)>,
    elements: Vec<Value>,
    /// Seconds the effect lasts at least.
    end: f32,
    looping: bool,
    end_frame: f32,
    models: Vec<(String, String)>,
    /// What each element adds to the picture as it starts (the impact).
    onsets: Vec<Onset>,
}

/// What an element adds to the picture as it starts: where and when, its
/// size (m) and its brightness over that area, and its colour.
#[derive(Clone, Copy, Debug)]
struct Onset {
    at: f32,
    offset: Vec3,
    extent: f32,
    weight: f32,
    color: [f32; 3],
}

impl Onset {
    /// An element of `count` parts `extent` across in colour `c` (linear,
    /// with alpha) starting at `at` seconds where `offset` is.
    fn new(at: f32, offset: Vec3, extent: f32, count: f32, c: [f32; 4]) -> Onset {
        let peak = c[0].max(c[1]).max(c[2]).max(1e-4);
        Onset {
            at,
            offset,
            extent,
            weight: count * extent * extent * peak.min(4.0) * c[3].clamp(0.0, 1.0),
            color: [c[0] / peak, c[1] / peak, c[2] / peak],
        }
    }
}

/// The impact of a one-shot effect `duration` seconds long, the pixel
/// effects' rule (vfx2d's `render`) on what starts instead of what is
/// covered: the frame in its first 60% where the most is added to the
/// picture at once (area times brightness), the earliest of equals.
/// `None` when nothing is drawn.
fn impact_frame(onsets: &[Onset], duration: f32) -> Option<u32> {
    let last = (duration * FPS * 0.6).ceil().max(1.0) as u32;
    let mut added = std::collections::BTreeMap::<u32, f32>::new();
    for o in onsets {
        let f = (o.at * FPS).round().max(0.0) as u32;
        if f < last {
            *added.entry(f).or_default() += o.weight;
        }
    }
    let (f, w) = added
        .into_iter()
        .fold((0, 0.0), |b, (f, w)| if w > b.1 { (f, w) } else { b });
    (w > 0.0).then_some(f)
}

/// A hit's light and shake at its impact frame `f`: a flash in the colour
/// of what starts there, as far as it reaches, and a shake by its size.
fn hit_elements(onsets: &[Onset], f: u32) -> [Value; 2] {
    let at = f as f32 / FPS;
    let here: Vec<&Onset> = onsets
        .iter()
        .filter(|o| (o.at * FPS).round().max(0.0) as u32 == f)
        .collect();
    let total: f32 = here.iter().map(|o| o.weight).sum::<f32>().max(1e-6);
    let mean = |g: &dyn Fn(&Onset) -> Vec3| {
        here.iter()
            .fold(Vec3::ZERO, |a, o| a + g(o) * (o.weight / total))
    };
    let c = mean(&|o| Vec3::from(o.color));
    let c = c / c.max_element().max(1e-4);
    let offset = mean(&|o| o.offset);
    let extent = here.iter().map(|o| o.extent).fold(0.0, f32::max);
    let mut light = json!({"at": q(at), "life": 0.3, "node": {
        "kind": "light", "color": qs(c.to_array()),
        "intensity": {"kind": "curve", "keys": [[0, 8], [1, 0]]},
        "distance": q((extent * 4.0).clamp(2.0, 12.0))
    }});
    if offset.length() > 1e-4 {
        light["offset"] = json!(qs(offset.to_array()));
    }
    [
        light,
        json!({"at": q(at), "node": {
            "kind": "shake", "trauma": q((0.1 + extent * 0.1).clamp(0.1, 0.4))
        }}),
    ]
}

impl Ctx<'_> {
    fn find(&mut self, node: &Node, what: impl Into<String>) {
        let f = Finding {
            node: label(node),
            what: what.into(),
        };
        if !self.findings.contains(&f) {
            self.findings.push(f);
        }
    }

    /// The texture's asset id and its size in pixels, or a finding.
    fn texture(&mut self, node: &Node) -> Option<(String, Option<[f32; 2]>)> {
        let p = node.render.texture.clone()?;
        self.texture_path(node, &p)
    }

    /// Resolves and registers a project-relative texture path, or records a finding.
    fn texture_path(&mut self, node: &Node, p: &str) -> Option<(String, Option<[f32; 2]>)> {
        let Some(bytes) = (self.links.read)(p) else {
            self.find(node, format!("texture not found: {p}"));
            return None;
        };
        let id = (self.links.asset)(p);
        if !self.textures.iter().any(|t| t.1 == id) {
            self.textures.push((p.to_string(), id.clone()));
        }
        Some((id, png_size(&bytes)))
    }

    fn write(&mut self, leaf: &str, kind: OutKind, bytes: Vec<u8>) -> String {
        let id = (self.links.own)(leaf);
        self.files.push(Out {
            id: id.clone(),
            kind,
            bytes,
            declaration: None,
        });
        id
    }

    fn declare(&mut self, leaf: &str, kind: OutKind, input: Value) -> String {
        let id = self.write(leaf, kind, Vec::new());
        self.files.last_mut().expect("just inserted").declaration = Some(input);
        id
    }
}

fn png_size(b: &[u8]) -> Option<[f32; 2]> {
    if b.len() >= 24 && b.starts_with(b"\x89PNG") {
        let w = u32::from_be_bytes(b[16..20].try_into().ok()?);
        let h = u32::from_be_bytes(b[20..24].try_into().ok()?);
        return Some([w as f32, h as f32]);
    }
    None
}

/// Converts a read project; a `hit` gets a light and a shake at its impact.
pub fn convert(project: &Project, links: &Links<'_>, hit: bool) -> Result<Conversion, String> {
    let mut cx = Ctx {
        links,
        findings: Vec::new(),
        files: Vec::new(),
        textures: Vec::new(),
        elements: Vec::new(),
        end: 0.0,
        looping: false,
        end_frame: project.end_frame,
        models: Vec::new(),
        onsets: Vec::new(),
    };
    let mut chain = Vec::new();
    for n in &project.nodes {
        walk(&mut cx, n, &mut chain);
    }
    if cx.elements.len() > MAX_ELEMENTS {
        let over = cx.elements.len() - MAX_ELEMENTS;
        cx.findings.push(Finding {
            node: String::new(),
            what: format!("more than {MAX_ELEMENTS} elements: the last {over} left out"),
        });
        cx.elements.truncate(MAX_ELEMENTS);
    }
    if cx.elements.is_empty() {
        cx.findings.push(Finding {
            node: String::new(),
            what: "nothing drawn: the effect converts to no elements".into(),
        });
    }
    let duration = if cx.looping {
        (cx.end_frame / FPS).max(cx.end.min(10.0))
    } else {
        cx.end
    }
    .max(1.0 / FPS);
    // A one-shot's impact; a hit's light and shake there.
    let impact = (!cx.looping)
        .then(|| impact_frame(&cx.onsets, duration))
        .flatten();
    if let Some(f) = impact
        && hit
        && cx.elements.len() + 2 <= MAX_ELEMENTS
    {
        cx.elements.extend(hit_elements(&cx.onsets, f));
    }
    let mut declaration =
        json!({"duration": q(duration), "looping": cx.looping, "elements": cx.elements});
    if let Some(f) = impact {
        declaration["events"] = json!([{"time": q(f as f32 / FPS), "name": "impact"}]);
    }
    let vfx = VfxInput::schema()
        .decode(declaration.clone())
        .map_err(|e| e.to_string())?
        .build()?;
    for file in &mut cx.files {
        let Some(input) = &file.declaration else {
            continue;
        };
        file.bytes = match file.kind {
            OutKind::Emitter => {
                let input = ParticlesInput::schema()
                    .decode(input.clone())
                    .map_err(|e| e.to_string())?;
                og_bundle::fx::cooked::Emitter::capture(|links| {
                    input.build(links, &|_, _, _| {
                        Err("Effekseer imports do not reference field assets".into())
                    })
                })?
                .to_bytes()?
            }
            OutKind::Effect => {
                let input = EffectInput::schema()
                    .decode(input.clone())
                    .map_err(|e| e.to_string())?;
                og_bundle::fx::cooked::Effect::capture(|links| input.build(links), &|_| {
                    Err("Effekseer imports do not reference shaders".into())
                })?
                .to_bytes()?
            }
            OutKind::Model => unreachable!(),
        };
    }
    Ok(Conversion {
        vfx,
        declaration,
        files: cx.files,
        textures: cx.textures,
        findings: cx.findings,
    })
}

fn walk<'a>(cx: &mut Ctx<'_>, node: &'a Node, chain: &mut Vec<&'a Node>) {
    chain.push(node);
    for u in &node.unread {
        cx.find(node, u.clone());
    }
    if node.rendered {
        match &node.draw {
            Draw::None => {}
            Draw::Sprite { .. } | Draw::Model { .. } | Draw::Ring(_) => mesh_or_emitter(cx, chain),
            Draw::Ribbon { .. } | Draw::Track { .. } => trail(cx, chain),
            Draw::Other(t) => cx.find(node, format!("renderer type {t}")),
        }
    }
    for c in &node.children {
        walk(cx, c, chain);
    }
    chain.pop();
}

/// Where a drawn node's element sits: its single-instance ancestors folded
/// into a start time, a transform and a scale, and its generator.
#[derive(Clone, Copy)]
struct Place {
    /// Frames from the effect's start to the generator's first instance.
    delay: f32,
    offset: Vec3,
    rot: Quat,
    scale: f32,
    /// The scale the generator and the single nodes below it give the
    /// drawn node's own size and motion, on top of `scale` (which also
    /// places the generator's spawn shape, in its parent's space).
    own: f32,
    /// The deepest node of the chain with many instances (or the node).
    generator: usize,
    /// Instances above the generator per one of it (nested generation).
    nested: f32,
    /// Frames after which no ancestor is left to spawn it (absolute).
    deadline: Option<f32>,
    /// How its moving ancestors carry it from its start: per frame and per
    /// frame squared, in the effect's space.
    vel: Vec3,
    acc: Vec3,
}

fn place(cx: &mut Ctx<'_>, chain: &[&Node]) -> Place {
    let me = chain.len() - 1;
    let generator = (0..chain.len())
        .rev()
        .find(|&i| !single(chain[i]))
        .unwrap_or(me);
    let mut p = Place {
        delay: 0.0,
        offset: Vec3::ZERO,
        rot: Quat::IDENTITY,
        scale: 1.0,
        own: 1.0,
        generator,
        nested: 1.0,
        deadline: None,
        vel: Vec3::ZERO,
        acc: Vec3::ZERO,
    };
    // Moving single ancestors its place follows: their velocity and
    // acceleration (in the effect's space) and the frame each was born at.
    let mut movers: Vec<(Vec3, Vec3, f32)> = Vec::new();
    for (i, a) in chain.iter().enumerate() {
        p.delay += a.generation_offset.c().max(0.0);
        if i < generator {
            if !single(a) {
                p.nested *= count(a).map_or(8.0, |c| c as f32);
            }
            let life = a.life.c();
            if a.remove_when_life_ends {
                let end = p.delay + life;
                p.deadline = Some(p.deadline.map_or(end, |d: f32| d.min(end)));
            }
            // This ancestor's start transform, as its child binds it.
            let child = chain[i + 1];
            let loc = at3(&a.location, 0.0, life) + spawn_offset(&a.spawn);
            if a.location
                .iter()
                .any(|l| !l.is_fixed() && l.rate(life).c().abs() > 1e-4)
            {
                // One instance that its child always follows: the element
                // moves as it does (`move`, `accelerate`).
                if single(a) && child.bind[0] == 2 {
                    let (v, acc) = translation(a);
                    let f = p.rot * p.scale;
                    movers.push((f * v, f * acc, p.delay));
                } else {
                    cx.find(
                        chain[me],
                        "a moving ancestor: its descendants are placed where it starts",
                    );
                }
            }
            if child.bind[0] != 0 && child.bind[0] != 3 {
                p.offset += p.rot * (loc * p.scale);
            }
            if child.bind[1] != 0 && child.bind[1] != 3 {
                p.rot *= start_rotation(&a.rotation);
            }
            if child.bind[2] != 0 && child.bind[2] != 3 {
                let s = at3(&a.scale, 0.0, life);
                p.scale *= ((s.x.abs() + s.y.abs() + s.z.abs()) / 3.0).max(0.0);
            }
        } else if i < me && chain[i + 1].bind[2] != 0 && chain[i + 1].bind[2] != 3 {
            let s = at3(&a.scale, 0.0, a.life.c());
            p.own *= ((s.x.abs() + s.y.abs() + s.z.abs()) / 3.0).max(0.0);
        }
    }
    // Each from where it is when the element starts.
    for (v, acc, born) in movers {
        let d = (p.delay - born).max(0.0);
        p.offset += v * d + acc * (0.5 * d * d);
        p.vel += v + acc * d;
        p.acc += acc;
    }
    p
}

/// A node's translation per frame and per frame squared (in its parent's
/// space): its PVA's, or the mean rate of another kind of location.
fn translation(n: &Node) -> (Vec3, Vec3) {
    let life = n.life.c().max(1.0);
    let mut v = Vec3::ZERO;
    let mut a = Vec3::ZERO;
    for k in 0..3 {
        match &n.location[k] {
            Anim::Pva { v: vk, a: ak, .. } => {
                v[k] = vk.c();
                a[k] = ak.c();
            }
            l => v[k] = l.rate(life).c(),
        }
    }
    (v, a + n.gravity)
}

fn spawn_offset(s: &Spawn) -> Vec3 {
    match s {
        Spawn::Point(p) => Vec3::new(p[0].c(), p[1].c(), p[2].c()),
        _ => Vec3::ZERO,
    }
}

/// The element's common lines.
fn element_head(out: &mut Value, at: f32, place: &Place) {
    out["at"] = json!(q(at));
    if place.offset.length() > 1e-4 {
        let o = place.offset;
        out["offset"] = json!(qs(o.to_array()));
    }
    let r = euler_xyz(place.rot);
    if r.length() > 1e-3 {
        out["rotate"] = json!(qs(r.to_array()));
    }
    let v = place.vel * FPS;
    if v.length() > 1e-3 {
        out["velocity"] = json!(qs(v.to_array()));
    }
    let a = place.acc * (FPS * FPS);
    if a.length() > 1e-3 {
        out["acceleration"] = json!(qs(a.to_array()));
    }
}

fn leaf(node: &Node, what: &str) -> String {
    format!("n{}.{what}", node.path.replace('.', "-"))
}

/// The emitted count and spawn times of a generator, its instances' spans.
struct Schedule {
    /// `None`: generates as long as it lives.
    count: Option<u32>,
    /// Frames between instances.
    interval: f32,
}

fn schedule(g: &Node) -> Schedule {
    Schedule {
        count: count(g),
        interval: g.generation_time.c().max(0.0),
    }
}

/// A drawn sprite, ring or model node: a mesh element (one instance, or a
/// few), else an emitter.
fn mesh_or_emitter(cx: &mut Ctx<'_>, chain: &[&Node]) {
    let node = chain[chain.len() - 1];
    let p = place(cx, chain);
    let sch = schedule(chain[p.generator]);
    let few = sch.count.is_some_and(|c| c <= MAX_COPIES) && p.nested <= 1.0;
    let mesh_like = match &node.draw {
        Draw::Ring(_) => true,
        Draw::Model { model, .. } => {
            if model.is_none() {
                return; // Effekseer draws nothing for a model node without one.
            }
            true
        }
        Draw::Sprite { billboard } => *billboard == 2 && few,
        _ => false,
    };
    if mesh_like {
        if !few {
            cx.find(
                node,
                format!(
                    "{} {} instances: the first {MAX_COPIES} drawn",
                    node.draw.name(),
                    sch.count.map_or("unlimited".into(), |c| c.to_string())
                ),
            );
        }
        if p.nested > 1.0 {
            nested_finding(cx, node, p.nested);
        }
        let copies = sch.count.unwrap_or(MAX_COPIES).clamp(1, MAX_COPIES);
        mesh(cx, chain, &p, &sch, copies);
    } else {
        emitter(cx, chain, &p, &sch);
    }
}

/// The generator's motion relative to where it spawns, plus the drawn
/// node's own (when it is not the generator and follows it): per frame.
struct Motion {
    vel: [Rng; 3],
    accel: Vec3,
    /// Its speed over its life against its mean (1 a steady speed).
    speed_keys: Vec<(f32, [f32; 1])>,
    /// Where it starts (the centre, and the box of its random start).
    start: Vec3,
    start_half: Vec3,
}

fn motion(cx: &mut Ctx<'_>, chain: &[&Node], g: usize, life: f32) -> Motion {
    let me = chain.len() - 1;
    let movers: Vec<&Node> = (g..=me)
        .filter(|&i| i == g || chain[i].bind[0] == 2)
        .map(|i| chain[i])
        .collect();
    let mut vel = [Rng::fixed(0.0); 3];
    let mut accel = Vec3::ZERO;
    let mut start = Vec3::ZERO;
    let mut half = Vec3::ZERO;
    for m in &movers {
        let ml = m.life.c().max(1.0);
        for k in 0..3 {
            let a = &m.location[k];
            let r = match a {
                Anim::Pva { v, .. } => *v,
                _ => a.rate(ml),
            };
            vel[k] = Rng {
                min: vel[k].min + r.min,
                max: vel[k].max + r.max,
            };
            let s = a.start();
            start[k] += s.c();
            half[k] += s.h().abs();
        }
        accel += Vec3::new(
            m.location[0].accel().c(),
            m.location[1].accel().c(),
            m.location[2].accel().c(),
        ) + m.gravity;
        if m.location_type == 3 {
            cx.find(chain[me], "location over an f-curve: straightened");
        }
    }
    // The speed's shape over the drawn node's life (an easing that slows).
    let l = life.max(1.0);
    let pos = |t: f32| -> Vec3 {
        movers
            .iter()
            .map(|m| {
                let mut p = Vec3::ZERO;
                for k in 0..3 {
                    p[k] = match &m.location[k] {
                        Anim::Pva { p: p0, v, .. } => p0.c() + v.c() * t * l,
                        a => a.at(t * l, m.life.c().max(1.0)),
                    };
                }
                p
            })
            .sum()
    };
    let total = (pos(1.0) - pos(0.0)).length();
    let speed_keys = if total > 1e-4 {
        let dt = 1.0 / 64.0;
        curve::keys(
            |t| {
                let a = (t - dt * 0.5).max(0.0);
                let b = (t + dt * 0.5).min(1.0);
                [((pos(b) - pos(a)).length() / (b - a).max(1e-6)) / total]
            },
            &[],
            og_render_data::MAX_CURVE_KEYS,
            0.05,
        )
    } else {
        vec![(0.0, [1.0]), (1.0, [1.0])]
    };
    Motion {
        vel,
        accel,
        speed_keys,
        start,
        start_half: half,
    }
}

/// Speed (units per second), spread (degrees) and the direction of a
/// velocity box (per frame).
fn direction(v: &[Rng; 3]) -> (Vec3, [f32; 2], f32) {
    let mean = Vec3::new(v[0].c(), v[1].c(), v[2].c()) * FPS;
    let half = Vec3::new(v[0].h(), v[1].h(), v[2].h()) * FPS;
    let corners = (0..8).map(|i| {
        mean + Vec3::new(
            if i & 1 == 0 { -half.x } else { half.x },
            if i & 2 == 0 { -half.y } else { half.y },
            if i & 4 == 0 { -half.z } else { half.z },
        )
    });
    let m = mean.length();
    if m < 1e-3 {
        let h = half.length();
        return (Vec3::Y, [h * 0.25, h], if h > 1e-3 { 180.0 } else { 0.0 });
    }
    let dir = mean / m;
    let (mut lo, mut hi, mut spread) = (f32::MAX, 0.0f32, 0.0f32);
    for c in corners {
        let l = c.length();
        lo = lo.min(l);
        hi = hi.max(l);
        if l > 1e-6 {
            let cos = (c.dot(dir) / l).clamp(-1.0, 1.0);
            spread = spread.max(og_core::math::acos(cos).to_degrees());
        }
    }
    (dir, [lo.min(hi), hi], spread.min(180.0))
}
