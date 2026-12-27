//! Ground too steep for loose earth. Past the angle of repose nothing loose
//! stays: water cuts gullies down the fall line, deeper the more ground
//! drains through them, and between them the rock shows, its beds standing out
//! as ledges where they are hard. What comes off gathers below as scree, the
//! farther rolled the coarser: fine stuff high on the apron and blocks at its
//! toe.
//!
//! The gullies are the erosion filter's ([`crate::terrain`]), aligned to the
//! slope, then cut by the drainage they gather ([`crate::hydrology`]). The
//! ledges follow the terrain's own pile of beds ([`Strata::level`]), so they
//! carry on round a hill at the dip of the cliffs beside them.
//!
//! One solve over the whole region, `+ - * /`, `sqrt` and comparisons in a
//! fixed order but for the filter, as the gullies stage has it.

use crate::hydrology::{Drainage, NONE};
use crate::region::{Field, Lattice, Region};
use crate::simulate::tan_degrees;
use crate::strata::Strata;
use og_core::hash::{mix64, unit24_of64};
use og_core::math::smoothstep01;
use og_core::noise::perlin2;

/// How steep ground weathers ([`steep`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Steep {
    /// The steepest loose earth lies, in degrees.
    pub repose: f32,
    /// Metres from one gully to the next, and how deep they are cut (0 to 1).
    pub gully: f32,
    pub cut: f32,
    /// Metres from one ledge to the next, and how far they stand out (0 to 1).
    pub bed: f32,
    pub ledge: f32,
    pub strata: Strata,
}

/// What [`steep`] makes: the ground, how much of each sample is bare rock (0
/// to 1), and on scree how coarse it is (0 under the rock it fell from, 1 at
/// the toe; 0 where none lies).
#[derive(Clone, Debug, PartialEq)]
pub struct Made {
    pub heights: Vec<f32>,
    pub bare: Vec<f32>,
    pub coarse: Vec<f32>,
}

/// Degrees over which loose earth gives way to rock.
const GIVES: f32 = 9.0;
/// The slope scree comes to rest on, in degrees.
const REST: f32 = 16.0;
/// A gully's depth as a share of the metres between two, at `cut` 1.
const DEEP: f32 = 0.4;
/// The share of a bed that weathers back, and how much gentler it lies.
const SOFT: f32 = 0.6;
const TREAD: f32 = 0.15;
/// Samples the narrowest gully is across, and one ledge with its riser: on
/// steeper rock, more beds stand in one.
const ACROSS: f32 = 4.0;

/// The share of its height over the foot of its slope that ground is cut by
/// at most, so that nothing is dug below what lies there.
const SHALLOWS: f32 = 0.4;
/// Samples round what keeps its height that keep theirs, and over how many
/// more the weathering comes in.
const KEPT: f32 = 1.5;
const EASES: f32 = 3.0;

