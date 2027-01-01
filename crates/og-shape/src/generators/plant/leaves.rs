//! Leaves and flowers as geometry: blades, needle tufts, needle-cluster
//! cards and custom pieces, each turned towards the light it sees (the sky,
//! out of its side of the crown) as its `facing` says, its normal bent towards the crown's dome (out from its heart
//! through the leaf and up, so the crown lights as one volume rather than
//! as scattered cards) and its colour darkened by the crown's shade.

use super::crown::Envelope;
use super::desc::Flowers;
use super::desc::{LeafOutline, LeafShape, Plant};
use super::grow::{Leaf, Skeleton, turn};
use super::outline::{Hull, VARIANTS, hull};
use super::textures::{OPAQUE, Sprig, variant_uv};
use super::{PlantMesh, wind_of};
use crate::generators::Mesh;

use glam::{DQuat, DVec3};
use og_core::hash::{mix64, unit24_of64};
use og_core::math::double;
use og_core::rng::Rng;

/// How far a leaf's normal bends to its crown's dome.
pub(super) const DOME: f64 = 0.55;

// Integer crossings locate the raised side veins in both mesh and atlas.
pub(super) fn lateral_phase(u: f64, t: f64) -> f64 {
    let r = u.abs();
    let stem = t - r * (0.09 + 0.11 * r) * (1.2 - 0.55 * t);
    6.5 * stem + 1.5 * stem * stem + 0.18 * u
}

/// Where one leaf's or flower's geometry lies in the leaves mesh: its vertices
/// and its triangles' indices.
#[derive(Clone, Debug)]
pub(super) struct Span {
    pub vertices: std::ops::Range<u32>,
    pub indices: std::ops::Range<usize>,
    /// The piece's colour, before the crown's shade.
    pub color: [f32; 3],
}

/// Spans in the full leaves mesh for every leaf and flower.
#[derive(Clone, Debug, Default)]
pub(super) struct FoliageSpans {
    pub leaves: Vec<Span>,
    pub flowers: Vec<Span>,
}

/// What a leaf piece is drawn with: the leaf's own orientation and the
/// dome it bends to.
struct Frame {
    origin: DVec3,
    q: DQuat,
    dome: Option<DVec3>,
}

/// How finely [`grow_leaves`] draws each leaf and petal.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Detail {
    /// As written: a botanical lamina's veins and torn edge are its mesh.
    Full,
    /// A botanical lamina's bend, fold and twist on [`BENT`]'s grid, its
    /// veins left to the normal map, and a flower's disk without its
    /// florets; [`PlantMesh::error`] is how far that lies from the full
    /// one. Any other leaf as in full.
    Bent,
    /// A shoot as a few plain needles, each standing for so many of the 24
    /// that hold its leaf; [`PlantMesh::error`] is how far their edges moved.
    /// Any other leaf as in full.
    Sparse(u32),
    /// Flat pieces of the leaf's area.
    Outline,
}

/// A lamina's cells along it and across it.
const LAMINA: [u32; 2] = [16, 8];
// Six rows miss a shrub's margin by 11 mm where it is widest, seven by 8.
// Every full leaf, millions of triangles a crown, is drawn out to where
// that covers a pixel.
const BENT: [u32; 2] = [7, 2];

/// How the leaves of each limb of `sk` differ from the crown's: all that
/// grow on one of the trunk's limbs share its share of light, water and age,
/// so it is darker or paler, and yellower where paler, than its neighbours.
/// The mean over limbs is 1.
fn limb_tints(p: &Plant, sk: &Skeleton) -> Vec<[f32; 3]> {
    let by = (p.leaves).map_or(0.0, |l| l.color_variation.clamp(0.0, 1.0));
    let mut out: Vec<[f32; 3]> = Vec::with_capacity(sk.limbs.len());
    // A limb follows the one it leaves.
    for (i, limb) in sk.limbs.iter().enumerate() {
        out.push(match limb.parent {
            None => [1.0; 3],
            Some((from, _)) if sk.limbs[from].parent.is_some() => out[from],
            Some(_) => {
                let h = mix64(u64::from(p.seed) << 32 | i as u64);
                let light = by * (unit24_of64(h) - 0.5);
                let warm = by * (unit24_of64(mix64(h)) - 0.5) + light;
                [
                    1.0 + light + 0.4 * warm,
                    1.0 + light,
                    1.0 + light - 0.4 * warm,
                ]
            }
        });
    }
    out
}

