//! The head hair grows on and hangs against, in its bone's space.
use super::super::Grown;
use super::super::skin::Hairline;
use crate::generators::Mesh;
use crate::mesh::Solid;
use crate::mesh::tree::{Tree, tri};
use glam::{DVec2, DVec3};
use std::collections::BTreeMap;

pub(super) struct Head {
    /// The skin of the head, then the rest of the person.
    solid: Solid,
    normals: Vec<DVec3>,
    skin: Mesh,
    /// How far inside the hairline each of the skin's vertices is, 0..1.
    grown: Vec<f32>,
    /// Between the eyes.
    pub eyes: DVec3,
    /// Where an ear's top meets the head, on the +x side.
    pub ear: DVec3,
    /// The scalp's extent.
    pub low: DVec3,
    pub high: DVec3,
}

/// Leaves hair only where the scalp reaches from the top of the head: the
/// mouth's lining shares its place in the layout.
fn one_piece(skin: &Mesh, grown: &mut [f32]) {
    let faces = skin.indices.as_chunks::<3>().0;
    let height = |i: &usize| skin.positions[*i][1];
    let top = (0..grown.len())
        .filter(|&i| grown[i] > 0.0)
        .max_by(|a, b| height(a).total_cmp(&height(b)));
    let mut held = vec![false; grown.len()];
    let Some(top) = top else { return };
    held[top] = true;
    loop {
        let mut more = false;
        for t in faces {
            let t = t.map(|i| i as usize);
            if t.iter().any(|&i| held[i]) {
                for i in t {
                    more |= grown[i] > 0.0 && !std::mem::replace(&mut held[i], grown[i] > 0.0);
                }
            }
        }
        if !more {
            break;
        }
    }
    for (g, held) in grown.iter_mut().zip(held) {
        *g *= f32::from(held);
    }
}

/// The nearest skin.
pub(super) struct Near {
    pub normal: DVec3,
    /// How far off it, negative inside.
    pub off: f64,
}

impl Head {
    pub fn new(on: &Grown, line: Hairline) -> Result<Self, String> {
        let bone = |name: &str| {
            (on.bones.iter())
                .find(|b| b.name == name)
                .map(|b| b.head)
                .ok_or_else(|| format!("hair needs the bone {name}"))
        };
        let origin = bone("Head")?;
        let eyes = (bone("LeftEye")? + bone("RightEye")?) / 2.0 - origin;
        let mut solid = Solid::default();
        let mut normals = Vec::new();
        for name in ["skin", "suit", "hands"] {
            let Some(p) = on.parts.iter().find(|p| p.name == name) else {
                continue;
            };
            let first = solid.positions.len() as u32;
            let wide = |v: &[f32; 3]| DVec3::from(v.map(f64::from));
            (solid.positions).extend(p.mesh.positions.iter().map(|v| wide(v) - origin));
            normals.extend(p.mesh.normals.iter().map(wide));
            let faces = p.mesh.indices.as_chunks::<3>().0.iter();
            // Hair goes no further down than the seat.
            let near = faces
                .map(|t| t.map(|i| i + first))
                .filter(|t| solid.positions[t[0] as usize].y > -0.75);
            solid.triangles.extend(near.collect::<Vec<_>>());
        }
        let own = (on.parts.iter())
            .find(|p| p.name == "skin")
            .ok_or("hair needs a head")?;
        let skin = Mesh {
            positions: solid.positions[..own.mesh.positions.len()]
                .iter()
                .map(|p| p.as_vec3().to_array())
                .collect(),
            indices: own.mesh.indices.clone(),
            ..Mesh::default()
        };
        let uv = |i: usize| DVec2::from(own.mesh.uvs[i].map(f64::from));
        let mut grown: Vec<f32> = (line.at(&own.mesh.uvs).iter())
            .map(|x| ((x - 0.35) / 0.5).clamp(0.0, 1.0))
            .collect();
        one_piece(&skin, &mut grown);
        let at = |i: usize| solid.positions[i];
        let scalp = || (0..grown.len()).filter(|&i| grown[i] > 0.0).map(at);
        let (low, high) = scalp().fold((DVec3::INFINITY, DVec3::NEG_INFINITY), |(lo, hi), p| {
            (lo.min(p), hi.max(p))
        });
        let ear = (0..grown.len())
            .min_by(|&a, &b| {
                let far = |i: usize| (uv(i) - DVec2::new(0.262, 0.37)).length_squared();
                far(a).total_cmp(&far(b))
            })
            .map(at)
            .ok_or("hair needs a head")?;
        Ok(Self {
            normals,
            skin,
            grown,
            eyes,
            ear: DVec3::new(ear.x.abs(), ear.y, ear.z),
            low,
            high,
            solid,
        })
    }

