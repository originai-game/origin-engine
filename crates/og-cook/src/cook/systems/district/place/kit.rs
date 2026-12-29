//! What stands in a place's rooms: each thing's size, how it is reached,
//! what one does at it, and boxes to draw it by until a model takes its
//! place.
use glam::{DVec2, DVec3};
use og_shape::generators::Mesh;

/// What someone does at a thing, and where from its middle: metres to its
/// right and before it, facing `turn` radians off its own front.
pub(super) struct Use {
    pub kind: &'static str,
    pub role: &'static str,
    pub does: &'static str,
    pub at: [f64; 2],
    pub turn: f64,
    pub capacity: u32,
}

/// A light in a thing: its colour, its intensity (og.PointLight's), how far
/// it carries, and how high over the thing's origin and how far before it
/// it is.
pub(super) struct Light {
    pub color: [f64; 3],
    pub intensity: f64,
    pub distance: f64,
    pub height: f64,
    pub ahead: f64,
}

pub(super) struct Thing {
    pub name: &'static str,
    /// Its width, its depth along the way it faces, and its height.
    pub size: [f64; 3],
    /// Its foot over the floor; what hangs, its top under the ceiling.
    pub up: f64,
    /// What is kept free before it.
    pub front: f64,
    /// Whether it is in a body's way.
    pub solid: bool,
    pub uses: &'static [Use],
    pub light: Option<Light>,
    /// Boxes by label: the middle of each one's foot, and its size.
    boxes: &'static [(&'static str, [f64; 3], [f64; 3])],
}

const TURNED: f64 = std::f64::consts::PI;

