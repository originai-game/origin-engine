use glam::Vec3;

/// `_OG_PIVOT` and `_OG_ANCHOR`, in mesh-local space. The eight floats travel
/// together through cooking and vertex remapping, separately from the ordinary
/// vertex stream. A leaf and the wood at its anchor share the branch pivot.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct FoliageVertex {
    /// xyz: branch pivot; w: stiffness (0 flexible, 1 rigid); below 0, less its
    /// sign: hung from a pivot no trunk carries, as washing from a line.
    pub branch: [f32; 4],
    /// xyz: leaf anchor; w: flutter (0 for bark, up to 1 for leaves).
    pub leaf: [f32; 4],
}

impl Default for FoliageVertex {
    fn default() -> Self {
        Self {
            branch: [0.0, 0.0, 0.0, 1.0],
            leaf: [0.0; 4],
        }
    }
}

/// Computed once over the cooked vertices, in model units. An LOD can use its
/// own bounds; a whole model takes the maxima over all levels. These are
/// deformation bounds only: neither the rest-pose sphere nor LOD error changes.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FoliageBounds {
    pub root_radius: f32,
    pub branch_radius: f32,
    pub leaf_radius: f32,
    pub flexibility: f32,
    pub flutter: f32,
}

impl FoliageBounds {
    pub fn include(&mut self, position: Vec3, vertex: FoliageVertex) {
        self.root_radius = self.root_radius.max(position.length());
        let [x, y, z, _] = vertex.branch;
        let branch = Vec3::new(x, y, z);
        let [x, y, z, _] = vertex.leaf;
        let leaf = Vec3::new(x, y, z);
        self.branch_radius = self.branch_radius.max(position.distance(branch));
        self.leaf_radius = self.leaf_radius.max(position.distance(leaf));
        self.flexibility = self.flexibility.max(1.0 - vertex.branch[3].abs());
        self.flutter = self.flutter.max(vertex.leaf[3]);
    }

    /// Maximum displacement for any phase, including a leaf carried by a
    /// bending branch and trunk. For a rotation through at most θ, the chord
    /// is 2r sin(θ/2). Outer rotations preserve the length of an inner
    /// displacement, so the sum of the three rest-pose chords is conservative.
    /// `lean` is the most the trunk leans ([`crate::wind_field::lean_cap`]).
    pub fn deform_margin(&self, lean: f32) -> f32 {
        let lean = lean.max(0.0);
        let chord = |radius: f32, amplitude: f32| 2.0 * radius * (0.5 * amplitude.atan()).sin();
        let leaf = chord(self.leaf_radius, lean * 0.35 * self.flutter);
        let branch = chord(self.branch_radius, lean * self.flexibility);
        leaf + branch + chord(self.root_radius, lean)
    }
}

/// How a leaf material follows the year (`og.Season`): a species' own
/// values, which a plant's `leaves` block, a model text's `material` block
/// and glTF `extras.ogFoliage` set (`season`, `autumnColor`,
/// `autumnColor2`, `seasonShift`) and the cooked material carries.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LeafSeason {
    /// How far the leaves follow the year: 0 evergreen, 1 deciduous.
    pub season: f32,
    /// Each leaf turns to a colour between these two (linear RGB) before
    /// it browns and falls.
    pub autumn_color: [f32; 3],
    pub autumn_color2: [f32; 3],
    /// Days the species runs early (negative) or late.
    pub shift: f32,
    /// Of a flower, the days from the first of its plant's to open to the last
    /// to drop, [`Self::shift`] days after leaves bud; 0: it is a leaf.
    pub bloom: f32,
    /// Its plant flowers on days of its own: with no calendar to tell the day
    /// it stands in flower, without these leaves.
    pub after_flowers: bool,
    pub litter: LeafLitter,
}

/// What lies under a tree of what it shed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LeafLitter {
    /// How much of it: 1 a tree's own, 0 none.
    pub amount: f32,
    /// A leaf's length and width (m).
    pub size: [f32; 2],
    /// Its outline, as og-shape's `LeafOutline` lists it: the lobes to a
    /// side, their depth and roundness, the veins' angle, the teeth to a
    /// side and their depth, where it is widest, and how its tip and its
    /// stem are drawn out.
    pub outline: [f32; 9],
    /// The colour of its leaves as they are drawn (linear); black: not told,
    /// and their mesh's mean is read.
    pub color: [f32; 3],
}

