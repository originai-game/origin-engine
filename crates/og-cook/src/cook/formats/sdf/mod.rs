//! `sdfGeometry`: a shape given as a function of place, its distance in
//! metres, made a mesh by the cook. [`program`] runs the function, [`net`]
//! finds its surface, and this thins the mesh to what the wanted error needs
//! and gives it uvs, normals and, from the function itself, its maps.

mod lanes;
mod maps;
mod net;
mod program;
mod under;

use crate::cook::source_schemas::world::geometry::SdfGeometry;
use glam::{DVec3, Vec2, Vec3};
use og_shape::generators::{Mesh, creature::Maps};
use program::{LANES, Program, Source};
pub(crate) use under::Under;

/// Cells along a box's longest side where none are asked for.
const CELLS: f64 = 160.0;
/// Corner normals further apart than this are an edge's.
const CREASE: f32 = 0.82;

/// What stands before `shape` and `paint` beside the shaders' own library.
const TYPES: &str = "
struct Paint {
  color: vec3<f32>,
  roughness: f32,
  metalness: f32,
}
// The shape at six places round `p`, 0.8 of `width` along the surface and 0.2
// of it out: x how far they fall away together, as round an edge, y how far
// they run into it, as in a groove. An even face's all lie as far out as they
// were moved, however thin what is under it; each place counts to one of the
// two, so an edge beside a groove is both.
fn falls_and_rises(p: vec3<f32>, n: vec3<f32>, width: f32) -> vec2<f32> {
  let side = select(-1.0, 1.0, n.z >= 0.0);
  let a = -1.0 / (side + n.z);
  let b = n.x * n.y * a;
  let u = vec3<f32>(1.0 + side * n.x * n.x * a, side * b, -side * n.x) * width * 0.8;
  let v = vec3<f32>(b, side + n.y * n.y * a, -n.y) * width * 0.8;
  let w = u * 0.5 + v * 0.8660254;
  let out = width * 0.2;
  let o = p + n * out;
  let one = vec3<f32>(shape(o + u), shape(o + w), shape(o + w - u)) - out;
  let two = vec3<f32>(shape(o - u), shape(o - w), shape(o - w + u)) - out;
  let none = vec3<f32>(0.0);
  // No deeper than it was moved out: what stands there may be thin.
  let deep = vec3<f32>(2.0 * out);
  return vec2<f32>(
    dot(max(one, none) + max(two, none), vec3<f32>(1.0)),
    dot(clamp(-one, none, deep) + clamp(-two, none, deep), vec3<f32>(1.0)),
  ) / width;
}
// Over what a right angle's six add up to at its line, whichever way they lie.
fn edge_at(p: vec3<f32>, n: vec3<f32>, width: f32) -> f32 {
  return saturate(falls_and_rises(p, n, width).x / 1.04);
}
fn hollow_at(p: vec3<f32>, n: vec3<f32>, width: f32) -> f32 {
  return saturate(falls_and_rises(p, n, width).y / 1.2);
}
";
/// What a `paint` over the material's own maps takes and gives, and one laid
/// over another; the maps as they are when the code has no `paint`.
const LAYERS: &str = "
struct Layer {
  color: vec3<f32>,
  roughness: f32,
  metalness: f32,
  normal: vec3<f32>,
  occlusion: f32,
}
fn mix_layer(a: Layer, b: Layer, t: f32) -> Layer {
  return Layer(mix(a.color, b.color, t), mix(a.roughness, b.roughness, t), mix(a.metalness, b.metalness, t), mix(a.normal, b.normal, t), mix(a.occlusion, b.occlusion, t));
}
";
const AS_IT_IS: &str =
    "fn paint(p: vec3<f32>, n: vec3<f32>, under: Layer) -> Layer { return under; }\n";
const SHAPE: &str = "fn shape(p: vec3f) -> f32";
const PAINT: &str = "fn paint(p: vec3f, n: vec3f) -> Paint";
const OVER: &str = "fn paint(p: vec3f, n: vec3f, under: Layer) -> Layer";
const OVER_TWO: &str = "fn paint(p: vec3f, n: vec3f, under: Layer, beneath: Layer) -> Layer";
const TEXTURE: &str = "fn texture_at(p: vec3f) -> vec3f";
const TEXELS: &str = "fn texels_at(p: vec3f) -> f32";

struct Functions {
    shape: Program,
    paint: Option<Program>,
    /// `paint` over the material's own maps.
    over: Option<Program>,
    /// Whether `over` takes a second material's too.
    two: bool,
    texture: Option<Program>,
    /// How fine its maps are, place by place.
    texels: Option<Program>,
}

impl Functions {
    /// Those of `d`, which has every field they need.
    fn of(d: &SdfGeometry, mapped: bool) -> Result<Self, String> {
        let functions = Self::new(&d.code, mapped)?;
        let texels = d.texels.unwrap_or(0);
        if functions.over.is_some() && texels == 0 {
            return Err(
                "a `paint` that takes the material's Layer needs `texels`, the maps it makes"
                    .into(),
            );
        }
        if functions.texels.is_some() && texels == 0 {
            return Err(format!("`{TEXELS}` shares out `texels`: say how many"));
        }
        if functions.two != d.beneath.is_some() {
            return Err(format!(
                "`beneath` names the material that `{OVER_TWO}` takes: write both or neither"
            ));
        }
        Ok(functions)
    }

