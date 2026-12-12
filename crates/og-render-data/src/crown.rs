//! A tree's crown as its leaves' self-shadowing reads it
//! (foliage_canopy.wgsl `meshlet_crown`, after Hegeman, Premoze, Ashikhmin
//! and Drettakis, "Approximate ambient occlusion for trees", I3D 2006): an
//! ellipsoid of leaves placed at random, through which light dims by one
//! extinction. [`Crown::of`] makes it from the leaves as they are drawn:
//! the ellipsoid of their box, drawn in towards the outer silhouette
//! ([`CrownReach`]), and the extinction fitted, as the
//! paper fits it, to what the leaves themselves hide from each other.

use glam::Vec3;

mod leaf_surface;
pub use leaf_surface::{LeafImage, leaf_surface};

/// The directions a crown's reach is stated in ([`CrownReach`]): from
/// straight down to straight up, evenly over the direction's height.
pub const CROWN_BANDS: usize = 6;

/// A crown's outline about its centre (foliage_canopy.wgsl `crown_reach`):
/// in each of [`CROWN_BANDS`] directions, where its surface lies for the
/// light its leaves hide from each other, as a share of the crown
/// ellipsoid's radius that way, the same all the way round the trunk. The
/// ellipsoid is the leaves' box's, which a crown fills only when it is
/// one, and never evenly: its leaves thin out towards its longest twigs.
/// The surface leaves the longest twigs in the open:
/// a surface round every twig buries the leaves the eye sees
/// (a conifer's flank, whose needles spread over a third of its radius,
/// drew black). Each reach is one of 16 steps, so the header holds all of
/// them in one number ([`CrownReach::packed`]) and the CPU and the GPU
/// read the same crown.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CrownReach(pub [f32; CROWN_BANDS]);

impl Default for CrownReach {
    /// The ellipsoid itself.
    fn default() -> Self {
        CrownReach([1.0; CROWN_BANDS])
    }
}

impl CrownReach {
    /// The least reach and the step between two (foliage_canopy.wgsl
    /// `CROWN_REACH_MIN`, `CROWN_REACH_STEP`).
    const MIN: f32 = 0.2;
    const STEP: f32 = 0.08;

    fn step(reach: f32) -> u32 {
        ((reach - Self::MIN) / Self::STEP).round().clamp(0.0, 15.0) as u32
    }

    /// The reach of the leaves at `points` about `centre`, in the
    /// ellipsoid of `half_extents`: each band's 85th percentile of the points
    /// nearest its direction (so the outer crown silhouette bounds the volume
    /// instead of shrinking halfway into the canopy and inflating extinction),
    /// a band without any as its nearest neighbour with some.
    pub fn of(centre: Vec3, half_extents: Vec3, points: impl Iterator<Item = Vec3>) -> CrownReach {
        let mut bands: [Vec<f32>; CROWN_BANDS] = Default::default();
        for p in points {
            let q = (p - centre) / half_extents;
            let r = q.length();
            if r.is_finite() && r > 1e-6 {
                bands[Self::place(q.y / r).round() as usize].push(r);
            }
        }
        let reach = bands.map(|mut radii| {
            (!radii.is_empty()).then(|| {
                let nth = (radii.len() * 85 / 100).min(radii.len() - 1);
                *radii.select_nth_unstable_by(nth, f32::total_cmp).1
            })
        });
        let nearest = |k: usize| {
            (0..CROWN_BANDS)
                .filter_map(|j| Some((k.abs_diff(j), reach[j]?)))
                .min_by_key(|(d, _)| *d)
                .map_or(1.0, |(_, r)| r)
        };
        CrownReach(std::array::from_fn(|k| {
            Self::MIN + Self::STEP * Self::step(nearest(k)) as f32
        }))
    }

    /// Where a direction `up` high (its y over its length, in the
    /// ellipsoid's proportions) lies among the bands: 0 the first.
    fn place(up: f32) -> f32 {
        (up * 0.5 + 0.5).clamp(0.0, 1.0) * (CROWN_BANDS - 1) as f32
    }

    /// The reach towards a direction `up` high: linear between two bands.
    pub fn at(&self, up: f32) -> f32 {
        let at = Self::place(up);
        let band = (at as usize).min(CROWN_BANDS - 2);
        let t = at - band as f32;
        self.0[band] * (1.0 - t) + self.0[band + 1] * t
    }

    /// The bands as the header holds them: four bits each, the first
    /// lowest, a whole number a float states exactly.
    pub fn packed(&self) -> f32 {
        let bits = self.0.iter().rev();
        bits.fold(0u32, |bits, r| bits << 4 | Self::step(*r)) as f32
    }
}

/// A leaf triangle of a crown: its corners and the share of it its
/// material covers.
pub type CrownLeaf = ([Vec3; 3], f32);

fn covered_area(([a, b, c], coverage): &CrownLeaf) -> f32 {
    0.5 * (*b - *a).cross(*c - *a).length() * coverage
}

/// A crown about its centre: the half-extents of its ellipsoid (zero: no
/// crown), its reach, and its leaves' extinction per unit of length.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Crown {
    pub half_extents: Vec3,
    pub reach: CrownReach,
    pub extinction: f32,
}

