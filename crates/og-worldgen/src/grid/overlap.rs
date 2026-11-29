//! Wave function collapse, the overlapping model (Gumin 2016,
//! github.com/mxgmn/WaveFunctionCollapse, MIT): the patterns are the
//! sample's `n` × `n` windows, weighted by how often they occur; two
//! patterns may sit side by side when they agree where they overlap. Solved
//! by og-core's AC-4 [`collapse`](og_core::procgen::collapse), in chunks when
//! asked.

use og_core::procgen::{Adjacency, MAX_CHUNKED_CELLS, MAX_SOLVE_CELLS, collapse_chunks};
use og_core::{Error, ErrorKind, Result};
use std::collections::BTreeMap;

/// What [`overlap`] is asked for.
#[derive(Clone, Debug, PartialEq)]
pub struct Overlap {
    pub seed: u32,
    /// The sample's values, row-major from the top.
    pub sample: Vec<u32>,
    pub sample_width: u32,
    pub sample_height: u32,
    /// The pattern side, 2 to 5.
    pub n: u32,
    /// How many of the eight turns and mirrors of each window count, 1 to 8
    /// (in Gumin's order: as is, mirrored, turned, turned and mirrored, ...).
    pub symmetry: u32,
    /// The sample's windows wrap round its edges.
    pub periodic_sample: bool,
    pub width: u32,
    pub height: u32,
    /// The output wraps round its edges (a tiling texture).
    pub wrap: bool,
    /// `(x, y, value)` output cells decided before the first draw.
    pub fixed: Vec<(u32, u32, u32)>,
    /// Tries before refusing (per chunk), each on the seed's fork `attempt-<n>`.
    pub attempts: u32,
    /// Solve in chunks of this many patterns a side; 0 solves at once.
    pub chunk: u32,
}

/// What [`overlap`] made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OverlapOut {
    /// `width` × `height` values, row-major from the top.
    pub values: Vec<u32>,
    /// Distinct patterns in the sample.
    pub patterns: u32,
    /// The most tries a solve took.
    pub attempt: u32,
}

fn invalid(reason: String) -> Error {
    Error::new(ErrorKind::Invalid, format!("overlapping WFC: {reason}"))
}