    /// `mapped`: the maps it makes begin as the material's own.
    fn new(code: &str, mapped: bool) -> Result<Self, String> {
        // The library calls `shape`, so its absence is said first.
        let bare: String = code.split_whitespace().collect();
        if !bare.contains("fnshape(") {
            return Err(format!("code has no `{SHAPE}`"));
        }
        // Only for code that works on layers: other code may use the names.
        let paints = bare.contains("fnpaint(");
        let layers = if mapped && !paints {
            [LAYERS, AS_IT_IS].concat()
        } else if code.contains("Layer") && !bare.contains("structLayer{") {
            LAYERS.into()
        } else {
            String::new()
        };
        let library = [
            TYPES,
            &layers,
            og_render_data::LIBRARY_WGSL,
            og_render_data::SHAPES_WGSL,
        ]
        .concat();
        let source = Source::new(code, &library).map_err(|e| format!("code: {e}"))?;
        let of = |name: &str, whole: &str, takes: &[&str], gives: &str| {
            source
                .program(name, whole, takes, gives)
                .map_err(|e| format!("code: {e}"))
        };
        let two = source.takes("paint") == Some(4);
        Ok(Self {
            two,
            shape: of("shape", SHAPE, &["vec3f"], "f32")?,
            paint: (source.takes("paint") == Some(2))
                .then(|| of("paint", PAINT, &["vec3f", "vec3f"], "Paint"))
                .transpose()?,
            over: source
                .takes("paint")
                .filter(|n| *n != 2)
                .map(|_| {
                    let takes = ["vec3f", "vec3f", "Layer", "Layer"];
                    if two {
                        of("paint", OVER_TWO, &takes, "Layer")
                    } else {
                        of("paint", OVER, &takes[..3], "Layer")
                    }
                })
                .transpose()?,
            texture: source
                .takes("texture_at")
                .map(|_| of("texture_at", TEXTURE, &["vec3f"], "vec3f"))
                .transpose()?,
            texels: source
                .takes("texels_at")
                .map(|_| of("texels_at", TEXELS, &["vec3f"], "f32"))
                .transpose()?,
        })
    }
}

/// `f` over `n` points' batches on every core, in order.
fn spread<const IN: usize, const OUT: usize>(
    program: &Program,
    n: usize,
    input: impl Fn(usize) -> [f32; IN] + Sync,
) -> Result<Vec<[f32; OUT]>, String> {
    let mut out = vec![[0.0; OUT]; n];
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    let share = n.div_ceil(LANES).div_ceil(threads).max(4) * LANES;
    let work = |first: usize, out: &mut [[f32; OUT]]| -> Result<(), String> {
        let mut m = program.machine();
        for (b, batch) in out.chunks_mut(LANES).enumerate() {
            let mut columns = [[0f32; LANES]; IN];
            for k in 0..batch.len() {
                let row = input(first + b * LANES + k);
                for (c, x) in columns.iter_mut().zip(row) {
                    c[k] = x;
                }
            }
            for (i, c) in columns.iter().enumerate() {
                m.input(i, &c[..batch.len()]);
            }
            m.run()?;
            for i in 0..OUT {
                for (to, x) in batch.iter_mut().zip(m.output(i)) {
                    to[i] = x;
                }
            }
        }
        Ok(())
    };
    if n <= share {
        work(0, &mut out)?;
        return Ok(out);
    }
    std::thread::scope(|s| {
        let work = &work;
        let handles: Vec<_> = out
            .chunks_mut(share)
            .enumerate()
            .map(|(i, part)| s.spawn(move || work(i * share, part)))
            .collect();
        handles
            .into_iter()
            .try_for_each(|h| h.join().expect("a batch of the function"))
    })?;
    Ok(out)
}

/// The shape's distance, wherever it is asked.
pub(crate) struct Field<'a>(&'a Program);

impl Field<'_> {
    fn at(&self, points: &[Vec3]) -> Result<Vec<f32>, String> {
        self.through(points.len(), |i| points[i])
    }

    fn through(&self, n: usize, point: impl Fn(usize) -> Vec3 + Sync) -> Result<Vec<f32>, String> {
        let v = spread::<3, 1>(self.0, n, |i| point(i).to_array())
            .map_err(|e| format!("`shape`: {e}"))?;
        if let Some(i) = v.iter().position(|v| !v[0].is_finite()) {
            let p = point(i);
            return Err(format!(
                "`shape` is not a number at [{}, {}, {}]: it divides by zero, or takes the root or the power of a negative there",
                p.x, p.y, p.z
            ));
        }
        Ok(v.into_iter().map(|v| v[0]).collect())
    }

    /// Which way it grows at each point, and how fast, over `step` metres.
    fn slope(&self, points: &[Vec3], step: f64) -> Result<Vec<Vec3>, String> {
        self.slope_by(points, |_| step)
    }

    /// The same, over a step of each point's own.
    fn slope_by(
        &self,
        points: &[Vec3],
        step: impl Fn(usize) -> f64 + Sync,
    ) -> Result<Vec<Vec3>, String> {
        // A tetrahedron's corners: four samples for three axes, unbiased.
        const K: [Vec3; 4] = [
            Vec3::new(1.0, -1.0, -1.0),
            Vec3::new(-1.0, -1.0, 1.0),
            Vec3::new(-1.0, 1.0, -1.0),
            Vec3::new(1.0, 1.0, 1.0),
        ];
        let h = |i: usize| step(i) as f32;
        let v = self.through(points.len() * 4, |i| points[i / 4] + K[i % 4] * h(i / 4))?;
        Ok((v.as_chunks::<4>().0.iter().enumerate())
            .map(|(i, v)| (0..4).map(|k| K[k] * v[k]).sum::<Vec3>() / (4.0 * h(i)))
            .collect())
    }
}

/// A shape's mesh, with its maps when it asks for some.
pub(crate) struct Made {
    pub mesh: Mesh,
    pub maps: Option<Maps>,
}

/// Refuses code that no mesh could be made from, without making one.
pub(crate) fn check(d: &SdfGeometry) -> Result<(), String> {
    Functions::of(d, false).map(drop)
}