/// Weathers the ground of `field` where it is steeper than loose earth lies.
/// The samples in `held` keep their height.
pub fn steep(lattice: &Lattice, field: &Field<f32>, held: &[bool], p: &Steep, seed: u32) -> Made {
    let region: Region = field.region;
    let (cols, rows) = (region.columns(), region.rows());
    let cell = [lattice.spacing[0] as f32, lattice.spacing[1] as f32];
    let least = cell[0].max(cell[1]);
    let held = near(held, cols, rows);
    // Each scale of gullies is half the one before.
    let mut scales = 1;
    while scales < 6 && p.gully / (1 << scales) as f32 >= ACROSS * least {
        scales += 1;
    }
    let blur = |data: &[f32], metres: f32| {
        let k = ((metres / least).round() as usize).max(1);
        smooth(&smooth(data, cols, rows, k), cols, rows, k)
    };
    let grade = |of: &Field<f32>, i: usize| {
        let [x, z] = crate::analyse::gradient(cell, of, i % cols, i / cols);
        ([x, z], (x * x + z * z).sqrt())
    };
    let [rest, loose, rock] = [REST, p.repose, p.repose + GIVES].map(tan_degrees);
    // How steep the hillside is as a whole, whatever stands out of it.
    let side = Field {
        region,
        data: blur(&field.data, 0.5 * p.bed.max(0.25 * p.gully)),
    };
    let work: Vec<f32> = (0..region.len())
        .map(|i| {
            let steep = smoothstep01((grade(&side, i).1 - loose) / (rock - loose));
            steep * (1.0 - held[i]).clamp(0.0, 1.0)
        })
        .collect();
    let work = blur(&work, 2.0 * least)
        .into_iter()
        .zip(&held)
        .map(|(w, held)| w * (1.0 - held).clamp(0.0, 1.0));
    let work: Vec<f32> = work.collect();

    let edge: Vec<bool> = (0..region.len())
        .map(|i| {
            let (c, r) = (i % cols, i / cols);
            c == 0 || r == 0 || c + 1 == cols || r + 1 == rows
        })
        .collect();
    let mut water = Drainage::default();
    water.solve(&field.data, cols, rows, cell, &edge, None);
    // How high each sample stands over the foot of its steep slope.
    let mut stands = vec![0.0f32; region.len()];
    for &i in &water.order {
        let i = i as usize;
        let k = water.main(i);
        if k != NONE && work[i] > 0.0 {
            let drop = field.data[i] - field.data[k as usize];
            stands[i] = stands[k as usize] + drop.max(0.0);
        }
    }
    let stands = smooth(&stands, cols, rows, 1);

    let deep = DEEP * p.gully * p.cut;
    let mut h = field.data.clone();
    for (i, h) in h.iter_mut().enumerate().filter(|(i, _)| work[*i] > 0.0) {
        let [x, z] = lattice.position(region.index(i % cols, i / cols));
        let down = grade(&side, i).0;
        let spur = crate::terrain::spurs(
            [x as f32, z as f32],
            down,
            seed,
            [p.gully, deep.max(1e-3)],
            scales,
        );
        // The spurs keep their height.
        *h += work[i] * deep * 0.5 * (spur - 0.6);
    }
    water.solve(&h, cols, rows, cell, &edge, None);
    // From what one gully's head drains to what a whole gully does.
    let [head, full] = [1.0, 12.0].map(|k| k * p.gully / least);
    let rill: Vec<f32> = (water.gathered.iter())
        .map(|&a| smoothstep01((a.sqrt() - head.sqrt()) / (full.sqrt() - head.sqrt())))
        .collect();
    let rill = smooth(&rill, cols, rows, 1);
    for (i, h) in h.iter_mut().enumerate() {
        *h -= work[i] * deep * rill[i];
    }

    if p.bed > 0.0 && p.ledge > 0.0 {
        // How far under the slope the ledges `thick` metres apart cut at a
        // sample.
        let under = |i: usize, h: f32, thick: f32| {
            let [x, z] = lattice.position(region.index(i % cols, i / cols));
            let level = p.strata.level(x, z, h) / f64::from(thick);
            let bed = level.floor();
            let up = (level - bed) as f32;
            let id = mix64(bed as i64 as u64 ^ u64::from(seed) << 32);
            // No bed stands out all along, nor two alike.
            let run = 7.0 * thick;
            let along = perlin2(id as u32, x as f32 / run, z as f32 / run);
            let stands = smoothstep01(0.4 + 0.9 * unit24_of64(id) + 1.4 * along);
            let hard = if p.strata.any() {
                0.6 + 0.4 * p.strata.hard_at((bed + 0.8) * f64::from(thick))
            } else {
                1.0
            };
            let to = if up < SOFT {
                TREAD * up
            } else {
                TREAD * SOFT + (up - SOFT) * (1.0 - TREAD * SOFT) / (1.0 - SOFT)
            };
            stands * hard * thick * (up - to)
        };
        for (i, h) in h.iter_mut().enumerate().filter(|(i, _)| work[*i] > 0.0) {
            let tall = ACROSS * least * grade(&side, i).1;
            let mut thick = p.bed;
            while thick < tall {
                thick *= 2.0;
            }
            // One size of ledge gives way to the next as the slope steepens.
            let fine = if thick > p.bed {
                2.0 - 2.0 * tall / thick
            } else {
                0.0
            };
            let mut cut = (1.0 - fine) * under(i, *h, thick);
            if fine > 0.0 {
                cut += fine * under(i, *h, 0.5 * thick);
            }
            // Debris fills the gullies' floors over the ledges.
            *h -= work[i] * p.ledge * (1.0 - 0.5 * rill[i] * rill[i]) * cut;
        }
    }

    for (i, h) in h.iter_mut().enumerate().filter(|(i, _)| work[*i] > 0.0) {
        *h = h.max(field.data[i] - SHALLOWS * stands[i]);
    }

    let ground = Field { region, data: h };
    let bare: Vec<f32> = (0..region.len())
        .map(|i| {
            let slope = grade(&ground, i).1;
            let stripped = smoothstep01((slope - loose) / (rock - loose));
            stripped * (1.0 - 0.6 * rill[i] * smoothstep01((1.3 * rock - slope) / rock))
        })
        .collect();
    // How far each sample of a slope lies below the rock and above the toe,
    // each by the nearest way straight down.
    let lies: Vec<bool> = (0..region.len())
        .map(|i| grade(&side, i).1 > rest)
        .collect();
    let mut order: Vec<u32> = (0..region.len() as u32).collect();
    let high = |i: u32| ground.data[i as usize];
    order.sort_unstable_by(|&a, &b| high(b).total_cmp(&high(a)).then(a.cmp(&b)));
    let mut below: Vec<f32> = (bare.iter())
        .map(|&b| if b > 0.5 { 0.0 } else { f32::MAX })
        .collect();
    let mut above: Vec<f32> = (lies.iter())
        .map(|&l| if l { f32::MAX } else { 0.0 })
        .collect();
    let reach = |far: &mut [f32], i: usize| {
        if far[i] == f32::MAX {
            return;
        }
        let (c, r) = (i % cols, i / cols);
        for z in r.saturating_sub(1)..(r + 2).min(rows) {
            for x in c.saturating_sub(1)..(c + 2).min(cols) {
                let k = z * cols + x;
                let [dx, dz] = [
                    c.abs_diff(x) as f32 * cell[0],
                    r.abs_diff(z) as f32 * cell[1],
                ];
                if lies[k] {
                    far[k] = far[k].min(far[i] + (dx * dx + dz * dz).sqrt());
                }
            }
        }
    };
    order.iter().for_each(|&i| reach(&mut below, i as usize));
    order
        .iter()
        .rev()
        .for_each(|&i| reach(&mut above, i as usize));
    let coarse: Vec<f32> = (0..region.len())
        .map(|i| {
            if below[i] == f32::MAX || above[i] == f32::MAX || bare[i] > 0.5 {
                0.0
            } else {
                below[i] / (below[i] + above[i]).max(least)
            }
        })
        .collect();
    let coarse = smooth(&coarse, cols, rows, 1);
    Made {
        heights: ground.data,
        bare,
        coarse,
    }
}