/// Every detail uses the same turns, colours and wind attachments.
pub(super) fn grow_leaves(
    out: &mut PlantMesh,
    p: &Plant,
    sk: &Skeleton,
    detail: Detail,
) -> FoliageSpans {
    let coarse = detail == Detail::Outline;
    let petal_blade = if coarse { silhouette } else { petal };
    let cells = if detail == Detail::Bent { BENT } else { LAMINA };
    let rng = Rng::new(p.seed);
    let mut colour = rng.fork("plant colour");
    let mut rolling = rng.fork("plant leaf roll");
    let mut variation = rng.fork("lamina curvature");
    let mut angles = rng.fork("petal angles");
    let mut variant = rng.fork("leaf variant");
    let env = sk.envelope.as_ref();
    let limbs = limb_tints(p, sk);
    let mut spans = FoliageSpans::default();
    // Broad leaves and shoots are cut by their texture, so what grows beside them on
    // the same material reads one opaque spot of it.
    let cut = !p.botanical
        && p.leaf_mesh.is_none()
        && p.leaves
            .is_some_and(|l| matches!(l.shape, LeafShape::Blade | LeafShape::Shoot));
    if let Some(lv) = &p.leaves {
        let around = if coarse {
            Hull {
                stem: 1.0,
                at: 0.5,
                tip: 1.0,
            }
        } else {
            hull(&lv.outline, lv.width)
        };
        let sprig = (lv.shape == LeafShape::Shoot && p.leaf_mesh.is_none()).then(|| Sprig::new(lv));
        for leaf in &sk.leaves {
            let u = colour.next_f64() as f32;
            let shade =
                1.0 + lv.color_variation.clamp(0.0, 1.0) * (colour.next_f64() as f32 - 0.5) * 0.6;
            // A leaf drawn alone, for its picture, grows on none.
            let limb = limbs.get(leaf.limb).copied().unwrap_or([1.0; 3]);
            let c: [f32; 3] = std::array::from_fn(|k| {
                (lv.color[k] + (lv.color2[k] - lv.color[k]) * u) * shade * limb[k]
            });
            let wind = wind_of(leaf.sway, leaf.origin, 1.0);
            let (len, width) = (leaf.size, leaf.size * lv.width);
            // A leaf turns to the light it sees: the sky, and in a crown
            // the side of it that it grows on.
            let light = env.map_or(DVec3::Y, |e| e.outward(leaf.origin));
            let f = frame(
                env,
                leaf,
                towards(leaf.q, light, lv.facing, rolling.range(-0.5, 0.5)),
            );
            let (v0, i0) = (out.leaves.positions.len() as u32, out.leaves.indices.len());
            if p.botanical && !coarse {
                lamina(
                    out,
                    &f,
                    cells,
                    len,
                    width,
                    Some(&lv.outline),
                    variation.range(-1., 1.),
                    c,
                    wind,
                );
            } else if let Some(mesh) = &p.leaf_mesh {
                custom_piece(out, mesh, &f, [width, len, width], c, wind);
            } else {
                match lv.shape {
                    LeafShape::Blade => {
                        let v = variant.next_u32() % (VARIANTS * VARIANTS);
                        blade(out, &f, [len, width], &around, coarse, v, c, wind);
                    }
                    // A needle is round: it is lit as it lies, not as its
                    // crown does, or a whole tuft shines at once.
                    LeafShape::Needles | LeafShape::Shoot => {
                        let f = Frame { dome: None, ..f };
                        if lv.shape == LeafShape::Shoot {
                            let size = [len, width];
                            if let Detail::Sparse(one_of) = detail {
                                far_shoot(out, &f, size, one_of, c, wind);
                            } else {
                                let sprig = sprig.as_ref().expect("a shoot's sprig");
                                shoot(out, &f, size, lv.rows, sprig, c, wind);
                            }
                        } else {
                            needles(out, &f, len, width, c, wind);
                        }
                    }
                    LeafShape::Flower => {
                        let v = variant.next_u32() % (VARIANTS * VARIANTS);
                        let f = Frame { q: leaf.q, ..f };
                        let of = p.flowers.as_ref().expect("a blossom's flowers");
                        flower(out, &f, len, of, v, c, wind);
                    }
                    LeafShape::Tuft => {
                        card(out, &f, len, width, c, wind);
                        let crossed = Frame {
                            q: f.q * turn(DVec3::Y, 0.5 * double::PI),
                            ..f
                        };
                        card(out, &crossed, len, width, c, wind);
                    }
                }
            }
            out.leaf_count += 1;
            spans.leaves.push(Span {
                vertices: v0..out.leaves.positions.len() as u32,
                indices: i0..out.leaves.indices.len(),
                color: c,
            });
        }
    }
    if let Some(fl) = &p.flowers {
        let petals = fl.petals.clamp(1, 32);
        let lift = -(0.5 * double::PI - fl.cup.clamp(0.0, 90.0) * double::PI / 180.0);
        for flower in &sk.flowers {
            let u = colour.next_f64() as f32;
            let c: [f32; 3] =
                std::array::from_fn(|k| fl.color[k] + (fl.color2[k] - fl.color[k]) * u);
            let wind = wind_of(flower.sway, flower.origin, 0.6);
            let f = frame(None, flower, flower.q);
            let (v0, i0) = (out.leaves.positions.len() as u32, out.leaves.indices.len());
            if let Some(mesh) = &p.flower_mesh {
                let scale = [flower.size * fl.width, flower.size, flower.size * fl.width];
                custom_piece(out, mesh, &f, scale, c, wind);
            } else {
                let offset = double::TAU * colour.next_f64();
                for k in 0..petals {
                    let jitter = if p.botanical {
                        angles.range(-1., 1.)
                    } else {
                        0.
                    };
                    let round =
                        offset + double::TAU * (f64::from(k) + 0.12 * jitter) / f64::from(petals);
                    let petal = Frame {
                        q: flower.q * turn(DVec3::Y, round) * turn(DVec3::X, lift + jitter * 0.1),
                        ..f
                    };
                    if p.botanical && !coarse {
                        lamina(
                            out,
                            &petal,
                            cells,
                            flower.size * (1. + jitter * 0.09),
                            flower.size * fl.width * (1. + 0.15 * variation.range(-1., 1.)),
                            None,
                            variation.range(-1., 1.),
                            c,
                            wind,
                        );
                        continue;
                    }
                    petal_blade(out, &petal, flower.size, flower.size * fl.width, c, wind);
                }
                centre(out, &f, flower.size, fl.center_color, wind);
                if p.botanical && detail == Detail::Full {
                    florets(out, &f, flower.size, fl.center_color, wind);
                } else if p.botanical && detail == Detail::Bent {
                    // How far the florets' tips stand over the disk.
                    out.error = out.error.max(0.08 * flower.size);
                }
            }
            if cut {
                for uv in &mut out.leaves.uvs[v0 as usize..] {
                    *uv = if p.leaves.is_some_and(|l| l.shape == LeafShape::Shoot) {
                        OPAQUE
                    } else {
                        variant_uv(0, [0.5, 0.5])
                    };
                }
            }
            out.flower_count += 1;
            spans.flowers.push(Span {
                vertices: v0..out.leaves.positions.len() as u32,
                indices: i0..out.leaves.indices.len(),
                color: c,
            });
        }
    }
    if p.botanical {
        for (pieces, centre) in [(&spans.leaves, 0.25), (&spans.flowers, 0.75)] {
            for span in pieces {
                for i in span.vertices.clone() {
                    let uv = &mut out.leaves.uvs[i as usize];
                    uv[0] = centre + (uv[0] - 0.5) * 0.48;
                    uv[1] = 0.01 + uv[1] * 0.98;
                }
            }
        }
    }
    spans
}

