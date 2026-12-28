//! A scatter's `plots`: copies laid along the edges of the plots its
//! projected terrain's plots stages laid (`settled.plots`), into the
//! scatter's instances or entities, through og-worldgen's spline mechanism,
//! as og.procgen.splineAlong does.
use crate::cook::source_schemas::{
    desc::Desc,
    procedural::{ScatterGate, ScatterPlotSide, ScatterPlots},
};
use crate::cook::systems::terrain;
use og_worldgen::ground::Ground;
use og_worldgen::spline::{self, Line, Station};

type V = [f64; 2];

/// The sides in the order they follow each other, the yard on the left: each
/// runs from its own corner of [`corners`] to the next one's.
const SIDES: [ScatterPlotSide; 4] = [
    ScatterPlotSide::Front,
    ScatterPlotSide::Right,
    ScatterPlotSide::Back,
    ScatterPlotSide::Left,
];

/// The way from `a` to `b`, and how far.
fn way(a: V, b: V) -> (V, f64) {
    let d = [b[0] - a[0], b[1] - a[1]];
    let l = d[0].hypot(d[1]);
    (d.map(|v| v / l.max(1e-9)), l)
}

/// A footprint's corners from the front's left end seen from the road, on
/// round with the yard on the left, `inset` metres in from its edges; none
/// where that leaves no yard.
fn corners(footprint: [V; 4], inset: f64) -> Option<[V; 4]> {
    let [a, b, c, d] = footprint;
    let q = [b, a, d, c];
    let ways: [V; 4] = std::array::from_fn(|i| way(q[i], q[(i + 1) % 4]).0);
    let moved: [V; 4] = std::array::from_fn(|i| {
        // Where the lines of the side that ends here and the one that begins
        // cross, each moved to its left.
        let (u, v) = (ways[(i + 3) % 4], ways[i]);
        let turn = u[0] * v[1] - u[1] * v[0];
        let along = (1.0 - u[0] * v[0] - u[1] * v[1]) / turn;
        [
            q[i][0] + inset * (u[1] + u[0] * along),
            q[i][1] + inset * (u[1] * along - u[0]),
        ]
    });
    (0..4)
        .all(|i| {
            let (w, l) = way(moved[i], moved[(i + 1) % 4]);
            l > 1e-3 && w[0] * ways[i][0] + w[1] * ways[i][1] > 0.0
        })
        .then_some(moved)
}

/// The stretches of `[from, to]` outside `skip`; a single point is one.
fn runs(from: f64, to: f64, skip: &[V]) -> Vec<V> {
    let mut skip: Vec<V> = (skip.iter()).map(|[a, b]| [a.min(*b), a.max(*b)]).collect();
    skip.sort_by(|a, b| a[0].total_cmp(&b[0]));
    if from == to {
        let kept = !skip.iter().any(|[a, b]| (*a..=*b).contains(&from));
        return kept.then_some([from, to]).into_iter().collect();
    }
    let mut out = Vec::new();
    let mut at = from;
    for [a, b] in skip.into_iter().chain([[to, to]]) {
        if a.min(to) - at > 1e-3 {
            out.push([at, a.min(to)]);
        }
        at = at.max(b);
    }
    out
}

