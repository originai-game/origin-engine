//! GSAP-style `Stagger` offset computation across linear or 2D grid targets.

use crate::Ease;

/// GSAP's `stagger`: the offset of each of `n` targets.
#[derive(Clone, Debug, PartialEq)]
pub struct Stagger {
    /// Seconds between neighbours (by distance from `from`).
    pub each: Option<f64>,
    /// Seconds over all of them (wins over `each`).
    pub amount: Option<f64>,
    pub from: StaggerFrom,
    /// `[rows, columns]`: distances are measured on the grid.
    pub grid: Option<[u32; 2]>,
    /// Distributes the offsets through a curve.
    pub ease: Ease,
}

/// Where a stagger starts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum StaggerFrom {
    Start,
    Center,
    End,
    /// Both ends first, the middle last.
    Edges,
    /// A seeded shuffle of the targets.
    Random,
    Index(u32),
}

impl Stagger {
    pub fn each(s: f64) -> Stagger {
        Stagger {
            each: Some(s),
            amount: None,
            from: StaggerFrom::Start,
            grid: None,
            ease: Ease::Linear,
        }
    }

    /// The offset of each of `n` targets, in seconds. `shuffle` answers a
    /// permutation of `0..n` (the engine's seeded randomness) for `random`.
    pub fn offsets(&self, n: usize, shuffle: &mut dyn FnMut(usize) -> Vec<usize>) -> Vec<f64> {
        if n == 0 {
            return Vec::new();
        }
        let distances: Vec<f64> = match self.from {
            StaggerFrom::Random => {
                let mut d = vec![0.0; n];
                for (rank, i) in shuffle(n).into_iter().enumerate() {
                    if let Some(x) = d.get_mut(i) {
                        *x = rank as f64;
                    }
                }
                d
            }
            from => {
                let cols = self.grid.map_or(n, |g| g[1].max(1) as usize) as f64;
                let rows = self.grid.map_or(1.0, |g| f64::from(g[0].max(1)));
                let cell = |i: usize| ((i as f64) % cols, (i as f64 / cols).floor());
                let (ox, oy) = match from {
                    StaggerFrom::Start => (0.0, 0.0),
                    StaggerFrom::End => (cols - 1.0, rows - 1.0),
                    StaggerFrom::Center | StaggerFrom::Edges => {
                        ((cols - 1.0) / 2.0, (rows - 1.0) / 2.0)
                    }
                    StaggerFrom::Index(i) => cell(i as usize),
                    StaggerFrom::Random => unreachable!(),
                };
                let d: Vec<f64> = (0..n)
                    .map(|i| {
                        let (x, y) = cell(i);
                        let (dx, dy) = (x - ox, y - oy);
                        (dx * dx + dy * dy).sqrt()
                    })
                    .collect();
                if from == StaggerFrom::Edges {
                    let max = d.iter().copied().fold(0.0, f64::max);
                    d.iter().map(|x| max - x).collect()
                } else {
                    d
                }
            }
        };
        let max = distances.iter().copied().fold(0.0, f64::max);
        let whole = match (self.amount, self.each) {
            (Some(a), _) => a,
            (None, Some(e)) => e * max,
            (None, None) => 0.0,
        };
        distances
            .iter()
            .map(|d| {
                if max > 0.0 {
                    f64::from(self.ease.apply((d / max) as f32)) * whole
                } else {
                    0.0
                }
            })
            .collect()
    }
}