/// The centreline bends under its own weight. Across it, the two halves
/// fold around the midrib and twist with increasing leverage towards the tip.
/// On fewer cells than [`LAMINA`]'s it grows `out.error` to the furthest any
/// of the full one's vertices lies from it.
#[allow(clippy::too_many_arguments)]
fn lamina(
    out: &mut PlantMesh,
    f: &Frame,
    [rows, columns]: [u32; 2],
    len: f64,
    width: f64,
    leaf: Option<&LeafOutline>,
    twist: f64,
    color: [f32; 3],
    wind: [f32; 8],
) {
    let petal = leaf.is_none();
    let mut verts = Vec::with_capacity(153);
    let mut tris = Vec::with_capacity(768);
    let point = |u: f64, t: f64| {
        let arc = double::sin_cos(double::PI * t).0.max(0.);
        let profile = match leaf {
            None => {
                let tip = (t - 0.81).max(0.) / 0.22;
                (0.13 + 1.08 * t) * (1. - tip * tip).sqrt()
            }
            Some(o) => o.envelope(t),
        };
        let w = width * profile;
        // Occasional missing margin; the texture cuts its lobes and teeth.
        let edge = if petal {
            1.
        } else {
            let bite = (1. - (t - 0.53 - 0.31 * twist).abs() * 14.).max(0.);
            1. - u * u * 0.21 * bite * (twist * u).max(0.)
        };
        let x = w * u * 0.5 * edge + width * 0.11 * twist * t * t;
        let y = len
            * t
            * if petal {
                let notch = 0.5 + 0.5 * double::sin_cos(10. * u + twist).0;
                let t3 = t * t * t;
                1. - 0.055 * u * u * t * t - 0.023 * notch * t3 * t3
            } else {
                1.
            };
        let wave = double::sin_cos(15. * t + twist * 3. + u).0;
        let fold = if petal {
            0.14 * u * u + 0.033 * double::sin_cos(11. * u + twist + t).0 * t
        } else {
            let lateral = lateral_phase(u, t);
            let ridge = (1. - (lateral - lateral.round()).abs() / 0.22).max(0.);
            0.13 * u.abs() + 0.045 * (1. - u.abs() * 4.).max(0.) + 0.016 * ridge * (1. - u.abs())
        };
        let arch = if petal {
            0.09 * arc - (0.065 + 0.13 * twist) * t * t
        } else {
            (0.055 + 0.035 * twist) * arc - (0.09 + 0.14 * twist * twist) * t * t
        };
        let z = len * arch + w * (fold + 0.14 * twist * t * u + wave * 0.034 * u * u);
        DVec3::new(x, y, z)
    };
    let across = |i: u32, columns: u32| {
        let u = 2. * f64::from(i) / f64::from(columns) - 1.;
        // Resolve both sides of the raised midrib without adding a
        // second mesh or changing the wind anchors and cluster budget.
        if !petal && u.abs() == 0.25 {
            u * 0.32
        } else {
            u
        }
    };
    // Fewer rows crowd towards the ends, where the outline closes fastest.
    let up_to = |j: u32, rows: u32| {
        let t = f64::from(j) / f64::from(rows);
        if rows == LAMINA[0] {
            t
        } else {
            0.5 - 0.5 * double::sin_cos(double::PI * t).1
        }
    };
    for j in 0..=rows {
        let t = up_to(j, rows);
        for i in 0..=columns {
            let u = across(i, columns);
            let dx = point(u + 0.01, t) - point(u - 0.01, t);
            let dy = point(u, (t + 0.005).min(1.)) - point(u, (t - 0.005).max(0.));
            verts.push((
                point(u, t),
                dx.cross(dy).normalize_or(DVec3::Z),
                [(0.5 + 0.5 * u) as f32, (1. - t) as f32],
                (0.68 + 0.42 * t + 0.48 * t * (1. - t)) as f32,
            ));
            if j < rows && i < columns {
                let a = j * (columns + 1) + i;
                let b = a + columns + 1;
                tris.extend([a, a + 1, b, b, a + 1, b + 1]);
            }
        }
    }
    if [rows, columns] != LAMINA {
        for j in 0..=LAMINA[0] {
            for i in 0..=LAMINA[1] {
                let (u, along) = (across(i, LAMINA[1]), up_to(j, LAMINA[0]));
                // The point of the drawn triangle with the same place on
                // the leaf.
                let gx = (0.5 + 0.5 * u) * f64::from(columns);
                let c = (gx as u32).min(columns - 1);
                let r = (1..rows).take_while(|&r| up_to(r, rows) <= along).count() as u32;
                let (from, to) = (up_to(r, rows), up_to(r + 1, rows));
                let (s, t) = (gx - f64::from(c), (along - from) / (to - from));
                let at = |c: u32, r: u32| verts[(r * (columns + 1) + c) as usize].0;
                let (right, up) = (at(c + 1, r), at(c, r + 1));
                let drawn = if s + t <= 1. {
                    let own = at(c, r);
                    own + (right - own) * s + (up - own) * t
                } else {
                    let far = at(c + 1, r + 1);
                    far + (up - far) * (1. - s) + (right - far) * (1. - t)
                };
                out.error = out.error.max(drawn.distance(point(u, along)));
            }
        }
    }
    piece(out, f, &verts, &tris, color, wind);
}