/// How far each sample keeps its height (1 to 0) by the samples between it
/// and the nearest in `held`.
fn near(held: &[bool], cols: usize, rows: usize) -> Vec<f32> {
    let mut far: Vec<f32> = held.iter().map(|&h| if h { 0.0 } else { 1e6 }).collect();
    let across = 2.0f32.sqrt();
    let mut pass = |i: usize, steps: [(isize, isize, f32); 4]| {
        let (c, r) = ((i % cols) as isize, (i / cols) as isize);
        for (x, z, d) in steps {
            let (x, z) = (c + x, r + z);
            if x >= 0 && z >= 0 && x < cols as isize && z < rows as isize {
                far[i] = far[i].min(far[z as usize * cols + x as usize] + d);
            }
        }
    };
    for i in 0..cols * rows {
        pass(
            i,
            [
                (-1, 0, 1.0),
                (0, -1, 1.0),
                (-1, -1, across),
                (1, -1, across),
            ],
        );
    }
    for i in (0..cols * rows).rev() {
        pass(
            i,
            [(1, 0, 1.0), (0, 1, 1.0), (1, 1, across), (-1, 1, across)],
        );
    }
    let kept = |d: f32| (1.0 - (d - KEPT) / EASES).clamp(0.0, 1.0);
    far.into_iter().map(kept).collect()
}

/// The mean of the square `k` samples each way round every sample.
fn smooth(data: &[f32], cols: usize, rows: usize, k: usize) -> Vec<f32> {
    let line = |n: usize, at: &dyn Fn(usize) -> f32, put: &mut dyn FnMut(usize, f32)| {
        let mut sums = Vec::with_capacity(n + 1);
        let mut sum = 0.0f64;
        sums.push(0.0);
        for i in 0..n {
            sum += f64::from(at(i));
            sums.push(sum);
        }
        for i in 0..n {
            let (a, b) = (i.saturating_sub(k), (i + k + 1).min(n));
            put(i, ((sums[b] - sums[a]) / (b - a) as f64) as f32);
        }
    };
    let mut across = vec![0.0; data.len()];
    for r in 0..rows {
        line(cols, &|c| data[r * cols + c], &mut |c, v| {
            across[r * cols + c] = v
        });
    }
    let mut out = vec![0.0; data.len()];
    for c in 0..cols {
        line(rows, &|r| across[r * cols + c], &mut |r, v| {
            out[r * cols + c] = v
        });
    }
    out
}