/// Every thing; a piece's kind is its place here.
pub(super) static THINGS: &[Thing] = &[
    Thing {
        name: "table",
        size: [1.3, 0.8, 0.76],
        up: 0.0,
        front: 0.0,
        solid: true,
        uses: &[],
        light: None,
        boxes: &[
            ("wood", [0.0, 0.7, 0.0], [1.3, 0.06, 0.8]),
            ("wood", [-0.55, 0.0, -0.3], [0.08, 0.7, 0.08]),
            ("wood", [0.55, 0.0, -0.3], [0.08, 0.7, 0.08]),
            ("wood", [-0.55, 0.0, 0.3], [0.08, 0.7, 0.08]),
            ("wood", [0.55, 0.0, 0.3], [0.08, 0.7, 0.08]),
            ("wood", [0.0, 0.14, 0.0], [1.04, 0.07, 0.06]),
        ],
    },
    Thing {
        name: "stool",
        size: [0.38, 0.38, 0.46],
        up: 0.0,
        front: 0.0,
        // One walks up to it to sit, so it stands in nobody's way.
        solid: false,
        uses: &[Use {
            kind: "eat",
            role: "",
            does: "sit",
            at: [0.0, 0.0],
            turn: 0.0,
            capacity: 1,
        }],
        light: None,
        boxes: &[
            ("wood", [0.0, 0.41, 0.0], [0.38, 0.05, 0.38]),
            ("wood", [-0.14, 0.0, -0.14], [0.05, 0.41, 0.05]),
            ("wood", [0.14, 0.0, -0.14], [0.05, 0.41, 0.05]),
            ("wood", [-0.14, 0.0, 0.14], [0.05, 0.41, 0.05]),
            ("wood", [0.14, 0.0, 0.14], [0.05, 0.41, 0.05]),
        ],
    },
    Thing {
        name: "counter",
        size: [2.4, 0.6, 1.08],
        up: 0.0,
        front: 0.0,
        solid: true,
        // Behind it, before the shelf.
        uses: &[Use {
            kind: "work",
            role: "keeper",
            does: "serve",
            at: [0.0, -0.775],
            turn: 0.0,
            capacity: 1,
        }],
        light: None,
        boxes: &[
            ("wood", [0.0, 0.0, 0.0], [2.28, 1.0, 0.46]),
            ("wood", [0.0, 1.0, 0.0], [2.4, 0.08, 0.6]),
            ("wood", [0.0, 0.0, 0.25], [2.32, 0.12, 0.06]),
            ("wood", [-1.12, 0.12, 0.25], [0.1, 0.88, 0.05]),
            ("wood", [0.0, 0.12, 0.25], [0.1, 0.88, 0.05]),
            ("wood", [1.12, 0.12, 0.25], [0.1, 0.88, 0.05]),
        ],
    },
    Thing {
        name: "shelf",
        size: [1.8, 0.36, 2.0],
        up: 0.0,
        front: 0.8,
        solid: true,
        uses: &[],
        light: None,
        boxes: &[
            ("wood", [-0.87, 0.0, 0.0], [0.06, 2.0, 0.36]),
            ("wood", [0.87, 0.0, 0.0], [0.06, 2.0, 0.36]),
            ("wood", [0.0, 0.0, -0.165], [1.7, 2.0, 0.03]),
            ("wood", [0.0, 0.1, 0.0], [1.7, 0.04, 0.34]),
            ("wood", [0.0, 0.6, 0.0], [1.7, 0.04, 0.34]),
            ("wood", [0.0, 1.1, 0.0], [1.7, 0.04, 0.34]),
            ("wood", [0.0, 1.58, 0.0], [1.7, 0.04, 0.34]),
            ("stone", [-0.6, 1.14, 0.02], [0.16, 0.26, 0.16]),
            ("iron", [-0.3, 1.14, 0.02], [0.12, 0.2, 0.12]),
            ("stone", [0.1, 1.14, 0.02], [0.2, 0.18, 0.2]),
            ("cloth", [0.5, 0.64, 0.02], [0.4, 0.24, 0.26]),
            ("stone", [-0.45, 0.64, 0.02], [0.22, 0.3, 0.22]),
        ],
    },
    Thing {
        name: "barrel",
        size: [0.62, 0.62, 0.9],
        up: 0.0,
        front: 0.0,
        solid: true,
        uses: &[],
        light: None,
        boxes: &[
            ("wood", [0.0, 0.0, 0.0], [0.44, 0.88, 0.58]),
            ("wood", [0.0, 0.0, 0.0], [0.58, 0.88, 0.44]),
            ("wood", [0.0, 0.0, 0.0], [0.53, 0.9, 0.53]),
            ("iron", [0.0, 0.18, 0.0], [0.55, 0.05, 0.55]),
            ("iron", [0.0, 0.66, 0.0], [0.55, 0.05, 0.55]),
        ],
    },
    Thing {
        name: "hearth",
        size: [1.7, 0.6, 2.0],
        up: 0.0,
        front: 0.8,
        solid: true,
        uses: &[Use {
            kind: "meet",
            role: "",
            does: "warm",
            at: [0.0, 0.75],
            turn: TURNED,
            capacity: 2,
        }],
        light: Some(Light {
            color: [1.0, 0.45, 0.16],
            intensity: 0.05,
            distance: 7.0,
            height: 0.6,
            ahead: 0.42,
        }),
        boxes: &[
            ("stone", [-0.67, 0.0, 0.0], [0.36, 1.25, 0.6]),
            ("stone", [0.67, 0.0, 0.0], [0.36, 1.25, 0.6]),
            ("stone", [0.0, 1.25, 0.0], [1.7, 0.75, 0.6]),
            ("wood", [0.0, 1.22, 0.06], [1.7, 0.12, 0.62]),
            ("stone", [0.0, 0.0, -0.25], [0.98, 1.25, 0.1]),
            ("stone", [0.0, 0.0, 0.0], [0.98, 0.12, 0.6]),
            ("wood", [0.0, 0.12, -0.05], [0.6, 0.12, 0.12]),
            ("wood", [0.1, 0.12, 0.08], [0.5, 0.1, 0.1]),
            ("fire", [0.0, 0.22, 0.0], [0.42, 0.16, 0.16]),
        ],
    },
    Thing {
        name: "range",
        size: [1.3, 0.66, 0.9],
        up: 0.0,
        front: 0.8,
        solid: true,
        uses: &[Use {
            kind: "work",
            role: "cook",
            does: "cook",
            at: [0.0, 0.75],
            turn: TURNED,
            capacity: 1,
        }],
        light: Some(Light {
            color: [1.0, 0.45, 0.16],
            intensity: 0.02,
            distance: 4.0,
            height: 0.45,
            ahead: 0.45,
        }),
        boxes: &[
            ("stone", [-0.5, 0.0, 0.0], [0.3, 0.8, 0.66]),
            ("stone", [0.5, 0.0, 0.0], [0.3, 0.8, 0.66]),
            ("stone", [0.0, 0.0, -0.13], [0.7, 0.8, 0.4]),
            ("iron", [0.0, 0.8, 0.0], [1.3, 0.1, 0.66]),
            ("fire", [0.0, 0.14, 0.1], [0.5, 0.14, 0.12]),
            ("iron", [0.3, 0.9, 0.0], [0.34, 0.24, 0.34]),
        ],
    },
    Thing {
        name: "cupboard",
        size: [1.1, 0.5, 1.9],
        up: 0.0,
        front: 0.7,
        solid: true,
        uses: &[],
        light: None,
        boxes: &[
            ("wood", [0.0, 0.08, 0.0], [1.06, 1.74, 0.46]),
            ("wood", [0.0, 1.82, 0.0], [1.1, 0.08, 0.5]),
            ("wood", [0.0, 0.0, 0.0], [1.1, 0.1, 0.5]),
            ("wood", [-0.26, 0.2, 0.235], [0.46, 1.5, 0.03]),
            ("wood", [0.26, 0.2, 0.235], [0.46, 1.5, 0.03]),
            ("iron", [-0.06, 0.95, 0.255], [0.03, 0.12, 0.03]),
            ("iron", [0.06, 0.95, 0.255], [0.03, 0.12, 0.03]),
        ],
    },
    Thing {
        name: "bed",
        size: [1.1, 2.05, 0.95],
        up: 0.0,
        front: 0.7,
        solid: true,
        uses: &[Use {
            kind: "home",
            role: "",
            does: "sleep",
            at: [0.0, 1.45],
            turn: TURNED,
            capacity: 1,
        }],
        light: None,
        boxes: &[
            ("wood", [0.0, 0.0, -0.99], [1.1, 0.95, 0.06]),
            ("wood", [0.0, 0.0, 0.99], [1.1, 0.55, 0.06]),
            ("wood", [0.0, 0.22, 0.0], [1.06, 0.12, 1.94]),
            ("cloth", [0.0, 0.34, 0.0], [0.98, 0.18, 1.9]),
            ("cloth", [0.0, 0.5, 0.3], [1.06, 0.06, 1.3]),
            ("cloth", [0.0, 0.52, -0.72], [0.66, 0.11, 0.36]),
        ],
    },
    Thing {
        name: "chest",
        size: [0.95, 0.5, 0.55],
        up: 0.0,
        front: 0.6,
        solid: true,
        uses: &[],
        light: None,
        boxes: &[
            ("wood", [0.0, 0.0, 0.0], [0.91, 0.36, 0.46]),
            ("wood", [0.0, 0.36, 0.0], [0.95, 0.19, 0.5]),
            ("iron", [-0.3, 0.0, 0.0], [0.06, 0.56, 0.51]),
            ("iron", [0.3, 0.0, 0.0], [0.06, 0.56, 0.51]),
        ],
    },
    Thing {
        name: "lamp",
        size: [0.36, 0.36, 0.5],
        up: 0.0,
        front: 0.0,
        solid: false,
        uses: &[],
        light: Some(Light {
            color: [1.0, 0.72, 0.42],
            intensity: 0.06,
            distance: 9.0,
            height: -0.39,
            ahead: 0.0,
        }),
        boxes: &[
            ("iron", [0.0, -0.28, 0.0], [0.02, 0.28, 0.02]),
            ("iron", [0.0, -0.31, 0.0], [0.24, 0.03, 0.24]),
            ("lamp", [0.0, -0.47, 0.0], [0.15, 0.16, 0.15]),
            ("iron", [0.0, -0.5, 0.0], [0.24, 0.03, 0.24]),
        ],
    },
    Thing {
        name: "sconce",
        size: [0.2, 0.2, 0.4],
        up: 1.85,
        front: 0.0,
        solid: false,
        uses: &[],
        light: Some(Light {
            color: [1.0, 0.72, 0.42],
            intensity: 0.04,
            distance: 7.0,
            height: 0.22,
            ahead: 0.03,
        }),
        boxes: &[
            ("iron", [0.0, 0.0, -0.09], [0.1, 0.4, 0.02]),
            ("iron", [0.0, 0.08, 0.0], [0.03, 0.03, 0.18]),
            ("iron", [0.0, 0.11, 0.03], [0.14, 0.02, 0.14]),
            ("lamp", [0.0, 0.13, 0.03], [0.09, 0.18, 0.09]),
        ],
    },
];