pub(super) const FLORETS: u32 = 137;

/// Golden-angle packing keeps the pollen heads separated on a domed disk.
fn florets(out: &mut PlantMesh, f: &Frame, size: f64, color: [f32; 3], wind: [f32; 8]) {
    let mut verts = Vec::new();
    let mut tris = Vec::new();
    for k in 0..FLORETS {
        let area = (f64::from(k) + 0.5) / f64::from(FLORETS);
        let (s, c) = double::sin_cos(f64::from(k) * 2.399963229728653);
        let axis = DVec3::new(s, 0., c) * area.sqrt();
        let base = axis * 0.19 + DVec3::Y * (0.075 - 0.035 * area);
        let pollen = double::sin_cos(5.73 * f64::from(k)).0;
        let tip = base + axis * 0.024 + DVec3::Y * (0.064 - 0.026 * area + 0.013 * pollen);
        let first = verts.len() as u32;
        for ring in 0..2 {
            for i in 0..4 {
                let (a, b) = double::sin_cos(f64::from(i) * double::PI * 0.5 + pollen);
                let n = DVec3::new(a, 0., b);
                let (p, shade) = if ring == 0 {
                    (base + n * 0.008, 0.32)
                } else {
                    (tip + n * (0.015 + 0.003 * s), 0.66 + 0.31 * pollen as f32)
                };
                verts.push((p * size, n + DVec3::Y * 0.45, [0.5, 0.5], shade));
                if ring == 0 {
                    let l = first + i;
                    let r = first + (i + 1) % 4;
                    tris.extend([l, r, l + 4, r, r + 4, l + 4, l + 4, r + 4, first + 8]);
                }
            }
        }
        verts.push(((tip + DVec3::Y * 0.017) * size, DVec3::Y, [0.5, 0.5], 1.42));
    }
    piece(out, f, &verts, &tris, color, wind);
}