    /// The vertices of the head's skin, and of the whole person.
    pub fn points(&self) -> (&[DVec3], &[DVec3]) {
        let all = &self.solid.positions;
        (&all[..self.skin.positions.len()], all)
    }

    /// The skin hair grows on, and all that is as high as the forehead.
    pub fn crust(&self) -> impl Iterator<Item = DVec3> + '_ {
        let high = self.eyes.y + 0.02;
        (self.solid.positions.iter().zip(&self.grown))
            .filter(move |(p, grown)| **grown > 0.0 || p.y > high)
            .map(|(p, _)| *p)
    }

    pub fn tree(&self) -> Tree<'_> {
        Tree::new(&self.solid)
    }

    /// The scalp where `keep` holds for a face's middle, and its density.
    pub fn scalp(&self, keep: &dyn Fn(DVec3) -> bool) -> (Mesh, Vec<f32>) {
        let mut seen: BTreeMap<u32, u32> = BTreeMap::new();
        let mut out = Mesh::default();
        let mut density = Vec::new();
        for t in self.skin.indices.as_chunks::<3>().0 {
            let middle = t.map(|i| self.solid.positions[i as usize]);
            if t.iter().all(|&i| self.grown[i as usize] == 0.0)
                || !keep((middle[0] + middle[1] + middle[2]) / 3.0)
            {
                continue;
            }
            for &i in t {
                let k = *seen.entry(i).or_insert_with(|| {
                    out.positions.push(self.skin.positions[i as usize]);
                    density.push(self.grown[i as usize]);
                    density.len() as u32 - 1
                });
                out.indices.push(k);
            }
        }
        (out, density)
    }

    /// The skin a scalp covers, thinner parts as much less.
    pub fn area_of(&self, (mesh, density): &(Mesh, Vec<f32>)) -> f64 {
        let p = |i: u32| DVec3::from(mesh.positions[i as usize].map(f64::from));
        let faces = mesh.indices.as_chunks::<3>().0.iter();
        faces
            .map(|t| {
                let grown: f32 = t.iter().map(|&i| density[i as usize]).sum();
                (p(t[1]) - p(t[0])).cross(p(t[2]) - p(t[0])).length() / 6.0 * f64::from(grown)
            })
            .sum()
    }

    pub fn area(&self, keep: &dyn Fn(DVec3) -> bool) -> f64 {
        self.area_of(&self.scalp(keep))
    }

    pub fn near(&self, tree: &Tree<'_>, p: DVec3) -> Near {
        let Some((t, q, _)) = tree.nearest(p, 2.0) else {
            return Near {
                normal: DVec3::Y,
                off: f64::MAX,
            };
        };
        let [a, b, c] = tri(&self.solid, t);
        let (e, f, d) = (b - a, c - a, q - a);
        let n = e.cross(f);
        let all = n.length_squared().max(1e-24);
        let (v, w) = (d.cross(f).dot(n) / all, e.cross(d).dot(n) / all);
        let [na, nb, nc] = self.solid.triangles[t as usize].map(|i| self.normals[i as usize]);
        let normal = (na * (1.0 - v - w) + nb * v + nc * w).normalize_or(DVec3::Y);
        Near {
            normal,
            off: (p - q).length().copysign((p - q).dot(normal)),
        }
    }
}