/// The seven directions a point's light is gathered along about its axis
/// `z` and their weights (foliage_canopy.wgsl `meshlet_crown`: the axis,
/// then six at 50 degrees from it).
fn gather(z: Vec3) -> [(Vec3, f32); 7] {
    let x = (if z.y.abs() > 0.9 { Vec3::X } else { Vec3::Y })
        .cross(z)
        .normalize();
    let y = z.cross(x);
    std::array::from_fn(|k| {
        if k == 0 {
            return (z, 0.25);
        }
        let a = k as f32 * std::f32::consts::FRAC_PI_3;
        (z * 0.643 + (x * a.cos() + y * a.sin()) * 0.766, 0.125)
    })
}

/// The path inside the ellipsoid of half-extents `h` from the point `q`
/// (its position over `h`) along the unit `d` (foliage_canopy.wgsl
/// `meshlet_crown_path`).
fn path(q: Vec3, d: Vec3, h: Vec3) -> f32 {
    let e = d / h;
    let (qa, qb, qc) = (e.dot(e), q.dot(e), q.dot(q) - 1.0);
    let disc = qb * qb - qa * qc;
    if disc <= 0.0 {
        return 0.0;
    }
    let root = disc.sqrt();
    if qc < 0.0 {
        (root - qb) / qa
    } else if qb < 0.0 {
        2.0 * root / qa
    } else {
        0.0
    }
}

/// The leaves' area in a grid over the crown's box, as the light crosses
/// it: what the crown really hides, clumps, gaps and bare heart included.
struct Density {
    low: Vec3,
    cell: Vec3,
    /// Extinction per cell: half the covered one-sided area in it per
    /// unit of its volume (leaves facing every way, Ross's G of 1/2).
    cells: Vec<f32>,
}

impl Density {
    /// Cells along each side of the box.
    const SIDE: usize = 24;

    fn of(centre: Vec3, half: Vec3, leaves: &[CrownLeaf]) -> Density {
        let mut d = Density {
            low: centre - half,
            cell: half * 2.0 / Self::SIDE as f32,
            cells: vec![0.0; Self::SIDE.pow(3)],
        };
        for leaf in leaves {
            let (cells, share) = d.deposit(leaf);
            for i in cells.into_iter().flatten() {
                d.cells[i] += share;
            }
        }
        d
    }

    /// A quarter of the projected area at the middle and towards each corner.
    fn deposit(&self, leaf: &CrownLeaf) -> ([Option<usize>; 4], f32) {
        let [a, b, c] = leaf.0;
        let p = (a + b + c) / 3.0;
        let cells = [p, (p + a) * 0.5, (p + b) * 0.5, (p + c) * 0.5];
        let share = 0.125 * covered_area(leaf) / self.cell.element_product();
        (cells.map(|at| self.index(at)), share)
    }

    fn index(&self, p: Vec3) -> Option<usize> {
        let g = (p - self.low) / self.cell;
        let inside = g.cmpge(Vec3::ZERO).all() && g.cmplt(Vec3::splat(Self::SIDE as f32)).all();
        inside.then(|| (g.z as usize * Self::SIDE + g.y as usize) * Self::SIDE + g.x as usize)
    }

    /// The share of the light along the unit `d` that reaches `p`.
    fn open(&self, p: Vec3, d: Vec3) -> f32 {
        let step = 0.5 * self.cell.min_element();
        // Twice the box's diagonal: past it no ray is still to enter.
        let steps = (2.0 * Self::SIDE as f32 * self.cell.length() / step) as usize;
        // Every sample starts on a leaf inside the box. After leaving
        // this convex volume, the rest of the ray crosses no more cells.
        let crossed = (0..steps).map_while(|k| self.index(p + d * ((k as f32 + 0.5) * step)));
        (-step * crossed.map(|i| self.cells[i]).sum::<f32>()).exp()
    }
}

/// The directions the sun's light is fitted along beside a leaf's own
/// ([`gather`]): from every side, half way up the sky.
const SUNS: [Vec3; 4] = [
    Vec3::new(0.707, 0.707, 0.0),
    Vec3::new(-0.707, 0.707, 0.0),
    Vec3::new(0.0, 0.707, 0.707),
    Vec3::new(0.0, 0.707, -0.707),
];

/// The rays a fit weighs at a leaf: [`gather`]'s and [`SUNS`].
const RAYS: usize = 11;

/// One sampled leaf of a fit: how much it counts, and along each of its
/// rays the path inside the crown, the square root of the light that
/// really reaches the leaf, and the ray's weight.
struct Sample {
    weight: f32,
    rays: [(f32, f32, f32); RAYS],
}

impl Sample {
    /// How far the light `extinction` leaves it is from the light that
    /// really reaches it: squared, on the square root (as the eye weighs
    /// light).
    fn missed(&self, extinction: f32) -> f32 {
        let off = self.rays.iter().map(|(path, open, w)| {
            // A crown's unresolved rays cross different amounts of leaf:
            // average Beer transmittance over exponentially distributed
            // column densities, the same clumped medium the GPU shades.
            let e = (1.0 + extinction * path).sqrt().recip() - open;
            w * e * e
        });
        self.weight * off.sum::<f32>()
    }
}