fn frame(env: Option<&Envelope>, leaf: &Leaf, q: DQuat) -> Frame {
    Frame {
        origin: leaf.origin,
        q,
        dome: env.map(|e| e.outward(leaf.origin)),
    }
}

/// `q` rolled about its own length so its face turns `facing` (0..1) of
/// the way to the unit `light`, and `jitter` radians past that.
fn towards(q: DQuat, light: DVec3, facing: f64, jitter: f64) -> DQuat {
    let (y, z) = (q * DVec3::Y, q * DVec3::Z);
    // The light's direction in the plane the face can turn in.
    let flat = light - y * y.dot(light);
    let facing = facing.clamp(0.0, 1.0);
    if flat.length_squared() < 1e-8 || facing == 0.0 {
        return q;
    }
    let flat = flat.normalize();
    let roll = double::atan2(z.cross(flat).dot(y), z.dot(flat));
    (turn(y, roll * facing + jitter * facing) * q).normalize()
}

/// Vertices of a leaf-like piece in `f`'s frame: x across it, y along it,
/// z its face.
fn piece(
    out: &mut PlantMesh,
    f: &Frame,
    verts: &[(DVec3, DVec3, [f32; 2], f32)],
    tris: &[u32],
    color: [f32; 3],
    wind: [f32; 8],
) {
    let m = &mut out.leaves;
    let first = m.positions.len() as u32;
    for (p, n, uv, shade) in verts {
        let n = (f.q * *n).normalize_or(DVec3::Y);
        let n = match f.dome {
            // Bent towards the dome, keeping the side the piece faces.
            Some(d) => {
                let d = if d.dot(n) < 0.0 { -d } else { d };
                n.lerp(d, DOME).normalize_or(n)
            }
            None => n,
        };
        m.positions.push((f.origin + f.q * *p).as_vec3().to_array());
        m.normals.push(n.as_vec3().to_array());
        m.uvs.push(*uv);
        m.colors
            .push([color[0] * shade, color[1] * shade, color[2] * shade, 1.0]);
        out.leaf_wind.push(wind);
    }
    m.indices.extend(tris.iter().map(|i| first + i));
}

fn custom_piece(
    out: &mut PlantMesh,
    mesh: &Mesh,
    f: &Frame,
    scale: [f64; 3],
    color: [f32; 3],
    wind: [f32; 8],
) {
    let scale = DVec3::from(scale).max(DVec3::splat(1e-8));
    let verts: Vec<_> = mesh
        .positions
        .iter()
        .enumerate()
        .map(|(i, p)| {
            (
                DVec3::from(p.map(f64::from)) * scale,
                (DVec3::from(mesh.normals[i].map(f64::from)) / scale).normalize_or(DVec3::Y),
                mesh.uvs[i],
                1.0,
            )
        })
        .collect();
    let first = out.leaves.positions.len();
    piece(out, f, &verts, &mesh.indices, color, wind);
    for (i, c) in mesh.colors.iter().enumerate() {
        for (v, c) in out.leaves.colors[first + i].iter_mut().zip(c) {
            *v *= c;
        }
    }
}

/// A flower of `of` `across` from petal to petal, facing along `f`'s y at the
/// end of its stalk: a square that variant `v` of its texture cuts, cupped by
/// a fold from one corner to the other. A tree opens tens of thousands.
fn flower(
    out: &mut PlantMesh,
    f: &Frame,
    across: f64,
    of: &Flowers,
    v: u32,
    color: [f32; 3],
    wind: [f32; 8],
) {
    let (sin, cos) = double::sin_cos(of.cup * double::PI / 180.0);
    let (half, foot) = (0.5 * across * cos, DVec3::Y * of.stalk);
    let lift = 0.5 * across * sin * core::f64::consts::SQRT_2;
    let petals = [
        (-1.0, -1.0, 0.0),
        (1.0, -1.0, 1.0),
        (1.0, 1.0, 0.0),
        (-1.0, 1.0, 1.0),
    ]
    .map(|(x, z, up)| {
        (
            foot + DVec3::new(x * half, up * lift, z * half),
            DVec3::new(-x * sin, 1.0, -z * sin),
            variant_uv(v, [0.5 + 0.5 * x, 0.5 + 0.5 * z]),
            1.0,
        )
    });
    piece(out, f, &petals, &[0, 2, 1, 0, 3, 2], color, wind);
    if of.stalk > 0.0 {
        let (w, middle) = (0.016 * across, variant_uv(v, [0.5, 0.5]));
        let at = [DVec3::X * w, DVec3::X * -w, foot];
        let verts = at.map(|p| (p, DVec3::Z, middle, 1.0));
        piece(out, f, &verts, &[0, 2, 1], STALK, wind);
    }
}

/// A flower's stalk (linear).
const STALK: [f32; 3] = [0.11, 0.075, 0.03];

