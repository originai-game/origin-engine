//! Creatures: a body grown from a description of its limbs ([`Creature`])
//! as closed surfaces with uvs, a skeleton with its joints' ranges, skin
//! weights, collision capsules and the coat's lay, length, density and
//! roots. The same code grows every body plan the description can say.

mod blade;
mod body;
mod desc;
mod field;
mod paint;
mod skin;
mod surface;

pub use body::Joint;
pub use desc::{
    Blade, Blades, Bone, Creature, Limb, Look, MAX_BLADES, MAX_BONES, MAX_LIMBS, MAX_SAMPLES,
    MAX_TEXELS, Mark, Mass, MassKind, Scales, Section, Tone,
};

use super::Mesh;
use body::Body;
use field::Field;
use glam::DVec3;

/// One closed surface of a creature, bound to its skeleton.
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    /// As described; empty is the body.
    pub name: String,
    pub mesh: Mesh,
    /// Four bones and their weights per vertex, heaviest first, summing to 1.
    pub joints: Vec<[u16; 4]>,
    pub weights: Vec<[f32; 4]>,
    pub coat: Coat,
    /// Its paint, if the description asks for any and it has some.
    pub maps: Option<Maps>,
}

/// Square images over a part's uvs, rows from the top, rgba each.
#[derive(Clone, Debug, PartialEq)]
pub struct Maps {
    pub side: u32,
    /// sRGB, opacity in alpha.
    pub color: Vec<u8>,
    /// In the uvs' tangent frame, green up the image.
    pub normal: Vec<u8>,
    /// Occlusion, roughness and metalness.
    pub orm: Vec<u8>,
}

/// Where and how a part's coat grows, per vertex.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Coat {
    /// The way it grows, off the skin as far as it stands (unit; zero where
    /// it has no lay and does not stand).
    pub flow: Vec<[f32; 3]>,
    /// Metres.
    pub length: Vec<f32>,
    /// 0..1.
    pub density: Vec<f32>,
    /// Roots spread by density: a triangle, and its second and third
    /// corners' shares.
    pub roots: Vec<(u32, [f32; 2])>,
}

/// A bone's flesh as a capsule, at rest.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Capsule {
    pub bone: usize,
    pub a: DVec3,
    pub b: DVec3,
    pub radius: f64,
}

/// A limb the body stands on.
#[derive(Clone, Debug, PartialEq)]
pub struct Leg {
    /// Its bones, from the one at the body to the one that stands.
    pub bones: Vec<usize>,
    /// The lowest point under its last bone at rest.
    pub sole: DVec3,
}

/// A grown creature, standing on y = 0.
#[derive(Clone, Debug, PartialEq)]
pub struct Grown {
    /// The body first, then the others in the order they are described.
    pub parts: Vec<Part>,
    /// Parents before children.
    pub skeleton: Vec<Joint>,
    pub capsules: Vec<Capsule>,
    pub legs: Vec<Leg>,
}

/// Grows `c`; the reason names what cannot be.
pub fn creature(c: &Creature) -> Result<Grown, String> {
    c.check()?;
    let mut body = Body::of(c);
    body.stands(c)?;
    let mut names: Vec<String> = vec![c.limbs[0].part.clone()];
    for s in &body.strands {
        for part in core::iter::once(&s.part).chain(s.blobs.iter().map(|b| &b.mass.part)) {
            if !part.is_empty() && !names.contains(part) {
                names.push(part.clone());
            }
        }
    }
    // Each part's net and the cell it was sampled at.
    let mut nets = Vec::with_capacity(names.len());
    let mut cells = Vec::with_capacity(names.len());
    for name in &names {
        let cell = c.cell * c.scale;
        let field = Field::of(name, &body.strands, cell);
        // A part of its own (an eye, an antler) gets the samples its
        // thinnest flesh needs.
        let small = field.finest(cell, *name == names[0]);
        nets.push(surface::net(name, &field, small)?);
        cells.push(small);
    }
    let mut legs = skin::legs(c, &nets, &body);
    // Onto the ground: the lowest foot, or without feet the lowest flesh.
    let ground = legs
        .iter()
        .map(|l| l.sole.y)
        .reduce(f64::min)
        .unwrap_or_else(|| {
            nets.iter()
                .flat_map(|n| &n.points)
                .map(|p| p.y)
                .fold(f64::INFINITY, f64::min)
        });
    let rise = DVec3::Y * -ground;
    body.shift(rise);
    legs.iter_mut().for_each(|l| l.sole += rise);
    let mut parts = Vec::with_capacity(names.len());
    for ((name, net), &cell) in names.iter().zip(&mut nets).zip(&cells) {
        net.points.iter_mut().for_each(|p| *p += rise);
        let field = Field::of(name, &body.strands, cell);
        let mut part = skin::bind(name, &field, net, cell)?;
        skin::plant(&mut part, c.seed, c.roots);
        part.maps = paint::flesh(c, &field, &part, cell);
        parts.push(part);
    }
    let capsules = skin::capsules(&parts, &body);
    for (mut part, rows) in blade::parts(c, &body.strands) {
        part.maps = paint::blades(c, &rows);
        parts.push(part);
    }
    Ok(Grown {
        capsules,
        parts,
        skeleton: body.joints,
        legs,
    })
}
