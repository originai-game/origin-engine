//! Shared smooth SDF blend operators and Kuhn 6-tetrahedra cube decomposition:
//! the engine's one copy, used by both `og-shape` (`SdfBlend`) and `og-worldgen`
//! (carved terrain volumes).

/// Six canonical Kuhn tetrahedra decomposing a unit cube (`0..8`) along its
/// main diagonal `(0,0,0) -> (1,1,1)`. Guaranteed face-compatible across
/// adjacent cubes with no ambiguity table.
///
/// Cube corner index encoding: bit 0 = `+X`, bit 1 = `+Y`, bit 2 = `+Z`.
pub const KUHN_TETS: [[usize; 4]; 6] = [
    [0, 1, 3, 7],
    [0, 1, 5, 7],
    [0, 2, 3, 7],
    [0, 2, 6, 7],
    [0, 4, 5, 7],
    [0, 4, 6, 7],
];

/// Polynomial smooth minimum over `k` metres (Quilez 2013).
/// Falls back to exact `a.min(b)` when `k <= 0.0` or `|a - b| >= k`.
#[inline]
pub fn smin(a: f64, b: f64, k: f64) -> f64 {
    if k <= 0.0 {
        return a.min(b);
    }
    let h = (k - (a - b).abs()).max(0.0) / k;
    a.min(b) - h * h * k * 0.25
}

/// Polynomial smooth maximum over `k` metres.
/// Falls back to exact `a.max(b)` when `k <= 0.0`.
#[inline]
pub fn smax(a: f64, b: f64, k: f64) -> f64 {
    -smin(-a, -b, k)
}

/// Stack-allocated partition of a tetrahedron's four corners into inside and
/// outside groups (preserving corner order).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TetPartition {
    inside: [usize; 4],
    inside_len: usize,
    outside: [usize; 4],
    outside_len: usize,
}

impl TetPartition {
    /// Corners classified as inside (`is_inside(corner) == true`).
    #[inline]
    pub fn inside(&self) -> &[usize] {
        &self.inside[..self.inside_len]
    }

    /// Corners classified as outside (`is_inside(corner) == false`).
    #[inline]
    pub fn outside(&self) -> &[usize] {
        &self.outside[..self.outside_len]
    }
}

/// Partitions a tetrahedron's four corners into inside and outside groups
/// without heap allocation, preserving the order in `tet`.
#[inline]
pub fn partition_tet(tet: [usize; 4], mut is_inside: impl FnMut(usize) -> bool) -> TetPartition {
    let mut inside = [0usize; 4];
    let mut outside = [0usize; 4];
    let mut inside_len = 0usize;
    let mut outside_len = 0usize;
    for corner in tet {
        if is_inside(corner) {
            inside[inside_len] = corner;
            inside_len += 1;
        } else {
            outside[outside_len] = corner;
            outside_len += 1;
        }
    }
    TetPartition {
        inside,
        inside_len,
        outside,
        outside_len,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn smooth_min_max_contract() {
        assert_eq!(smin(1.0, 3.0, 0.0), 1.0);
        assert_eq!(smin(1.0, 3.0, -1.0), 1.0);
        assert_eq!(smin(1.0, 3.0, 2.0), 1.0);
        assert!((smin(2.0, 2.0, 1.0) - 1.75).abs() < 1e-12);
        assert_eq!(smax(1.0, 3.0, 0.0), 3.0);
        assert!((smax(2.0, 2.0, 1.0) - 2.25).abs() < 1e-12);
    }

    #[test]
    fn kuhn_tets_partition_preserves_order() {
        let p = partition_tet(KUHN_TETS[0], |c| c == 0 || c == 3);
        assert_eq!(p.inside(), &[0, 3]);
        assert_eq!(p.outside(), &[1, 7]);
        let all_in = partition_tet(KUHN_TETS[5], |_| true);
        assert_eq!(all_in.inside(), &[0, 4, 6, 7]);
        assert!(all_in.outside().is_empty());
    }
}