/// A flat triangle of a petal's area, blunt end out.
fn silhouette(
    out: &mut PlantMesh,
    f: &Frame,
    length: f64,
    width: f64,
    color: [f32; 3],
    wind: [f32; 8],
) {
    let [(a, x, _), (b, y, _)] = PETAL;
    let w = 0.5 * width * (x * b + y * (1.0 - a));
    let end = |s: f64| {
        (
            DVec3::new(s * w, length, 0.),
            DVec3::Z,
            [(0.5 + 0.5 * s) as f32, 0.],
            1.,
        )
    };
    let vertices = [(DVec3::ZERO, DVec3::Z, [0.5, 1.], 0.7), end(-1.), end(1.)];
    piece(out, f, &vertices, &[0, 2, 1], color, wind);
}

/// A petal's edge at two heights, widest near its blunt end, as (along,
/// across, shade).
const PETAL: [(f64, f64, f32); 2] = [(0.45, 0.62, 0.95), (0.84, 1.0, 1.03)];

/// A petal cupped along its midrib, darker at its foot: six vertices, four
/// triangles.
fn petal(out: &mut PlantMesh, f: &Frame, length: f64, width: f64, color: [f32; 3], wind: [f32; 8]) {
    let (w, cup) = (0.5 * width, 0.12 * width);
    let mut verts = vec![(DVec3::ZERO, DVec3::Z, [0.5, 1.0], 0.7)];
    for (along, across, shade) in PETAL {
        for side in [-1.0, 1.0] {
            verts.push((
                DVec3::new(side * across * w, along * length, cup * across),
                DVec3::new(-side * 0.35, 0.0, 1.0),
                [0.5 + 0.5 * (side * across) as f32, 1.0 - along as f32],
                shade,
            ));
        }
    }
    verts.push((
        DVec3::new(0.0, length, -cup),
        DVec3::new(0.0, 0.2, 1.0),
        [0.5, 0.0],
        1.12,
    ));
    let tris = [0, 2, 1, 1, 2, 4, 1, 4, 3, 3, 4, 5];
    piece(out, f, &verts, &tris, color, wind);
}

/// A leaf's polygon round its outline, cut by its texture's variant `v`:
/// cupped along its midrib, darker at its stem and drooping at its tip, on
/// six vertices; `flat`, the two triangles of its box.
#[allow(clippy::too_many_arguments)]
fn blade(
    out: &mut PlantMesh,
    f: &Frame,
    [length, width]: [f64; 2],
    hull: &Hull,
    flat: bool,
    v: u32,
    color: [f32; 3],
    wind: [f32; 8],
) {
    let (w, cup) = (0.5 * width, 0.12 * width);
    let rows = [
        (0.0, hull.stem, 0.0, 0.7),
        (hull.at, 1.0, cup, 0.97),
        (1.0, hull.tip, -cup, 1.12),
    ];
    let mut verts = Vec::with_capacity(6);
    for (along, across, bend, shade) in rows {
        if flat && along == hull.at {
            continue;
        }
        for side in [-1.0, 1.0] {
            verts.push((
                DVec3::new(
                    side * across * w,
                    along * length,
                    if flat { 0.0 } else { bend },
                ),
                DVec3::new(if flat { 0.0 } else { -side * 0.35 }, 0.0, 1.0),
                variant_uv(v, [0.5 + 0.5 * side * across, along]),
                shade,
            ));
        }
    }
    let tris = [0, 1, 2, 2, 1, 3, 2, 3, 4, 4, 3, 5];
    piece(
        out,
        f,
        &verts,
        &tris[..if flat { 6 } else { 12 }],
        color,
        wind,
    );
}

/// How many needles a tuft holds, and each one's width as a share of its
/// length (a pine needle is about 1.5 mm across and 10 cm long).
const NEEDLES: u32 = 4;
const NEEDLE_WIDTH: f64 = 0.04;

/// A tuft of [`NEEDLES`] needles from the frame's origin, each `length`
/// long, fanned round the tuft's stem (y) in a cone whose half-width at
/// their tips is `spread` of their length, the first along the face (z):
/// each a sliver from the shared root to its tip, widest a little short of
/// it. Normals lean out of the cone and up the face, as a needle lit from
/// either side.
fn needles(
    out: &mut PlantMesh,
    f: &Frame,
    length: f64,
    spread: f64,
    color: [f32; 3],
    wind: [f32; 8],
) {
    let mut verts = vec![(DVec3::ZERO, DVec3::Z, [0.5, 1.0], 0.75)];
    let mut tris = Vec::new();
    let w = 0.5 * NEEDLE_WIDTH * length;
    for k in 0..NEEDLES {
        let (sin, cos) = double::sin_cos(double::TAU * f64::from(k) / f64::from(NEEDLES));
        let out_dir = DVec3::new(sin, 0.0, cos);
        let tip = (DVec3::Y + out_dir * spread.clamp(0.0, 2.0)).normalize() * length;
        let side = DVec3::Y.cross(out_dir);
        let normal = (out_dir + DVec3::Z * 0.5).normalize();
        let first = verts.len() as u32;
        verts.push((tip * 0.85 + side * w, normal, [1.0, 0.15], 1.0));
        verts.push((tip, normal, [0.5, 0.0], 1.1));
        tris.extend([0, first, first + 1]);
    }
    piece(out, f, &verts, &tris, color, wind);
}