/// The output of the overlapping model of `desc`'s sample. Without `wrap`
/// the patterns stand on `(width - n + 1)` × `(height - n + 1)` cells and
/// the last `n - 1` rows and columns are the edge patterns' own values.
pub fn overlap(desc: &Overlap) -> Result<OverlapOut> {
    let (sw, sh, n) = (
        desc.sample_width as usize,
        desc.sample_height as usize,
        desc.n as usize,
    );
    if !(2..=5).contains(&n) || !(1..=8).contains(&desc.symmetry) {
        return Err(invalid(format!(
            "n is {} and symmetry {}: n must be 2 to 5 and symmetry 1 to 8",
            desc.n, desc.symmetry
        )));
    }
    if sw == 0 || sh == 0 || desc.sample.len() != sw * sh {
        return Err(invalid(
            "the sample needs sampleWidth × sampleHeight values".into(),
        ));
    }
    if !desc.periodic_sample && (sw < n || sh < n) {
        return Err(invalid(format!("the sample is smaller than n = {n}")));
    }
    let (w, h) = (desc.width as usize, desc.height as usize);
    if w < n || h < n {
        return Err(invalid(format!("the output is smaller than n = {n}")));
    }
    let chunked = desc.chunk > 0 && (desc.chunk < desc.width || desc.chunk < desc.height);
    if chunked && desc.wrap {
        return Err(invalid(
            "a wrapped output is solved at once: chunk must be 0".into(),
        ));
    }
    if u64::from(desc.chunk).pow(2) > MAX_SOLVE_CELLS {
        return Err(invalid(format!(
            "chunk {} is more than 1,024 a side",
            desc.chunk
        )));
    }
    let cells = (w * h) as u64;
    let cap = if chunked {
        MAX_CHUNKED_CELLS
    } else {
        MAX_SOLVE_CELLS
    };
    if cells > cap {
        return Err(invalid(format!(
            "the output is {w} x {h}; at most {} cells{}",
            if chunked { "16,777,216" } else { "1,048,576" },
            if chunked { "" } else { " unless chunked" }
        )));
    }

    // Patterns in the order the sample first shows them.
    let mut index: BTreeMap<Vec<u32>, usize> = BTreeMap::new();
    let mut patterns: Vec<Vec<u32>> = Vec::new();
    let mut counts: Vec<f64> = Vec::new();
    let (xs, ys) = if desc.periodic_sample {
        (sw, sh)
    } else {
        (sw - n + 1, sh - n + 1)
    };
    for y in 0..ys {
        for x in 0..xs {
            let window: Vec<u32> = (0..n * n)
                .map(|i| desc.sample[((y + i / n) % sh) * sw + (x + i % n) % sw])
                .collect();
            let mut forms = Vec::with_capacity(8);
            forms.push(window);
            while forms.len() < desc.symmetry as usize {
                let last = &forms[forms.len() - 1];
                // Even entries are turns of the one two back; odd ones mirrors.
                let next = if forms.len() % 2 == 1 {
                    mirror(last, n)
                } else {
                    turn(&forms[forms.len() - 2], n)
                };
                forms.push(next);
            }
            for form in forms {
                match index.get(&form) {
                    Some(&p) => counts[p] += 1.0,
                    None => {
                        index.insert(form.clone(), patterns.len());
                        patterns.push(form);
                        counts.push(1.0);
                    }
                }
            }
        }
    }
    if patterns.len() > 1024 {
        return Err(invalid(format!(
            "the sample has {} patterns; at most 1,024",
            patterns.len()
        )));
    }

    let np = patterns.len();
    let steps: [(i64, i64); 4] = [(0, -1), (1, 0), (0, 1), (-1, 0)];
    let mut compat: [Vec<Vec<u16>>; 4] = std::array::from_fn(|_| vec![Vec::new(); np]);
    for (d, &(dx, dy)) in steps.iter().enumerate() {
        for a in 0..np {
            for b in 0..np {
                if agrees(&patterns[a], &patterns[b], dx, dy, n) {
                    compat[d][a].push(b as u16);
                }
            }
        }
    }

    let (pw, ph) = if desc.wrap {
        (w, h)
    } else {
        (w - n + 1, h - n + 1)
    };
    // Each output cell's pattern cell and its offset in that pattern.
    let place = |x: usize, y: usize| {
        let (cx, cy) = if desc.wrap {
            (x, y)
        } else {
            (x.min(pw - 1), y.min(ph - 1))
        };
        (cy * pw + cx, (y - cy) * n + (x - cx))
    };
    let mut allowed: BTreeMap<usize, Vec<bool>> = BTreeMap::new();
    for &(x, y, v) in &desc.fixed {
        if x as usize >= w || y as usize >= h {
            return Err(invalid(format!(
                "fixed cell ({x}, {y}) is outside the output"
            )));
        }
        let (cell, at) = place(x as usize, y as usize);
        let keep = allowed.entry(cell).or_insert_with(|| vec![true; np]);
        for (p, k) in keep.iter_mut().enumerate() {
            *k &= patterns[p][at] == v;
        }
    }
    let domains: Vec<(usize, Vec<u16>)> = allowed
        .into_iter()
        .map(|(cell, keep)| {
            let vs = (0..np).filter(|&p| keep[p]).map(|p| p as u16).collect();
            (cell, vs)
        })
        .collect();
    let model = Adjacency {
        width: pw as u32,
        height: ph as u32,
        wrap: desc.wrap,
        weights: &counts,
        compat: &compat,
    };
    let (solved, attempt) =
        collapse_chunks(desc.seed, desc.attempts, &model, &domains, &[], desc.chunk).map_err(
            |(at, cell)| {
                invalid(format!(
                    "no output in {} tries{}; the last ran out of patterns at cell ({}, {})",
                    desc.attempts.max(1),
                    if chunked {
                        format!(" of chunk ({}, {})", at[0], at[1])
                    } else {
                        String::new()
                    },
                    cell % pw,
                    cell / pw
                ))
            },
        )?;
    let mut values = Vec::with_capacity(w * h);
    for y in 0..h {
        for x in 0..w {
            let (cell, at) = place(x, y);
            values.push(patterns[solved[cell]][at]);
        }
    }
    Ok(OverlapOut {
        values,
        patterns: np as u32,
        attempt,
    })
}

/// `p` turned a quarter (Gumin's `rotate`: value `(x, y)` from `(n-1-y, x)`).
fn turn(p: &[u32], n: usize) -> Vec<u32> {
    (0..n * n)
        .map(|i| p[(n - 1 - i / n) + (i % n) * n])
        .collect()
}

/// `p` mirrored left to right.
fn mirror(p: &[u32], n: usize) -> Vec<u32> {
    (0..n * n).map(|i| p[n - 1 - i % n + (i / n) * n]).collect()
}

/// Pattern `b` placed `(dx, dy)` from `a` shows the same values where they
/// overlap.
fn agrees(a: &[u32], b: &[u32], dx: i64, dy: i64, n: usize) -> bool {
    let n = n as i64;
    let (x0, x1) = (dx.max(0), (dx + n).min(n));
    let (y0, y1) = (dy.max(0), (dy + n).min(n));
    for y in y0..y1 {
        for x in x0..x1 {
            if a[(x + n * y) as usize] != b[(x - dx + n * (y - dy)) as usize] {
                return false;
            }
        }
    }
    true
}