/// The copies `plots.along` lays round the plots, about the terrain's centre;
/// `kind` checks each layer's kind against the scatter's.
pub(super) fn along(
    f: &terrain::Field,
    plots: &ScatterPlots,
    kind: &dyn Fn(u32) -> Result<(), String>,
) -> Result<Vec<spline::Laid>, String> {
    let settled = (f.settled.as_ref())
        .filter(|t| !t.plots.is_empty())
        .ok_or("scatter plots: the projected terrain has no plots stage that laid a plot")?;
    let (lattice, height, half) = super::roads::heights(f);
    let ground = Ground::new(&lattice, &height);
    let mut out = Vec::new();
    for (k, Desc(a, cook)) in plots.along.iter().enumerate() {
        kind(a.kind)?;
        let fail = |e: String| format!("plots.along {k}: {e}");
        let sides = cook.sides.as_deref().unwrap_or(&SIDES);
        let inset = f64::from(cook.inset.unwrap_or(0.0));
        let share = cook.share.unwrap_or(1.0);
        let gate = cook.gate.as_ref();
        if !(inset.is_finite() && inset >= 0.0) {
            return Err(fail("inset must be 0 or more".into()));
        }
        if !(0.0..=1.0).contains(&share) {
            return Err(fail("share must be 0 to 1".into()));
        }
        if gate.is_some_and(|g| {
            !(g.width.is_finite() && g.width >= 0.0 && (0.0..=1.0).contains(&g.at.unwrap_or(0.5)))
        }) {
            return Err(fail("gate needs a width of 0 or more, at 0 to 1".into()));
        }
        if gate.is_some() && !sides.contains(&ScatterPlotSide::Front) {
            return Err(fail("gate opens the front, which sides leaves out".into()));
        }
        let base = og_generation::spline_along(a).map_err(fail)?;
        base.check().map_err(fail)?;
        for (i, plot) in settled.plots.iter().enumerate() {
            // Each plot its own stream of the layer's seed.
            let own = og_core::hash::mix64(u64::from(a.seed) << 32 | i as u64);
            if f64::from((own >> 40) as u32) >= f64::from(share) * f64::from(1 << 24) {
                continue;
            }
            let at = |n: usize| {
                let p = plot.footprint.get(n).copied().unwrap_or_default();
                [f64::from(p.x) + half[0], f64::from(p.y) + half[1]]
            };
            let Some(q) = corners([at(0), at(1), at(2), at(3)], inset) else {
                continue;
            };
            for (n, side) in SIDES.iter().enumerate() {
                if !sides.contains(side) {
                    continue;
                }
                let (from, to) = (q[n], q[(n + 1) % 4]);
                let (forward, length) = way(from, to);
                let line = Line {
                    stations: [(from, 0.0), (to, length)]
                        .map(|(p, distance)| Station {
                            at: [p[0], f64::from(plot.height), p[1]],
                            forward,
                            distance,
                        })
                        .to_vec(),
                };
                let mut skip = base.skip.clone();
                if let (Some(ScatterGate { width, at }), ScatterPlotSide::Front) = (gate, side) {
                    let mid = length * f64::from(at.unwrap_or(0.5));
                    let wide = f64::from(*width) / 2.0;
                    skip.push([mid - wide, mid + wide]);
                }
                let end = match f64::from(base.to) {
                    to if to > 0.0 => to.min(length),
                    _ => length,
                };
                // The next side's first post stands on the corner they share.
                let shared =
                    base.stretch <= 0.0 && base.from <= 0.0 && sides.contains(&SIDES[(n + 1) % 4]);
                for (r, [from, to]) in runs(f64::from(base.from), end, &skip)
                    .into_iter()
                    .enumerate()
                {
                    let parts = ((to - from) / f64::from(base.spacing)).round().max(1.0);
                    let mut al = base.clone();
                    al.seed = og_core::hash::mix64(own ^ (n << 16 | r) as u64) as u32;
                    al.skip.clear();
                    let each = if to > from {
                        (to - from) / parts
                    } else {
                        f64::from(base.spacing)
                    };
                    let last = if shared && to >= length {
                        each / 2.0
                    } else {
                        0.0
                    };
                    (al.from, al.to) = (from as f32, (to - last) as f32);
                    // A hair under, so rounding never loses the last one.
                    al.spacing = (each * (1.0 - 1e-5)) as f32;
                    let placed =
                        spline::along(&line, &al, Some(ground), &|_, _| true).map_err(fail)?;
                    out.extend(placed.into_iter().map(|mut p| {
                        p.at[0] -= half[0];
                        p.at[2] -= half[1];
                        p
                    }));
                }
            }
        }
    }
    Ok(out)
}
