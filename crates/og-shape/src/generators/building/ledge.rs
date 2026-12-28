//! What sheds water down an outer wall: a sill, a course, the eaves. The
//! wall is cut where a ledge's run begins and ends, and each corner carries
//! how much runs there in its colour's alpha (1 less it), which a weathered
//! material stains and the rain follows (og-render's `material_wear.wgsl`).

use glam::{DVec2, DVec3};

use super::acc::{Acc, SOLID, Use};
use super::trim::{Course, DRAWN, Dressing};

/// Collided and not drawn: what a wall cut for its ledges still is.
const COLLIDED: Use = SOLID;

/// A ledge along a wall: how much it sheds (0 to 1) at places along the wall,
/// straight between them, and nothing past them; from `y` down, thinning out
/// over `reach` metres.
pub(super) struct Ledge {
    pub shed: Vec<(f64, f64)>,
    pub y: f64,
    pub reach: f64,
}

impl Ledge {
    /// A wall `len` long under its eaves, its coping or a terrace, at `y`.
    pub fn eaves(len: f64, y: f64) -> Ledge {
        Ledge {
            shed: vec![(0.0, 0.7), (len, 0.7)],
            y,
            reach: 1.4,
        }
    }

    /// The course `c` round a storey standing at `floor`.
    pub fn course(c: &Course, len: f64, floor: f64) -> Option<Ledge> {
        (c.projection > 0.0).then(|| Ledge {
            shed: vec![(0.0, 0.5), (len, 0.5)],
            y: floor + c.bottom,
            reach: 0.9,
        })
    }

    /// The sill under a window's hole `[s0, s1, y0, y1]`: its ends shed most,
    /// where water runs along it to.
    pub fn sill([s0, s1, y0, _]: [f64; 4], d: &Dressing) -> Option<Ledge> {
        let t = d.sill.as_ref()?;
        let (a, b) = (s0 - t.overhang, s1 + t.overhang);
        let end = 0.16_f64.min((b - a) / 4.0);
        Some(Ledge {
            shed: vec![
                (a - 0.05, 0.0),
                (a + 0.04, 1.0),
                (a + end, 0.45),
                (b - end, 0.45),
                (b - 0.04, 1.0),
                (b + 0.05, 0.0),
            ],
            y: y0 - t.height,
            reach: 1.9,
        })
    }

    /// What reaches `(s, y)` of it, in a piece of wall about `mid`.
    fn at(&self, s: f64, y: f64, mid: DVec2) -> f64 {
        let down = self.y - y;
        if mid.y > self.y || mid.y < self.y - self.reach {
            return 0.0;
        }
        let across = self
            .shed
            .windows(2)
            .find(|w| w[0].0 <= mid.x && mid.x <= w[1].0)
            .map_or(0.0, |w| {
                let t = ((s - w[0].0) / (w[1].0 - w[0].0)).clamp(0.0, 1.0);
                w[0].1 + (w[1].1 - w[0].1) * t
            });
        let left = (1.0 - down / self.reach).clamp(0.0, 1.0);
        across * left * left.sqrt()
    }

    /// Where a wall is cut for it, up the wall.
    fn rows(&self) -> [f64; 4] {
        [0.0, 0.3, 0.6, 1.0].map(|t| self.y - self.reach * t)
    }
}

/// `at`, sorted, once each, between `lo` and `hi`.
fn cuts(at: impl Iterator<Item = f64>, [lo, hi]: [f64; 2]) -> Vec<f64> {
    // (No sliver narrower than a centimetre.)
    let mut out: Vec<f64> = at.filter(|v| *v > lo + 0.01 && *v < hi - 0.01).collect();
    out.sort_by(f64::total_cmp);
    out.dedup_by(|b, a| *b - *a < 0.01);
    out.insert(0, lo);
    out.push(hi);
    out
}

impl Acc {
    /// [`Acc::panel`]'s outer wall under `ledges`, whose water an opening
    /// below one catches; `share` of what they shed runs down this house.
    #[allow(clippy::too_many_arguments)]
    pub fn shed_panel(
        &mut self,
        label: &str,
        a: DVec3,
        e: DVec3,
        n: DVec3,
        s: [f64; 2],
        y: [f64; 2],
        holes: &[[f64; 4]],
        uv: [f64; 2],
        ledges: &[Ledge],
        share: f64,
    ) {
        for [x0, x1, y0, y1] in Acc::between(s, y, holes) {
            let (quad, map) = Acc::quad(a, e, [x0, x1, y0, y1], uv);
            self.surface(None, &quad, &[], n, &map, COLLIDED);
            let near: Vec<&Ledge> = ledges
                .iter()
                .filter(|l| {
                    let mid = (x0 + x1) / 2.0;
                    let caught = |h: &[f64; 4]| {
                        h[0] <= mid && mid <= h[1] && h[3] <= l.y + 1e-9 && h[3] >= y1 - 1e-9
                    };
                    l.y > y0
                        && l.y - l.reach < y1
                        && l.shed[0].0 < x1
                        && l.shed[l.shed.len() - 1].0 > x0
                        && !holes.iter().any(caught)
                })
                .collect();
            let across = cuts(
                near.iter().flat_map(|l| l.shed.iter().map(|p| p.0)),
                [x0, x1],
            );
            let up = cuts(near.iter().flat_map(|l| l.rows()), [y0, y1]);
            for w in across.windows(2) {
                for h in up.windows(2) {
                    let piece = [w[0], w[1], h[0], h[1]];
                    let mid = DVec2::new((w[0] + w[1]) / 2.0, (h[0] + h[1]) / 2.0);
                    let runs = |s: f64, y: f64| {
                        near.iter().map(|l| l.at(s, y, mid)).fold(0.0, f64::max) * share
                    };
                    let (quad, map) = Acc::quad(a, e, piece, uv);
                    self.surface(Some(label), &quad, &[], n, &map, DRAWN);
                    let alpha = [(0, 2), (1, 2), (1, 3), (0, 3)]
                        .map(|(i, j)| (1.0 - runs(piece[i], piece[j])) as f32);
                    let m = self.parts.get_mut(label).expect("the piece just drawn");
                    let drawn = m.positions.len() - alpha.len();
                    m.colors.resize(drawn, [1.0; 4]);
                    m.colors.extend(alpha.map(|a| [1.0, 1.0, 1.0, a]));
                }
            }
        }
    }
}