pub(super) fn kind(name: &str) -> Option<usize> {
    THINGS.iter().position(|t| t.name == name)
}

impl Thing {
    /// Its boxes as a mesh per label, uvs in metres.
    pub fn meshes(&self) -> Vec<(&'static str, Mesh)> {
        let mut out: Vec<(&'static str, Mesh)> = Vec::new();
        for (label, foot, size) in self.boxes {
            let at = match out.iter().position(|(l, _)| l == label) {
                Some(i) => i,
                None => {
                    out.push((label, Mesh::default()));
                    out.len() - 1
                }
            };
            let [x, y, z] = *foot;
            cuboid(
                &mut out[at].1,
                DVec3::new(x, y + size[1] / 2.0, z),
                DVec3::from(*size) / 2.0,
                *label == "stone",
            );
        }
        out
    }
}

/// Appends a box about `c`, `half` its size. Its uvs' v runs along each
/// face's longer side, as a pattern's grain does, or of a `coursed` box up
/// its sides, as courses are laid.
pub(super) fn cuboid(m: &mut Mesh, c: DVec3, half: DVec3, coursed: bool) {
    for (n, u) in [
        (DVec3::X, DVec3::NEG_Z),
        (DVec3::NEG_X, DVec3::Z),
        (DVec3::Y, DVec3::X),
        (DVec3::NEG_Y, DVec3::X),
        (DVec3::Z, DVec3::X),
        (DVec3::NEG_Z, DVec3::NEG_X),
    ] {
        let v = n.cross(u);
        let reach = |a: DVec3| (a.abs() * half).element_sum();
        let (hu, hv) = (reach(u), reach(v));
        let first = m.positions.len() as u32;
        for (s, t) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            let p = c + n * reach(n) + u * (s * hu) + v * (t * hv);
            let across = DVec2::new(s * hu, -t * hv);
            let uv = if coursed || hv >= hu {
                across
            } else {
                across.perp()
            };
            m.positions.push(p.as_vec3().to_array());
            m.normals.push(n.as_vec3().to_array());
            m.uvs.push(uv.as_vec2().to_array());
        }
        m.indices.extend([0, 1, 2, 0, 2, 3].map(|i: u32| first + i));
    }
}
