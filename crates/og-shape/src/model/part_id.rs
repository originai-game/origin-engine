//! Canonical coordinate contract (`m` + `+Y-up` + `+Z-front`), semantic
//! [`PartId`] handles, and [`AnchorRef`] descriptors for `og-shape` v2.

use glam::DVec3;
use std::fmt;

/// Canonical length unit for `og-shape` v2 (`"m"` — metres).
pub const COORD_UNIT: &str = "m";

/// Canonical up axis (`+Y-up`).
pub const UP_AXIS: [f64; 3] = [0.0, 1.0, 0.0];

/// Canonical front axis (`+Z-front`).
pub const FRONT_AXIS: [f64; 3] = [0.0, 0.0, 1.0];

/// Canonical coordinate conversion helpers between internal mm/+Z-up kernel
/// solids and canonical engine space (`m`, `+Y-up`, `+Z-front`, right-handed).
pub struct CoordFrame;

impl CoordFrame {
    /// Converts a point from legacy kernel millimetres (`+Z-up`) to canonical
    /// engine metres (`+Y-up`, `+Z-front`, right-handed).
    #[inline]
    pub fn mm_z_up_to_canonical_m(p: DVec3) -> DVec3 {
        DVec3::new(p.x * 0.001, p.z * 0.001, -p.y * 0.001)
    }

    /// Converts a point from canonical engine metres (`+Y-up`, `+Z-front`) to
    /// internal kernel millimetres (`+Z-up`).
    #[inline]
    pub fn canonical_m_to_mm_z_up(p: DVec3) -> DVec3 {
        DVec3::new(p.x * 1000.0, -p.z * 1000.0, p.y * 1000.0)
    }
}

/// Stable semantic identifier for a part inside a procedural model or assembly.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PartId(pub String);

impl PartId {
    /// Creates a new semantic part identifier.
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    /// Returns the underlying string slice.
    #[inline]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for PartId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl From<&str> for PartId {
    fn from(s: &str) -> Self {
        Self(s.to_string())
    }
}

impl From<String> for PartId {
    fn from(s: String) -> Self {
        Self(s)
    }
}

/// Semantic axis-aligned face on a part's bounding box in canonical `+Y-up`, `+Z-front` space.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FaceKind {
    /// Right face (`+X`).
    PosX,
    /// Left face (`-X`).
    NegX,
    /// Top face (`+Y`).
    PosY,
    /// Bottom face (`-Y`).
    NegY,
    /// Front face (`+Z`).
    PosZ,
    /// Back face (`-Z`).
    NegZ,
}

impl FaceKind {
    /// Outward unit normal in canonical `+Y-up`, `+Z-front` space.
    #[inline]
    pub const fn normal(self) -> DVec3 {
        match self {
            FaceKind::PosX => DVec3::X,
            FaceKind::NegX => DVec3::NEG_X,
            FaceKind::PosY => DVec3::Y,
            FaceKind::NegY => DVec3::NEG_Y,
            FaceKind::PosZ => DVec3::Z,
            FaceKind::NegZ => DVec3::NEG_Z,
        }
    }
}

/// Semantic axis-aligned edge on a part's bounding box (12 box edges).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EdgeKind {
    /// Top-front edge (`+Y, +Z`, parameterized along `X`).
    TopFront,
    /// Top-back edge (`+Y, -Z`, parameterized along `X`).
    TopBack,
    /// Top-left edge (`+Y, -X`, parameterized along `Z`).
    TopLeft,
    /// Top-right edge (`+Y, +X`, parameterized along `Z`).
    TopRight,
    /// Bottom-front edge (`-Y, +Z`, parameterized along `X`).
    BottomFront,
    /// Bottom-back edge (`-Y, -Z`, parameterized along `X`).
    BottomBack,
    /// Bottom-left edge (`-Y, -X`, parameterized along `Z`).
    BottomLeft,
    /// Bottom-right edge (`-Y, +X`, parameterized along `Z`).
    BottomRight,
    /// Front-left vertical edge (`-X, +Z`, parameterized along `Y`).
    FrontLeft,
    /// Front-right vertical edge (`+X, +Z`, parameterized along `Y`).
    FrontRight,
    /// Back-left vertical edge (`-X, -Z`, parameterized along `Y`).
    BackLeft,
    /// Back-right vertical edge (`+X, -Z`, parameterized along `Y`).
    BackRight,
}

/// Axis-aligned bounding box of a part in canonical metres (`+Y-up`, `+Z-front`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PartBounds3 {
    /// Minimum corner `(x, y, z)` in metres.
    pub min: DVec3,
    /// Maximum corner `(x, y, z)` in metres.
    pub max: DVec3,
}

impl PartBounds3 {
    /// Constructs bounds from `min` and `max` corners.
    #[inline]
    pub fn new(min: DVec3, max: DVec3) -> Self {
        Self {
            min: min.min(max),
            max: min.max(max),
        }
    }

    /// Constructs symmetric bounds centred on `center` with `size` extents.
    #[inline]
    pub fn from_center_size(center: DVec3, size: DVec3) -> Self {
        let half = size * 0.5;
        Self::new(center - half, center + half)
    }

    /// Centre point of the bounding box.
    #[inline]
    pub fn center(self) -> DVec3 {
        (self.min + self.max) * 0.5
    }

    /// Extents `(dx, dy, dz)` of the bounding box.
    #[inline]
    pub fn size(self) -> DVec3 {
        self.max - self.min
    }