/// The mesh alone: an operand's, or a part's whose material brings its own maps.
pub(crate) fn mesh(d: &SdfGeometry, detail: f64) -> Result<Mesh, String> {
    if d.texels.is_some_and(|t| t > 0) {
        return Err("only an `sdfGeometry` that is a part's whole geometry paints maps: leave out texels here".into());
    }
    make(d, detail, None).map(|m| m.mesh)
}

/// The shape as it asks to be, its maps made over its material's and those of
/// the one `beneath`, and left out without them: they take most of the time,
/// and a triangle budget's search only counts.
pub(crate) fn make(d: &SdfGeometry, detail: f64, under: Option<&[Under]>) -> Result<Made, String> {
    let texels = d.texels.unwrap_or(0);
    let (low, high) = (DVec3::from(d.min), DVec3::from(d.max));
    if !(low.is_finite() && high.is_finite() && low.cmplt(high).all()) {
        return Err("min must be below max on every axis".into());
    }
    let long = (high - low).max_element();
    let cell = d.cell.unwrap_or(long / CELLS);
    if !(cell.is_finite() && cell > 0.0) {
        return Err("cell must be above 0".into());
    }
    let error = d.error.unwrap_or(cell * 0.25);
    let mapped = under.is_some_and(|u| u.iter().any(Under::mapped));
    let functions = Functions::of(d, mapped)?;
    if functions.paint.is_some() && mapped {
        return Err(format!(
            "its material has maps, which `paint` works on as its third argument: write `{OVER}`"
        ));
    }
    let field = Field(&functions.shape);
    let net = net::net(&field, low, high, cell)?;
    let colors = match &functions.paint {
        Some(paint) if texels == 0 => {
            let at = &net.points;
            let slope = field.slope(at, cell * 0.25)?;
            let c = painted(paint, at.len(), |i| (at[i], slope[i].normalize_or(Vec3::Y)))?;
            Some(c.iter().map(|c| [c[0], c[1], c[2]]).collect::<Vec<_>>())
        }
        _ => None,
    };
    let (points, triangles) = thin(
        net.points,
        net.triangles,
        colors.as_deref(),
        error as f32,
        detail,
    )?;
    match under {
        Some(under) if texels > 0 => {
            maps::paint(&functions, under, points, triangles, texels, cell)
        }
        _ => bare(&functions, &points, &triangles, cell).map(|mesh| Made { mesh, maps: None }),
    }
}

/// The mesh with as few triangles as keep it within `error` metres, and what
/// each point is `painted` recognisable.
fn thin(
    mut points: Vec<Vec3>,
    triangles: Vec<[u32; 3]>,
    painted: Option<&[[f32; 3]]>,
    error: f32,
    detail: f64,
) -> Result<(Vec<Vec3>, Vec<[u32; 3]>), String> {
    let simplify = |indices: &[u32], target: usize, error: f32| -> Result<Vec<u32>, String> {
        let adapter = meshopt::VertexDataAdapter::new(bytemuck::cast_slice(&points), 12, 0)
            .map_err(|e| e.to_string())?;
        let options = meshopt::SimplifyOptions::ErrorAbsolute;
        Ok(match painted {
            None => meshopt::simplify(indices, &adapter, target, error, options, None),
            // A colour a third of the way from black to white off counts as
            // the whole error.
            Some(colors) => meshopt::simplify_with_attributes_and_locks(
                indices,
                &adapter,
                bytemuck::cast_slice(colors),
                &[3.0 * error; 3],
                12,
                &vec![false; points.len()],
                target,
                error,
                options,
                None,
            ),
        })
    };
    let mut kept: Vec<u32> = triangles.as_flattened().to_vec();
    if error > 0.0 {
        kept = simplify(&kept, 0, error)?;
    }
    if detail < 1.0 {
        let target = ((kept.len() / 3) as f64 * detail).ceil() as usize * 3;
        let span = points.iter().fold(0f32, |m, p| m.max(p.length()));
        kept = simplify(&kept, target, span)?;
    }
    let mut kept = kept.as_chunks::<3>().0.to_vec();
    net::compact(&mut points, &mut kept);
    if kept.is_empty() {
        return Err("error is larger than the shape: lower it".into());
    }
    Ok((points, kept))
}

/// Unit triangle normals, and each one's area twice over.
fn faces(points: &[Vec3], triangles: &[[u32; 3]]) -> Vec<Vec3> {
    (triangles.iter())
        .map(|t| {
            let p = t.map(|i| points[i as usize]);
            (p[1] - p[0]).cross(p[2] - p[0])
        })
        .collect()
}