impl LeafLitter {
    /// A plain leaf's, 8 cm long.
    pub const PLAIN: Self = Self {
        amount: 1.0,
        size: [0.08, 0.044],
        outline: [0.0, 0.0, 0.5, 45.0, 0.0, 0.0, 0.4, 0.7, 0.5],
        color: [0.0; 3],
    };
    /// A small flower's petal: widest past its middle, blunt, on a narrow foot.
    pub const PETAL: Self = Self {
        size: [0.019, 0.018],
        outline: [0.0, 0.0, 0.5, 45.0, 0.0, 0.0, 0.62, 0.0, 0.45],
        ..Self::PLAIN
    };
}

/// What falls from the trees of one species now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LeafFall {
    /// One leaf a metre long about its middle, its length along x and its
    /// face up y, both its sides drawn.
    pub mesh: crate::MeshHandle,
    /// A leaf's length and width (m).
    pub length: f32,
    pub width: f32,
    /// Each is of a colour between these (linear).
    pub colors: [Vec3; 2],
    /// How many its kind lets go, 1 a tree's own ([`LeafLitter::amount`]).
    pub amount: f32,
    /// The share of them that falls today (0..1).
    pub share: f32,
    /// How heavy one is for its face against a leaf, and how much light it
    /// lets through.
    pub weight: f32,
    pub translucency: f32,
}

impl LeafSeason {
    /// An evergreen's, with the default autumn colours: orange and deep red.
    pub const EVERGREEN: Self = Self {
        season: 0.0,
        autumn_color: [0.42, 0.12, 0.015],
        autumn_color2: [0.25, 0.025, 0.015],
        shift: 0.0,
        bloom: 0.0,
        after_flowers: false,
        litter: LeafLitter::PLAIN,
    };
    /// The most days a species runs early or late.
    pub const MAX_SHIFT: f32 = 120.0;

    /// What foliage_season.wgsl `meshlet_leaf` reads of it besides its colours:
    /// how far it follows the year, 2 more for leaves that come after flowers,
    /// or below 0 the days a flower stands; then [`Self::shift`].
    pub fn packed(&self) -> [f32; 2] {
        let follow = self.season.clamp(0.0, 1.0);
        let kind = match (self.bloom > 0.0, self.after_flowers) {
            (true, _) => -self.bloom,
            (false, true) => 2.0 + follow,
            (false, false) => follow,
        };
        [kind, self.shift]
    }

    /// Whether no tree of the species has any of them in `calendar`: none
    /// opened, or the last dropped, on the earliest tree and the latest.
    pub fn absent(&self, calendar: Option<LeafCalendar>) -> bool {
        use og_env::season::LeafYear;
        let Some(LeafCalendar { year, day }) = calendar else {
            return self.after_flowers && self.bloom <= 0.0;
        };
        if self.bloom > 0.0 {
            let apart = BLOOM_TREE_DAYS;
            return match year {
                LeafYear::Seasonal { bud, .. } => {
                    let x = og_env::season::wrap(day - self.shift - bud + 0.5 * apart);
                    x > self.bloom + apart
                }
                LeafYear::Evergreen | LeafYear::Bare => true,
            };
        }
        if self.season < 1.0 {
            return false;
        }
        match year {
            LeafYear::Evergreen => false,
            LeafYear::Bare => true,
            LeafYear::Seasonal {
                bud, growing, fall, ..
            } => {
                let x = og_env::season::wrap(day - self.shift - bud - 0.5 * TREE_DAYS);
                x > growing + fall[1] && x < og_env::season::YEAR - TREE_DAYS
            }
        }
    }

    /// Whether it sheds any leaves on the ground.
    pub fn sheds(&self) -> bool {
        self.season > 0.0 && self.litter.amount > 0.0
    }

    /// The colour of its leaves as they are drawn, whose mesh's mean is `mean`.
    pub fn drawn(&self, mean: Vec3) -> Vec3 {
        match Vec3::from(self.litter.color) {
            Vec3::ZERO => mean,
            told => told,
        }
    }

    /// Names the species whose litter looks and falls alike: its leaves as
    /// they are drawn ([`Self::drawn`] of `mean`), turn and fall.
    pub fn species(&self, mean: Vec3) -> u64 {
        let l = &self.litter;
        let words = [self.season, self.shift, self.bloom, l.amount]
            .into_iter()
            .chain(self.autumn_color)
            .chain(self.autumn_color2)
            .chain(l.size)
            .chain(l.outline)
            .map(|v| u64::from(v.to_bits()))
            .chain((self.drawn(mean).to_array()).map(|c| u64::from(c.to_bits())));
        og_core::hash::hash_words(words.collect::<Vec<_>>())
    }
}

/// The days the trees of one species bud, turn and drop apart:
/// foliage_season.wgsl's `LEAF_TREE_DAYS`.
const TREE_DAYS: f32 = 10.0;
/// Its `BLOOM_TREE_DAYS`.
const BLOOM_TREE_DAYS: f32 = 3.0;