/// The most sprigs of needles a full shoot takes, two crossed on each twig,
/// and the angle its lesser twigs leave it at (degrees).
const SPRIGS: u32 = 14;
const FORK: f64 = 50.0;
/// The leaf a shoot of `length` and `width` bears (m²): what its size says
/// of how leafy it is, however long its needles are.
fn shoot_area(length: f64, width: f64) -> f64 {
    0.5 * length * (0.17 * width * width + 0.052 * length * length).sqrt()
}

/// A shoot stays attached as a unit in the wind: sprigs of needles, two
/// crossed on each twig, end to end along its own and on the lesser ones that
/// leave it, all round it, or to its two sides where its leaves stand in two
/// `rows`.
fn shoot(
    out: &mut PlantMesh,
    f: &Frame,
    [length, width]: [f64; 2],
    rows: u32,
    sprig: &Sprig,
    color: [f32; 3],
    wind: [f32; 8],
) {
    let area = shoot_area(length, width);
    let unit = sprig.size[0] * sprig.size[1] * sprig.fill;
    let twigs = ((0.5 * area / unit).round() as u32).clamp(2, SPRIGS / 2);
    let scale = (area / (f64::from(twigs * 2) * unit)).sqrt();
    let [across, along] = sprig.size.map(|s| s * scale);
    let mut verts = Vec::with_capacity(4 + 8 * twigs as usize);
    let mut tris = Vec::with_capacity(9 + 12 * twigs as usize);
    for k in 0..3 {
        let (s, c) = double::sin_cos(double::TAU * f64::from(k) / 3.0);
        let radial = DVec3::new(s, 0.0, c);
        verts.push((radial * length * 0.009, radial, OPAQUE, 0.42));
        tris.extend([k, (k + 1) % 3, 3]);
    }
    verts.push((DVec3::Y * length * 0.95, DVec3::Y, OPAQUE, 0.6));
    let core = ((length / along).round() as u32).clamp(1, twigs.div_ceil(2));
    for j in 0..twigs {
        let (root, dir, side) = if j < core {
            // The last ends where the shoot does.
            let from = (length - f64::from(j + 1) * along * 0.95).max(0.0);
            let (s, c) = double::sin_cos(f64::from(j) * 2.4);
            (DVec3::Y * from, DVec3::Y, DVec3::new(c, 0.0, s))
        } else {
            let k = j - core;
            let t = 0.06 + 0.72 * (f64::from(k) + 0.5) / f64::from(twigs - core);
            let round = if rows == 2 {
                0.5 * double::PI
                    + double::PI * f64::from(k)
                    + 0.5 * double::sin_cos(5.1 * f64::from(k)).0
            } else {
                2.399963229728653 * f64::from(k)
            };
            let (s, c) = double::sin_cos(round);
            let out = DVec3::new(s, 0.0, c);
            // Lower ones stand further out, as the older they are.
            let (s, c) = double::sin_cos((FORK + 14.0 * (0.5 - t)).to_radians());
            let dir = DVec3::Y * c + out * s;
            (DVec3::Y * (t * length), dir, out.cross(DVec3::Y))
        };
        let over = side.cross(dir);
        for (plane, (side, face)) in [(side, over), (over, -side)].into_iter().enumerate() {
            let first = verts.len() as u32;
            let picture = (j + plane as u32) % Sprig::PICTURES;
            for (u, t) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)] {
                // Lit as the round brush it stands for.
                let normal = face * 0.62 + side * (1.57 * (u - 0.5));
                verts.push((
                    root + dir * (t * along) + side * ((u - 0.5) * across),
                    normal.normalize(),
                    Sprig::uv(picture, [u, t]),
                    ((0.72 + 0.25 * t) / sprig.light) as f32,
                ));
            }
            tris.extend([first, first + 1, first + 2, first + 2, first + 1, first + 3]);
        }
    }
    piece(out, f, &verts, &tris, color, wind);
}

/// The needles that hold a far shoot's leaf, and half of one's width as a
/// share of the shoot's length.
const SHOOT: u32 = 24;
const SHOOT_NEEDLE: f64 = 0.018;