    /// Translates the bounds by `delta`.
    #[inline]
    pub fn translated(self, delta: DVec3) -> Self {
        Self {
            min: self.min + delta,
            max: self.max + delta,
        }
    }

    /// Evaluates a point on `face` at normalized coordinates `(u, v) in [0, 1]`.
    pub fn face_point(self, face: FaceKind, u: f64, v: f64) -> DVec3 {
        let lerp = |a: f64, b: f64, t: f64| a + (b - a) * t;
        match face {
            FaceKind::PosX => DVec3::new(
                self.max.x,
                lerp(self.min.y, self.max.y, v),
                lerp(self.min.z, self.max.z, u),
            ),
            FaceKind::NegX => DVec3::new(
                self.min.x,
                lerp(self.min.y, self.max.y, v),
                lerp(self.min.z, self.max.z, u),
            ),
            FaceKind::PosY => DVec3::new(
                lerp(self.min.x, self.max.x, u),
                self.max.y,
                lerp(self.min.z, self.max.z, v),
            ),
            FaceKind::NegY => DVec3::new(
                lerp(self.min.x, self.max.x, u),
                self.min.y,
                lerp(self.min.z, self.max.z, v),
            ),
            FaceKind::PosZ => DVec3::new(
                lerp(self.min.x, self.max.x, u),
                lerp(self.min.y, self.max.y, v),
                self.max.z,
            ),
            FaceKind::NegZ => DVec3::new(
                lerp(self.min.x, self.max.x, u),
                lerp(self.min.y, self.max.y, v),
                self.min.z,
            ),
        }
    }

    /// Evaluates a point along `edge` at parameter `t in [0, 1]`.
    pub fn edge_point(self, edge: EdgeKind, t: f64) -> DVec3 {
        let lerp = |a: f64, b: f64| a + (b - a) * t;
        match edge {
            EdgeKind::TopFront => DVec3::new(lerp(self.min.x, self.max.x), self.max.y, self.max.z),
            EdgeKind::TopBack => DVec3::new(lerp(self.min.x, self.max.x), self.max.y, self.min.z),
            EdgeKind::TopLeft => DVec3::new(self.min.x, self.max.y, lerp(self.min.z, self.max.z)),
            EdgeKind::TopRight => DVec3::new(self.max.x, self.max.y, lerp(self.min.z, self.max.z)),
            EdgeKind::BottomFront => {
                DVec3::new(lerp(self.min.x, self.max.x), self.min.y, self.max.z)
            }
            EdgeKind::BottomBack => {
                DVec3::new(lerp(self.min.x, self.max.x), self.min.y, self.min.z)
            }
            EdgeKind::BottomLeft => {
                DVec3::new(self.min.x, self.min.y, lerp(self.min.z, self.max.z))
            }
            EdgeKind::BottomRight => {
                DVec3::new(self.max.x, self.min.y, lerp(self.min.z, self.max.z))
            }
            EdgeKind::FrontLeft => DVec3::new(self.min.x, lerp(self.min.y, self.max.y), self.max.z),
            EdgeKind::FrontRight => {
                DVec3::new(self.max.x, lerp(self.min.y, self.max.y), self.max.z)
            }
            EdgeKind::BackLeft => DVec3::new(self.min.x, lerp(self.min.y, self.max.y), self.min.z),
            EdgeKind::BackRight => DVec3::new(self.max.x, lerp(self.min.y, self.max.y), self.min.z),
        }
    }

    /// Evaluates normalized fractional coordinates `[fx, fy, fz]` in `[0, 1]^3`.
    #[inline]
    pub fn bounds_point(self, frac: [f64; 3]) -> DVec3 {
        DVec3::new(
            self.min.x + (self.max.x - self.min.x) * frac[0],
            self.min.y + (self.max.y - self.min.y) * frac[1],
            self.min.z + (self.max.z - self.min.z) * frac[2],
        )
    }
}

/// Symbolic reference to a spatial anchor point on a part.
#[derive(Clone, Debug, PartialEq)]
pub enum AnchorRef {
    /// Point `(u, v)` on a semantic box face of `part`.
    PartFace {
        /// Referenced part.
        part: PartId,
        /// Semantic face.
        face: FaceKind,
        /// Normalized face coordinate `u` (`0.5` = centre).
        u: f64,
        /// Normalized face coordinate `v` (`0.5` = centre).
        v: f64,
    },
    /// Point `t` along a semantic box edge of `part`.
    PartEdge {
        /// Referenced part.
        part: PartId,
        /// Semantic edge.
        edge: EdgeKind,
        /// Parameter along the edge (`0.5` = midpoint).
        t: f64,
    },
    /// Point at fractional bounding-box coordinates `[fx, fy, fz]` of `part`.
    PartBounds {
        /// Referenced part.
        part: PartId,
        /// Normalized coordinates in `[0, 1]^3`.
        frac: [f64; 3],
    },
    /// Explicitly authored named anchor on `part` (e.g. `"door"`, `"seat"`, `"muzzle"`).
    NamedAnchor {
        /// Referenced part.
        part: PartId,
        /// Anchor name.
        name: String,
    },
}

impl AnchorRef {
    /// Returns the [`PartId`] referenced by this anchor.
    #[inline]
    pub fn part(&self) -> &PartId {
        match self {
            AnchorRef::PartFace { part, .. }
            | AnchorRef::PartEdge { part, .. }
            | AnchorRef::PartBounds { part, .. }
            | AnchorRef::NamedAnchor { part, .. } => part,
        }
    }
}