impl Crown {
    /// The leaves whose light the fit is taken at.
    const SAMPLES: usize = 512;
    /// The extinctions the fit tries, as optical depths over the crown's
    /// least half-extent: from `DEPTHS.0`, `DEPTHS.2` of them, each
    /// `DEPTHS.1` times the one before.
    const DEPTHS: (f32, f32, i32) = (0.1, 1.2, 40);

    /// The crown of `leaves` about `centre` (the model's canopy centre).
    ///
    /// Its extinction is fitted to the leaves, as the model it stands in
    /// for is (Hegeman et al. fit theirs to a tree's measured occlusion):
    /// the one under which light reaches the leaves most nearly as it
    /// really does ([`Density`]), along the directions the shader gathers
    /// it and the sun's, each leaf counting as much as it shows from
    /// outside the crown. Half the leaf area per unit of the ellipsoid's
    /// volume, the figure for leaves spread evenly through it, holds for
    /// no crown: a broadleaf's crowd its shell, a conifer's stand in
    /// whorls with the sky between them.
    pub fn of(centre: Vec3, leaves: &[CrownLeaf]) -> Crown {
        let corners = || leaves.iter().filter(|l| l.1 > 0.0).flat_map(|(t, _)| *t);
        let half = corners().fold(Vec3::ZERO, |h, v| h.max((v - centre).abs()));
        if leaves.is_empty() || half.min_element() <= 0.0 {
            return Crown::default();
        }
        let reach = CrownReach::of(centre, half, corners());
        let mut density = Density::of(centre, half, leaves);
        let eyes = [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z, Vec3::Y];
        // Equal-area strata avoid repeatedly selecting the same corner of
        // every blade when the triangle stride divides the blade's mesh.
        let total = leaves
            .iter()
            .map(|l| f64::from(covered_area(l)))
            .sum::<f64>();
        if total <= 0.0 {
            return Crown::default();
        }
        let mut area = 0.0;
        let mut assigned = 0;
        let samples: Vec<Sample> = leaves
            .iter()
            .filter_map(|leaf| {
                area += f64::from(covered_area(leaf));
                let end = (area / total * Self::SAMPLES as f64).round() as usize;
                let count = end - assigned;
                if count == 0 {
                    return None;
                }
                assigned = end;
                // A ray starts on the receiving triangle. Remove just its
                // deposits, not other leaves sharing its cells. Restore in
                // reverse because multiple deposits can hit the same cell.
                let (cells, share) = density.deposit(leaf);
                let saved = cells.map(|cell| {
                    cell.map(|i| {
                        let old = density.cells[i];
                        density.cells[i] = (old - share).max(0.0);
                        (i, old)
                    })
                });
                let [a, b, c] = leaf.0;
                let p = (a + b + c) / 3.0;
                let radial = (p - centre).normalize_or_zero();
                let axis = (radial + Vec3::new(0.0, 0.45, 0.0)).normalize_or(Vec3::Y);
                let around = gather(axis);
                let ray = |k: usize| match around.get(k) {
                    Some((d, w)) => (*d, *w),
                    None => (SUNS[k - around.len()], 0.25),
                };
                let way = (p - centre) / half;
                let h = half * reach.at(way.y / way.length().max(1e-6));
                let q = (p - centre) / h;
                let sample = Sample {
                    weight: count as f32 * eyes.iter().map(|d| density.open(p, *d)).sum::<f32>(),
                    rays: std::array::from_fn(|k| {
                        let (d, w) = ray(k);
                        (path(q, d, h), density.open(p, d).sqrt(), w)
                    }),
                };
                for (i, old) in saved.into_iter().rev().flatten() {
                    density.cells[i] = old;
                }
                Some(sample)
            })
            .collect();
        let thinnest = Self::DEPTHS.0 / half.min_element();
        let tried = (0..Self::DEPTHS.2).map(|k| thinnest * Self::DEPTHS.1.powi(k));
        let missed = |e: f32| samples.iter().map(|s| s.missed(e)).sum::<f32>();
        let extinction = std::iter::once(0.0)
            .chain(tried)
            .map(|e| (missed(e), e))
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map_or(0.0, |(_, e)| e);
        Crown {
            half_extents: half,
            reach,
            extinction,
        }
    }
}

#[test]
fn a_leaf_cannot_shade_itself_or_be_shaded_by_transparent_cards() {
    let leaf = ([Vec3::X, Vec3::Y, Vec3::Z], 1.0);
    let lone = Crown::of(Vec3::ZERO, &[leaf]);
    assert_eq!(lone.extinction, 0.0);
    let clear = (leaf.0.map(|p| p * 4.0), 0.0);
    assert_eq!(Crown::of(Vec3::ZERO, &[clear, leaf]), lone);
    assert!(Crown::of(Vec3::ZERO, &[leaf, leaf]).extinction > 0.0);
}
