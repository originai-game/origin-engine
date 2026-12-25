//! What plants shed and where it comes to lie: leaves and twigs fall under
//! each crown, the leaves carried a little by the wind, slide down what is
//! steep into the hollows and the feet of slopes, and are gone where water
//! runs.

use og_core::glam::Vec2;
use og_core::math::{exp, smoothstep};

/// The ground: `columns` samples a row, `spacing` metres apart.
#[derive(Clone, Copy, Debug)]
pub struct Floor<'a> {
    pub columns: usize,
    pub rows: usize,
    pub spacing: Vec2,
    /// Its height at each sample; empty: level.
    pub heights: &'a [f32],
    /// How far water or feet clear each sample, 0 to 1; empty: nowhere.
    pub swept: &'a [f32],
}

/// A plant that sheds, from the first sample.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shedding {
    pub at: Vec2,
    /// Its crown's radius (m).
    pub radius: f32,
    /// How many deep its leaves and its twigs lie under its middle.
    pub deep: [f32; 2],
}

/// Rounds of sliding: how many samples anything travels at most.
pub const SLIDES: usize = 12;
/// How far past a crown's edge its leaves and its twigs still fall, in radii.
pub const PAST: [f32; 2] = [1.6, 1.1];

/// The share of the ground that leaves and that twigs cover at each sample.
/// `drift`: how far the wind carries a leaf (m); `slide`: how readily it all
/// goes downhill, 0 to 1.
pub fn litter(f: &Floor, plants: &[Shedding], drift: Vec2, slide: f32) -> [Vec<f32>; 2] {
    let mut lies = [0, 1].map(|what| {
        let mut deep = vec![0.0f32; f.columns * f.rows];
        for p in plants {
            let at = if what == 0 { p.at + drift } else { p.at };
            let far = PAST[what] * p.radius;
            let low = ((at - far) / f.spacing).ceil().max(Vec2::ZERO);
            let high = ((at + far) / f.spacing).floor();
            for z in low.y as usize..((high.y + 1.0).max(0.0) as usize).min(f.rows) {
                for x in low.x as usize..((high.x + 1.0).max(0.0) as usize).min(f.columns) {
                    let d = (Vec2::new(x as f32, z as f32) * f.spacing).distance(at) / p.radius;
                    deep[z * f.columns + x] +=
                        p.deep[what] * (1.0 - smoothstep(0.5, PAST[what], d));
                }
            }
        }
        deep
    });
    // Each sample's lowest neighbour, and what share of what lies on it
    // slides there in a round.
    let falls: Vec<(usize, f32)> = (0..f.columns * f.rows)
        .map(|k| {
            if f.heights.is_empty() {
                return (k, 0.0);
            }
            let (x, z) = ((k % f.columns) as i64, (k / f.columns) as i64);
            let mut steepest = (k, 0.0f32);
            for (i, j) in [
                (-1, -1),
                (0, -1),
                (1, -1),
                (-1, 0),
                (1, 0),
                (-1, 1),
                (0, 1),
                (1, 1),
            ] {
                let (a, b) = (x + i, z + j);
                if a < 0 || b < 0 || a >= f.columns as i64 || b >= f.rows as i64 {
                    continue;
                }
                let to = b as usize * f.columns + a as usize;
                let away = (Vec2::new(i as f32, j as f32) * f.spacing).length();
                let fall = (f.heights[k] - f.heights[to]) / away;
                if fall > steepest.1 {
                    steepest = (to, fall);
                }
            }
            (
                steepest.0,
                slide * (0.4 * steepest.1).min(0.2 + 0.7 * smoothstep(0.5, 1.2, steepest.1)),
            )
        })
        .collect();
    let sweep = |lies: &mut [f32]| {
        for (deep, swept) in lies.iter_mut().zip(f.swept) {
            *deep *= 1.0 - swept;
        }
    };
    // Twigs catch on what leaves slide over.
    for (lies, ease) in lies.iter_mut().zip([1.0f32, 0.3]) {
        sweep(lies);
        for _ in 0..if slide > 0.0 { SLIDES } else { 0 } {
            let mut next = lies.clone();
            for (k, &(to, share)) in falls.iter().enumerate() {
                let goes = lies[k] * share * ease;
                next[k] -= goes;
                next[to] += goes;
            }
            sweep(&mut next);
            *lies = next;
        }
        for deep in lies.iter_mut() {
            *deep = 1.0 - exp(-deep.max(0.0));
        }
    }
    lies
}