impl Default for LeafSeason {
    fn default() -> Self {
        Self::EVERGREEN
    }
}

/// The year a frame draws the seasonal leaves in (og.Season): its
/// climate's leaf year and the date as the place lives it
/// (`og_env::season::local`). Each leaf of a species with
/// [`LeafSeason::season`] above 0 then grows, turns and falls on its own
/// day (foliage_season.wgsl `season_leaf`); without a calendar every leaf
/// is drawn as modelled.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LeafCalendar {
    pub year: og_env::season::LeafYear,
    pub day: f32,
}

impl LeafCalendar {
    /// foliage_season.wgsl's `LeafYear`: (the bud's day, the days growing,
    /// opening and turning), (the days after the turn starts that the
    /// first and the last leaf fall, the day, the kind: 0 every leaf as
    /// modelled, 1 a seasonal year, 2 bare all year, 3 in leaf all year).
    pub fn gpu(calendar: Option<LeafCalendar>) -> [[f32; 4]; 2] {
        use og_env::season::LeafYear;
        match calendar {
            None => [[0.0; 4]; 2],
            Some(LeafCalendar {
                year: LeafYear::Evergreen,
                day,
            }) => [[0.0; 4], [0.0, 0.0, day, 3.0]],
            Some(LeafCalendar {
                year: LeafYear::Bare,
                day,
            }) => [[0.0; 4], [0.0, 0.0, day, 2.0]],
            Some(LeafCalendar {
                year:
                    LeafYear::Seasonal {
                        bud,
                        growing,
                        opening,
                        turning,
                        fall,
                    },
                day,
            }) => [
                [bud, growing, opening, turning],
                [fall[0], fall[1], day, 1.0],
            ],
        }
    }
}

/// A leaf's lot in its tree's year, from the point it hangs from
/// ([`FoliageVertex::leaf`], `_OG_ANCHOR`, in model space): `order`, when
/// it turns and falls among its tree's leaves (0 first), and `pick`, where
/// its autumn colour lies between [`LeafSeason::autumn_color`] and
/// `autumn_color2`; each even over 0 to 1 across a tree's leaves and
/// independent of the other. A hash of the anchor to the millimetre, in
/// `hash.wgsl`'s operations (its `lattice3`, then `pcg`), so every cook
/// and a shader's twin agree and the leaves of one anchor turn together. A
/// tree's own offset (`foliage_seed`) is added where it is drawn.
pub fn leaf_order_pick(anchor: Vec3) -> (f32, f32) {
    use og_core::hash::{pcg, unit24};
    let q = (anchor * 1000.0).round();
    let h = (q.x as i32 as u32).wrapping_mul(73_856_093)
        ^ (q.y as i32 as u32).wrapping_mul(19_349_663)
        ^ (q.z as i32 as u32).wrapping_mul(83_492_791);
    let order = pcg(h);
    (unit24(order), unit24(pcg(order)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What [`LeafSeason::absent`] says none of is never drawn. Ways it could
    /// fail: the earliest or the latest tree still has some, a year's end
    /// falls between, or flowers and leaves both stand where no day is told.
    #[test]
    fn what_no_tree_has_is_absent_and_nothing_else_is() {
        let leaf = LeafSeason {
            season: 1.0,
            ..LeafSeason::EVERGREEN
        };
        let after = LeafSeason {
            after_flowers: true,
            ..leaf
        };
        let flower = LeafSeason {
            bloom: 14.0,
            shift: -16.0,
            ..leaf
        };
        assert!(!leaf.absent(None) && after.absent(None) && !flower.absent(None));
        let year = og_env::season::LeafYear::Seasonal {
            bud: 99.0,
            growing: 200.0,
            opening: 20.0,
            turning: 18.0,
            fall: [10.0, 38.0],
        };
        let on = |s: &LeafSeason, day: f32| {
            let day = og_env::season::wrap(day);
            s.absent(Some(LeafCalendar { year, day }))
        };
        // Trees flower a day and a half early or late: from day 81.5 to 98.5.
        for (day, gone) in [(81.0, true), (82.0, false), (98.0, false), (99.0, true)] {
            assert_eq!(on(&flower, day), gone, "flowers on {day}");
        }
        // They leaf five days early or late: from day 94, the last down on day 342.
        for (day, gone) in [
            (93.0, true),
            (95.0, false),
            (341.0, false),
            (343.0, true),
            (0.0, true),
        ] {
            assert_eq!(on(&after, day), gone, "leaves on {day}");
        }
        assert!(!on(&LeafSeason::EVERGREEN, 10.0));
    }
}
