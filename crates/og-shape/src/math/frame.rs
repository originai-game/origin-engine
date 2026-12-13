//! A right-handed orthonormal frame: an origin and three axes.

use glam::DVec3;

/// A placement in space: an origin and right-handed orthonormal axes.
///
/// The zero value is not a valid frame; start from [`Frame::IDENTITY`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    /// Where the frame's local origin sits.
    pub origin: DVec3,
    /// Local +X.
    pub x: DVec3,
    /// Local +Y.
    pub y: DVec3,
    /// Local +Z.
    pub z: DVec3,
}

impl Default for Frame {
    fn default() -> Self {
        Self::IDENTITY
    }
}

impl Frame {
    /// The world frame.
    pub const IDENTITY: Frame = Frame {
        origin: DVec3::ZERO,
        x: DVec3::X,
        y: DVec3::Y,
        z: DVec3::Z,
    };

    /// A local point in world coordinates.
    pub fn point_to_world(&self, p: DVec3) -> DVec3 {
        self.origin + self.vector_to_world(p)
    }

    /// A local direction in world coordinates.
    pub fn vector_to_world(&self, v: DVec3) -> DVec3 {
        self.x * v.x + self.y * v.y + self.z * v.z
    }

    /// The frame `local`, given in this frame's coordinates, in world
    /// coordinates.
    pub fn compose(&self, local: &Frame) -> Frame {
        Frame {
            origin: self.point_to_world(local.origin),
            x: self.vector_to_world(local.x),
            y: self.vector_to_world(local.y),
            z: self.vector_to_world(local.z),
        }
    }

    /// The inverse placement: world coordinates in this frame's.
    /// `self.compose(&self.inverse())` is the identity, to rounding.
    pub fn inverse(&self) -> Frame {
        let t = |v: DVec3| DVec3::new(self.x.dot(v), self.y.dot(v), self.z.dot(v));
        Frame {
            origin: -t(self.origin),
            x: t(DVec3::X),
            y: t(DVec3::Y),
            z: t(DVec3::Z),
        }
    }
}