/// A shoot from where no needle of it covers a pixel: a cut-out's gaps would
/// close there and each sprig show as one broad leaf. [`SHOOT`] wide needles
/// all round it hold the same leaf, `one_of` several drawn, as a triangle of
/// the area and the mean shade of those it stands for, two and two as one
/// kite.
fn far_shoot(
    out: &mut PlantMesh,
    f: &Frame,
    [length, width]: [f64; 2],
    one_of: u32,
    color: [f32; 3],
    wind: [f32; 8],
) {
    let few = SHOOT / one_of;
    let mut verts = Vec::with_capacity(2 * few as usize);
    let mut tris = Vec::with_capacity(3 * few as usize);
    let y = DVec3::Y * length;
    let needle = |j: u32| {
        // One of each few along the twig, a place earlier in every second
        // few: the same place in each would leave whole sides bare.
        let k = (j + 1) * one_of - 1 - if one_of > 2 { j / 2 } else { 0 };
        let t = (f64::from(k) + 0.5) / f64::from(SHOOT);
        let (s, c) = double::sin_cos(f64::from(k) * 2.399963229728653);
        let radial = DVec3::new(s, 0.0, c);
        let root = y * (0.035 + 0.9 * t);
        let reach = (0.5 - 0.36 * (t * t * t)) * (0.9 + 0.1 * c);
        let tip = root + radial * width * reach + y * (0.34 * (1.0 - t * t));
        let side = radial.cross(DVec3::Y) * (length * SHOOT_NEEDLE);
        let face = (tip - root).cross(side).normalize_or(DVec3::Y);
        // They are spread evenly: by chance they would face the light more, or
        // less, than all of them do.
        let turn = (f64::from(j * 7 % few) + 0.5) / f64::from(few);
        let (sin, cos) = double::sin_cos(double::PI * (turn - 0.5));
        let normal = face * cos + side.normalize_or(DVec3::X) * sin;
        (root, tip, side, normal)
    };
    // Four places along the twig is half a turn round it: two needles
    // there are one kite across it.
    let apart = 4 / one_of;
    // All of them are a tenth wider, for the twigs that go.
    let wide = if one_of == 1 { 1.1 } else { f64::from(one_of) };
    for j in (0..few).filter(|j| j / apart % 2 == 0) {
        let (a, b) = (needle(j), needle(j + apart));
        let root = 0.5 * (a.0 + b.0);
        let side = 0.5 * (a.2 - b.2) * wide;
        let normal = (a.3 + b.3).normalize_or(DVec3::NEG_Y);
        let first = verts.len() as u32;
        verts.extend([
            (root + side, normal, OPAQUE, 0.77),
            (root - side, normal, OPAQUE, 0.77),
            (a.1, a.3, OPAQUE, 1.12),
            (b.1, b.3, OPAQUE, 1.12),
        ]);
        tris.extend([first, first + 1, first + 2, first + 1, first, first + 3]);
    }
    // All of them stray half a width from the needles they stand for.
    let strays = f64::from(one_of - 1).max(0.5);
    out.error = (out.error).max(strays * SHOOT_NEEDLE * length);
    piece(out, f, &verts, &tris, color, wind);
}

/// A quad for the needle-cluster texture, its stem at the bottom of the
/// image.
fn card(out: &mut PlantMesh, f: &Frame, length: f64, width: f64, color: [f32; 3], wind: [f32; 8]) {
    let w = 0.5 * width;
    piece(
        out,
        f,
        &[
            (DVec3::new(-w, length, 0.0), DVec3::Z, [0.0, 0.0], 1.0),
            (DVec3::new(-w, 0.0, 0.0), DVec3::Z, [0.0, 1.0], 1.0),
            (DVec3::new(w, 0.0, 0.0), DVec3::Z, [1.0, 1.0], 1.0),
            (DVec3::new(w, length, 0.0), DVec3::Z, [1.0, 0.0], 1.0),
        ],
        &[0, 1, 2, 0, 2, 3],
        color,
        wind,
    );
}

/// A flower's centre: a hexagon facing along its stem, a little above
/// the petals' roots.
fn centre(out: &mut PlantMesh, f: &Frame, size: f64, color: [f32; 3], wind: [f32; 8]) {
    let (r, lift) = (0.22 * size, 0.06 * size);
    let mut verts = vec![(DVec3::new(0.0, lift * 1.5, 0.0), DVec3::Y, [0.5, 0.5], 1.0)];
    let mut tris = Vec::new();
    for k in 0..6u32 {
        let (sin, cos) = double::sin_cos(double::TAU * f64::from(k) / 6.0);
        verts.push((
            DVec3::new(cos * r, lift, sin * r),
            DVec3::new(0.4 * cos, 1.0, 0.4 * sin),
            [0.5 + 0.5 * cos as f32, 0.5 + 0.5 * sin as f32],
            0.85,
        ));
        tris.extend([0, 1 + (k + 1) % 6, 1 + k]);
    }
    piece(out, f, &verts, &tris, color, wind);
}