/// The mesh with the function's own normals, parted along its edges, and its
/// paint at the vertices.
fn bare(
    functions: &Functions,
    points: &[Vec3],
    triangles: &[[u32; 3]],
    cell: f64,
) -> Result<Mesh, String> {
    let face = faces(points, triangles);
    // A corner's normal is asked a little inside its triangle, on its own
    // side of an edge that runs along it.
    let asked: Vec<Vec3> = triangles
        .iter()
        .flat_map(|t| {
            let p = t.map(|i| points[i as usize]);
            let middle = (p[0] + p[1] + p[2]) / 3.0;
            p.map(|c| c + (middle - c).clamp_length_max(cell as f32 * 0.35))
        })
        .collect();
    let slope = Field(&functions.shape).slope(&asked, cell * 0.1)?;
    let normal: Vec<Vec3> = (slope.iter().enumerate())
        .map(|(i, g)| {
            let f = face[i / 3].normalize_or(Vec3::Y);
            let n = g.normalize_or(f);
            if n.dot(f) < 0.2 { f } else { n }
        })
        .collect();
    let uv = tiled(functions, points, triangles)?;
    // A point's normals, one for each side of an edge through it, and its
    // vertices, one for each normal and place in the texture.
    let mut sums: Vec<Vec3> = Vec::new();
    let mut sides: Vec<Vec<(u32, Vec3)>> = vec![Vec::new(); points.len()];
    let mut of: Vec<Vec<(u32, u32, Vec2)>> = vec![Vec::new(); points.len()];
    let mut out = Mesh::default();
    let mut side = Vec::new();
    for ((&t, corner), uv) in triangles.as_flattened().iter().zip(&normal).zip(uv) {
        let own = &mut sides[t as usize];
        let s = match own.iter().find(|(_, n)| n.dot(*corner) > CREASE) {
            Some((s, _)) => *s,
            None => {
                own.push((sums.len() as u32, *corner));
                sums.push(Vec3::ZERO);
                sums.len() as u32 - 1
            }
        };
        sums[s as usize] += *corner;
        let own = &mut of[t as usize];
        let near = |v: &&(u32, u32, Vec2)| v.1 == s && v.2.abs_diff_eq(uv, 1e-4);
        let i = match own.iter().find(near) {
            Some((i, ..)) => *i,
            None => {
                let i = out.positions.len() as u32;
                own.push((i, s, uv));
                out.positions.push(points[t as usize].to_array());
                out.uvs.push(uv.to_array());
                side.push(s);
                i
            }
        };
        out.indices.push(i);
    }
    let normals: Vec<Vec3> = side
        .iter()
        .map(|&s| sums[s as usize].normalize_or(Vec3::Y))
        .collect();
    if let Some(paint) = &functions.paint {
        let p = &out.positions;
        let painted = painted(paint, p.len(), |i| (Vec3::from(p[i]), normals[i]))?;
        out.colors = painted.iter().map(|c| [c[0], c[1], c[2], 1.0]).collect();
    }
    out.normals = normals.iter().map(|n| n.to_array()).collect();
    Ok(out)
}

/// Where each corner reads a tiled material, in metres: on the side of a box
/// its triangle looks to most, at the place `texture_at` gives.
fn tiled(
    functions: &Functions,
    points: &[Vec3],
    triangles: &[[u32; 3]],
) -> Result<Vec<Vec2>, String> {
    let placed = |t: &[u32; 3]| t.map(|i| points[i as usize]);
    let read: Vec<[Vec3; 3]> = match &functions.texture {
        None => triangles.iter().map(placed).collect(),
        Some(f) => {
            // One piece's texture may end and another's begin within a
            // triangle or along its side. It reads the piece its middle is
            // in: a corner that lands elsewhere than the middle's own slope
            // leads to is in another, and is led there instead.
            const NEAR: f32 = 0.02;
            let asked = |k: usize| {
                let p = placed(&triangles[k / 6]);
                let middle = (p[0] + p[1] + p[2]) / 3.0;
                match k % 6 {
                    0 => middle,
                    c @ 1..=2 => middle.lerp(p[c - 1], NEAR),
                    c => p[c - 3],
                }
            };
            let at: Vec<Vec3> = spread::<3, 3>(f, triangles.len() * 6, |k| asked(k).to_array())
                .map_err(|e| format!("`texture_at`: {e}"))?
                .into_iter()
                .map(Vec3::from)
                .collect();
            if let Some(k) = at.iter().position(|p| !p.is_finite()) {
                return Err(format!("`texture_at` is not a number at {}", asked(k)));
            }
            (at.as_chunks::<6>().0.iter())
                .map(|&[middle, a, b, corners @ ..]| {
                    let (a, b) = ((a - middle) / NEAR, (b - middle) / NEAR);
                    let led = [a, b, -a - b];
                    let long = led.iter().fold(0f32, |m, v| m.max(v.length()));
                    let whole = (corners.iter().zip(led))
                        .all(|(c, l)| c.distance(middle + l) <= 0.25 * long);
                    if whole {
                        corners
                    } else {
                        led.map(|l| middle + l)
                    }
                })
                .collect()
        }
    };
    Ok((read.iter())
        .flat_map(|r| {
            let n = (r[1] - r[0]).cross(r[2] - r[0]).as_dvec3();
            r.map(|p| Vec2::from(og_shape::boolean::fracture::box_uv(p.as_dvec3(), n, 1.0)))
        })
        .collect())
}

/// `paint` at `n` places and the normals there: linear colour, roughness and
/// metalness, each within 0..1.
fn painted(
    paint: &Program,
    n: usize,
    at: impl Fn(usize) -> (Vec3, Vec3) + Sync,
) -> Result<Vec<[f32; 5]>, String> {
    let mut out = spread::<6, 5>(paint, n, |i| {
        let (p, n) = at(i);
        [p.x, p.y, p.z, n.x, n.y, n.z]
    })
    .map_err(|e| format!("`paint`: {e}"))?;
    if let Some(i) = out.iter().position(|v| v.iter().any(|x| !x.is_finite())) {
        let (p, _) = at(i);
        return Err(format!(
            "`paint` is not a number at [{}, {}, {}]",
            p.x, p.y, p.z
        ));
    }
    for x in out.as_flattened_mut() {
        *x = x.clamp(0.0, 1.0);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(code: &str, points: &[Vec3]) -> Vec<f32> {
        let f = Functions::new(code, false).unwrap();
        Field(&f.shape).at(points).unwrap()
    }

    /// Branches, loops that lanes leave at different turns, early returns,
    /// arrays indexed at run time, pointers, structs and matrices, against
    /// the same function written in Rust.
    #[test]
    fn runs_what_the_text_says() {
        let code = "
struct Leaf { at: vec3f, r: f32 }
const LEAVES = array<Leaf, 3>(Leaf(vec3f(1, 0, 0), 0.5), Leaf(vec3f(0, 2, 0), 0.25), Leaf(vec3f(0, 0, 3), 1));
fn nudge(x: ptr<function, f32>, by: f32) { if (by > 0.5) { return; } *x += by; }
fn first(p: vec3f) -> i32 {
  for (var i = 0; i < 9; i++) {
    if (i == 1) { continue; }
    if (p.x * f32(i) > 2.0) { return i; }
    if (p.y < -1.0 && i == 3) { break; }
  }
  return -1;
}
fn shape(p: vec3f) -> f32 {
  var table = array<f32, 4>(1.0, 2.0, 3.0, 4.0);
  let k = u32(abs(p.z)) % 4u;
  table[k] = p.x;
  let leaf = LEAVES[k % 3u];
  var d = distance(p, leaf.at) - leaf.r + table[(k + 1u) % 4u] * 10.0 + table[k];
  nudge(&d, fract(p.y));
  let m = mat3x3f(1, 2, 3, 4, 5, 6, 7, 8, 10);
  d += (m * p).y + (p * m).z * 0.5;
  switch (first(p)) { case 2, 3: { d *= 2.0; } case -1: { d -= 7.0; } default: { d += 0.25; } }
  var n = i32(p.x * 3.0);
  while (n > 1) { n = select(3 * n + 1, n / 2, n % 2 == 0); d += 1.0; }
  return d;
}";
        let points: Vec<Vec3> = (0..300)
            .map(|i| {
                let f = i as f32;
                Vec3::new(
                    f * 0.037 - 3.0,
                    (f * 0.71) % 5.0 - 2.5,
                    (f * 1.37) % 9.0 - 4.5,
                )
            })
            .collect();
        let first = |p: Vec3| -> i32 {
            for i in 0..9 {
                if i == 1 {
                    continue;
                }
                if p.x * i as f32 > 2.0 {
                    return i;
                }
                if p.y < -1.0 && i == 3 {
                    break;
                }
            }
            -1
        };
        let want = |p: Vec3| -> f32 {
            let mut table = [1.0, 2.0, 3.0, 4.0f32];
            let k = p.z.abs() as usize % 4;
            table[k] = p.x;
            let (at, r) = [(Vec3::X, 0.5), (Vec3::Y * 2.0, 0.25), (Vec3::Z * 3.0, 1.0)][k % 3];
            let mut d = p.distance(at) - r + table[(k + 1) % 4] * 10.0 + table[k];
            let by = p.y - p.y.floor();
            if by <= 0.5 {
                d += by;
            }
            d += 2.0 * p.x + 5.0 * p.y + 8.0 * p.z + (7.0 * p.x + 8.0 * p.y + 10.0 * p.z) * 0.5;
            match first(p) {
                2 | 3 => d *= 2.0,
                -1 => d -= 7.0,
                _ => d += 0.25,
            }
            let mut n = (p.x * 3.0) as i32;
            while n > 1 {
                n = if n % 2 == 0 { n / 2 } else { 3 * n + 1 };
                d += 1.0;
            }
            d
        };
        for (p, got) in points.iter().zip(run(code, &points)) {
            let want = want(*p);
            assert!((got - want).abs() < 1e-3, "{p}: {got}, not {want}");
        }
    }

    /// `edge_at` and `hollow_at`: nothing on a face, however thin the sheet,
    /// 1 along a sharp edge and in a right angle, and nothing past their
    /// width; both where an edge is beside a groove.
    #[test]
    fn finds_edges_and_grooves() {
        let of = |shape: &str, at: &[(Vec3, Vec3)]| -> Vec<[f32; 2]> {
            let code = format!(
                "fn shape(p: vec3f) -> f32 {{ return {shape}; }}
fn paint(p: vec3f, n: vec3f) -> Paint {{ return Paint(vec3f(edge_at(p, n, 0.012), hollow_at(p, n, 0.012), 0.0), 0.0, 0.0); }}"
            );
            let f = Functions::new(&code, false).unwrap();
            let look = painted(f.paint.as_ref().unwrap(), at.len(), |i| at[i]).unwrap();
            look.iter().map(|l| [l[0], l[1]]).collect()
        };
        let near = |got: &[[f32; 2]], want: &[[f32; 2]]| {
            for (i, (g, w)) in got.iter().zip(want).enumerate() {
                let off = (g[0] - w[0]).abs().max((g[1] - w[1]).abs());
                assert!(off < 0.02, "{i}: {got:?}, not {want:?}");
            }
        };
        let up = Vec3::Y;
        let slant = Vec3::new(1.0, 1.0, 0.0).normalize();
        let corner = Vec3::ONE.normalize();
        // A sheet 2.4 mm thick: its face, its rim, and near and off that.
        let sheet = "sd_box(p, vec3f(0.1, 0.0012, 0.1), 0.0)";
        let at = |x: f32| (Vec3::new(x, 0.0012, 0.013), up);
        near(
            &of(sheet, &[at(0.0), at(0.1), at(0.089)]),
            &[[0.0; 2], [1.0, 0.0], [0.0; 2]],
        );
        // A block rounded over 8.5 mm: a face, an edge's ridge, a corner's. By
        // hand the ridge's six stand 2 x 3.62 and 4 x 1.01 mm further off.
        let block = "sd_box(p, vec3f(0.1), 0.0085)";
        let ridge = |n: Vec3, on: Vec3| (on * 0.0915 + n * 0.0085, n);
        let [face, edge, tip] = [
            (Vec3::new(0.0, 0.1, 0.02), up),
            ridge(slant, Vec3::new(1.0, 1.0, 0.1)),
            ridge(corner, Vec3::ONE),
        ];
        near(
            &of(block, &[face, edge, tip]),
            &[[0.0; 2], [0.905, 0.0], [1.0, 0.0]],
        );
        // A plate 5 mm thick on a slab: beside it, further off, past it.
        let plate =
            "min(p.y, sd_box(p - vec3f(-0.05, 0.0025, 0.0), vec3f(0.05, 0.0025, 0.1), 0.0))";
        let off = |x: f32| (Vec3::new(x, 0.0, 0.01), up);
        let got = of(plate, &[off(0.0), off(0.006), off(0.0121)]);
        near(&[got[0], got[2]], &[[0.0, 1.0], [0.0; 2]]);
        assert!(got[1][1] > 0.15 && got[1][1] < 0.85, "{got:?}");
        // A step's tread, 4 mm deep, between its edge and the next riser.
        let step = "min(max(p.x - 0.004, p.y), p.x)";
        let [both] = of(step, &[(Vec3::new(0.002, 0.0, 0.0), up)])[..] else {
            unreachable!()
        };
        assert!(both[0] > 0.3 && both[1] > 0.3, "{both:?}");
    }

    /// A mistake names its line of the author's text, or what is missing.
    #[test]
    fn says_what_is_wrong() {
        let of = |code: &str| Functions::new(code, false).err().unwrap();
        assert!(
            of("fn form(p: vec3f) -> f32 { return 1.0; }").contains("fn shape(p: vec3f) -> f32")
        );
        let e = of("fn shape(p: vec3f) -> f32 {\n  return sd_sphere(p);\n}");
        assert!(e.contains("line 2"), "{e}");
        let e = of("fn shape(p: vec3f) -> f32 {\n  return lenght(p);\n}");
        assert!(e.contains("line 2") && e.contains("lenght"), "{e}");
        let e = of("fn shape(p: vec2f) -> f32 { return p.x; }");
        assert!(e.contains("does not take what it should"), "{e}");
        let e = of("fn shape(p: vec3f) -> f32 { return sd_sphere(p, 1.0);");
        assert!(e.contains("not closed"), "{e}");
        let f = Functions::new(
            "fn shape(p: vec3f) -> f32 { var x = 1.0; while (x > 0.0) { x += 1.0; } return x; }",
            false,
        )
        .unwrap();
        assert!(
            Field(&f.shape)
                .at(&[Vec3::ZERO])
                .unwrap_err()
                .contains("loop")
        );
        let f = Functions::new("fn shape(p: vec3f) -> f32 { return sqrt(p.x); }", false).unwrap();
        assert!(
            Field(&f.shape)
                .at(&[Vec3::ONE, Vec3::NEG_ONE])
                .unwrap_err()
                .contains("[-1, -1, -1]")
        );
    }

    /// A box keeps its corners and has no more triangles than it needs; the
    /// mesh of a round thing lies within the error asked for.
    #[test]
    fn finds_the_surface() {
        let d = |code: &str, texels| SdfGeometry {
            code: code.into(),
            min: [-1.0; 3],
            max: [1.0; 3],
            cell: Some(0.05),
            error: Some(0.004),
            texels,
            beneath: None,
            uv_repeat: None,
        };
        let cube = make(&d("fn shape(p: vec3f) -> f32 { return sd_box(turn_y(p, 0.4), vec3f(0.6, 0.4, 0.5), 0.0); }", None), 1.0, None)
            .unwrap()
            .mesh;
        assert!((cube.volume() - 0.96).abs() < 0.002, "{}", cube.volume());
        assert!(cube.triangle_count() < 100, "{}", cube.triangle_count());
        let ball = make(&d("fn shape(p: vec3f) -> f32 { return cut(sd_sphere(p, 0.8), sd_sphere(p, 0.5), 0.0); }", None), 1.0, None)
            .unwrap()
            .mesh;
        for t in ball.indices.as_chunks::<3>().0 {
            let p = t.map(|i| Vec3::from(ball.positions[i as usize]));
            let r = ((p[0] + p[1] + p[2]) / 3.0).length();
            assert!((r - 0.8).abs().min((r - 0.5).abs()) < 0.009, "{r}");
        }
        let solid = 4.0 / 3.0 * std::f64::consts::PI * (0.512 - 0.125);
        assert!((ball.volume() / solid - 1.0).abs() < 0.02);
    }

    /// No triangle's texture is stretched over the seam between two pieces.
    #[test]
    fn reads_one_piece() {
        let d = SdfGeometry {
            code: "fn shape(p: vec3f) -> f32 { return sd_cylinder(p, 0.8, 0.8, 0.0); }
fn texture_at(p: vec3f) -> vec3f { return p + vec3f(0.0, 5.0 * floor(p.y * 3.0 + 0.5), 0.0); }"
                .into(),
            min: [-1.0; 3],
            max: [1.0; 3],
            cell: Some(0.05),
            error: None,
            texels: None,
            beneath: None,
            uv_repeat: None,
        };
        let mesh = make(&d, 1.0, None).unwrap().mesh;
        for t in mesh.indices.as_chunks::<3>().0 {
            let p = t.map(|i| Vec3::from(mesh.positions[i as usize]));
            let uv = t.map(|i| Vec2::from(mesh.uvs[i as usize]));
            for k in 0..3 {
                let (l, r) = (k, (k + 1) % 3);
                assert!(
                    uv[l].distance(uv[r]) <= p[l].distance(p[r]) * 1.02,
                    "{p:?} {uv:?}"
                );
            }
        }
    }

    /// A material's maps lie in the maps a shape makes as they lie on the
    /// shape without `texels`: at each place the same colour and the same
    /// normal, turned and moved as `texture_at` says.
    #[test]
    fn lays_the_material_under() {
        const REPEAT: Vec2 = Vec2::new(1.25, 0.8);
        let code = "fn shape(p: vec3f) -> f32 { return sd_box(p, vec3f(0.6, 0.4, 0.5), 0.0); }
fn texture_at(p: vec3f) -> vec3f { return turn_y(p + vec3f(0.13, 0.05, 0.31), 1.5707963); }";
        let d = |texels| SdfGeometry {
            code: code.into(),
            min: [-0.7; 3],
            max: [0.7; 3],
            cell: Some(0.05),
            error: Some(0.001),
            texels,
            beneath: None,
            uv_repeat: None,
        };
        let side = 32u32;
        // Smooth over the repeat, and unlike itself mirrored or turned.
        let wave = |uv: Vec2| {
            let a = uv * std::f32::consts::TAU;
            [0.5 + 0.4 * a.x.sin(), 0.5 + 0.4 * (a.y + 0.6).sin(), 0.3]
        };
        let image = |of: &dyn Fn(Vec2) -> [u8; 4]| texture_image(side, of);
        let tilt = Vec3::new(0.48, 0.36, 0.8);
        let under = Under {
            color: Some(image(&|uv| {
                let c = wave(uv).map(og_core::color::linear_to_srgb8);
                [c[0], c[1], c[2], 255]
            })),
            normal: Some(image(&|_| {
                let c = (tilt * 127.5 + 127.5).round();
                [c.x as u8, c.y as u8, c.z as u8, 255]
            })),
            normal_scale: 1.0,
            finish: None,
            occlusion: None,
            roughness: 0.6,
            metalness: 0.0,
            tint: Vec3::ONE,
            repeat: REPEAT,
            alpha: false,
        };
        let laid = |mesh: Mesh| {
            let mut data = og_render_data::MeshData {
                vertices: (0..mesh.positions.len())
                    .map(|i| og_render_data::Vertex {
                        position: mesh.positions[i],
                        normal: mesh.normals[i],
                        uv: mesh.uvs[i],
                        ..Default::default()
                    })
                    .collect(),
                indices: mesh.indices,
            };
            data.generate_tangents();
            data
        };
        let plain = laid(make(&d(None), 1.0, None).unwrap().mesh);
        let made = make(&d(Some(512)), 1.0, Some(std::slice::from_ref(&under))).unwrap();
        let (own, maps) = (laid(made.mesh), made.maps.unwrap());
        // The normal a map's texel gives at a corner, as the renderer reads it.
        let bent = |v: &og_render_data::Vertex, m: Vec3| {
            let (n, t) = (Vec3::from(v.normal), Vec3::from_slice(&v.tangent[..3]));
            (t * m.x + n.cross(t) * v.tangent[3] * m.y + n * m.z).normalize()
        };
        let mut seen = 0;
        for t in own.indices.as_chunks::<3>().0 {
            let v = t.map(|i| own.vertices[i as usize]);
            let mean =
                |of: fn(&og_render_data::Vertex) -> Vec3| v.iter().map(of).sum::<Vec3>() / 3.0;
            let p = mean(|v| v.position.into());
            let uv = mean(|v| Vec2::from(v.uv).extend(0.0)) * maps.side as f32;
            let k = (uv.y as usize * maps.side as usize + uv.x as usize) * 4;
            // The same place on the mesh that wears the tiled material.
            let on = plain.indices.as_chunks::<3>().0.iter().find_map(|t| {
                let v = t.map(|i| plain.vertices[i as usize]);
                let c = v.map(|v| Vec3::from(v.position));
                let n = (c[1] - c[0]).cross(c[2] - c[0]);
                let part = |i: usize| {
                    let (a, b) = (c[(i + 1) % 3], c[(i + 2) % 3]);
                    (b - a).cross(p - a).dot(n) / n.length_squared()
                };
                let w = [part(0), part(1), part(2)];
                let near = (p - c[0]).dot(n.normalize()).abs() < 1e-3;
                (near && w.iter().all(|w| *w > -1e-3)).then(|| {
                    let uv: Vec2 = (0..3).map(|i| Vec2::from(v[i].uv) * w[i]).sum();
                    (uv * REPEAT, bent(&v[0], tilt))
                })
            });
            let Some((uv, normal)) = on else { continue };
            seen += 1;
            let color = [0, 1, 2].map(|a| og_core::color::srgb8_to_linear(maps.color[k + a]));
            for (got, want) in color.into_iter().zip(wave(uv)) {
                assert!(
                    (got - want).abs() < 0.04,
                    "{p}: {color:?}, not {:?}",
                    wave(uv)
                );
            }
            let m = [0, 1, 2].map(|a| f32::from(maps.normal[k + a]) / 127.5 - 1.0);
            // Between its corners, whose normals lean at the box's edges.
            let mut middle = v[0];
            middle.normal = mean(|v| v.normal.into()).normalize().to_array();
            let along = mean(|v| Vec3::from_slice(&v.tangent[..3]));
            let up = Vec3::from(middle.normal);
            let along = (along - up * up.dot(along)).normalize();
            middle.tangent[..3].copy_from_slice(&along.to_array());
            let got = bent(&middle, m.into());
            assert!(got.dot(normal) > 0.98, "{p}: {got}, not {normal}");
            assert_eq!(maps.orm[k + 1], 153);
        }
        assert!(seen > 8, "{seen} places");
    }

    /// `paint` gets the part's material third and the one `beneath` fourth,
    /// each with its own colour and finish.
    #[test]
    fn lays_two_materials() {
        let d = |paint: &str, beneath: bool| SdfGeometry {
            code: format!("fn shape(p: vec3f) -> f32 {{ return sd_sphere(p, 0.7); }}\n{paint}"),
            min: [-1.0; 3],
            max: [1.0; 3],
            cell: Some(0.05),
            error: None,
            texels: Some(256),
            beneath: beneath.then(|| "steel".into()),
            uv_repeat: None,
        };
        let of = |tint: Vec3, roughness: f32, metalness: f32| Under {
            color: Some(texture_image(4, &|_| [255; 4])),
            normal: None,
            normal_scale: 1.0,
            finish: None,
            occlusion: None,
            roughness,
            metalness,
            tint,
            repeat: Vec2::ONE,
            alpha: false,
        };
        let both = [of(Vec3::X, 0.8, 0.0), of(Vec3::Z, 0.2, 1.0)];
        let split = "fn paint(p: vec3f, n: vec3f, under: Layer, beneath: Layer) -> Layer { return mix_layer(under, beneath, step(0.0, p.y)); }";
        let made = make(&d(split, true), 1.0, Some(&both)).unwrap();
        let maps = made.maps.unwrap();
        for t in made.mesh.indices.as_chunks::<3>().0 {
            let mean =
                |of: &dyn Fn(usize) -> Vec3| t.iter().map(|&i| of(i as usize)).sum::<Vec3>() / 3.0;
            let y = mean(&|i| Vec3::from(made.mesh.positions[i])).y;
            if y.abs() < 0.1 {
                continue;
            }
            let uv = mean(&|i| Vec2::from(made.mesh.uvs[i]).extend(0.0)) * maps.side as f32;
            let k = (uv.y as usize * maps.side as usize + uv.x as usize) * 4;
            let (color, finish) = if y < 0.0 {
                ([255, 0, 0], [204, 0])
            } else {
                ([0, 0, 255], [51, 255])
            };
            assert_eq!(maps.color[k..k + 3], color, "{y}");
            assert_eq!(maps.orm[k + 1..k + 3], finish, "{y}");
        }
        for (paint, beneath) in [(split, false), ("", true)] {
            let e = make(&d(paint, beneath), 1.0, Some(&both)).err().unwrap();
            assert!(e.contains("beneath"), "{e}");
        }
    }

    /// `texels_at` gives a part fewer texels, and the rest what they leave.
    #[test]
    fn shares_out_the_texels() {
        let d = |share: &str| SdfGeometry {
            code: format!(
                "fn shape(p: vec3f) -> f32 {{ return sd_box(p, vec3f(0.6, 0.4, 0.5), 0.0); }}\n{share}"
            ),
            min: [-0.7; 3],
            max: [0.7; 3],
            cell: Some(0.05),
            error: None,
            texels: Some(512),
            beneath: None,
            uv_repeat: None,
        };
        let under = Under::of(None, &[], Vec2::ONE, &|_| Err("no map".into())).unwrap();
        let made = |share: &str| make(&d(share), 1.0, Some(std::slice::from_ref(&under)));
        // Texels along a metre, above the middle and below it.
        let fine = |mesh: &Mesh| {
            let mut sums = [[0f32; 2]; 2];
            for t in mesh.indices.as_chunks::<3>().0 {
                let p = t.map(|i| Vec3::from(mesh.positions[i as usize]));
                let uv = t.map(|i| Vec2::from(mesh.uvs[i as usize]) * 512.0);
                let low = usize::from(p[0].y + p[1].y + p[2].y < 0.0);
                sums[low][0] += (uv[1] - uv[0]).perp_dot(uv[2] - uv[0]).abs();
                sums[low][1] += (p[1] - p[0]).cross(p[2] - p[0]).length();
            }
            sums.map(|[texels, area]| (texels / area).sqrt())
        };
        let even = fine(&made("").unwrap().mesh);
        let code = "fn texels_at(p: vec3f) -> f32 { return select(0.25, 1.0, p.y > 0.0); }";
        let [high, low] = fine(&made(code).unwrap().mesh);
        assert!((high / low - 4.0).abs() < 0.2, "{high} and {low}");
        assert!(high > even[0] * 1.15, "{high}, {} without", even[0]);
        let e = made("fn texels_at(p: vec3f) -> f32 { return p.y; }")
            .err()
            .unwrap();
        assert!(e.contains("texels_at"), "{e}");
    }

    fn texture_image(
        side: u32,
        of: &dyn Fn(Vec2) -> [u8; 4],
    ) -> crate::cook::formats::texture::Image {
        let at = |i: u32| (i as f32 + 0.5) / side as f32;
        crate::cook::formats::texture::Image {
            width: side,
            height: side,
            rgba: (0..side * side)
                .flat_map(|k| of(Vec2::new(at(k % side), at(k / side))))
                .collect(),
        }
    }

    /// The same text and box give the same bytes, however the work is cut up.
    #[test]
    fn repeats() {
        let d = SdfGeometry {
            code:
                "fn shape(p: vec3f) -> f32 { return sd_sphere(p, 0.7) + 0.1 * fbm3(p, 4.0, 3, 1u); }
fn paint(p: vec3f, n: vec3f) -> Paint { return Paint(abs(n), edge_at(p, n, 0.05), 0.0); }"
                    .into(),
            min: [-1.0; 3],
            max: [1.0; 3],
            cell: Some(0.05),
            error: None,
            texels: Some(256),
            beneath: None,
            uv_repeat: None,
        };
        let under = Under::of(None, &[], Vec2::ONE, &|_| Err("no map".into())).unwrap();
        let made = || make(&d, 1.0, Some(std::slice::from_ref(&under))).unwrap();
        let (a, b) = (made(), made());
        assert_eq!(a.mesh.bits(), b.mesh.bits());
        assert_eq!(a.maps, b.maps);
    }
}
