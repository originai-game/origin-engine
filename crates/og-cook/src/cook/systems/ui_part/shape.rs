//! Signed distances of a part's shapes, in the picture's pixels: below 0
//! inside, the distance in from the edge.
use og_author::source_schemas::procedural::ui_part::{UiCornerKind, UiMirror, UiShape, UiSolid};

type P = [f32; 2];

/// A shape ready to measure: its curves cut into straight pieces and its
/// copies over the picture's middle told apart.
pub(super) struct Field {
    form: Form,
    rim: Option<f32>,
    mirror: Option<UiMirror>,
    size: P,
    /// Left, top, right, bottom of the shape itself, before it is mirrored.
    bounds: [f32; 4],
}

enum Form {
    Box {
        mid: P,
        half: P,
        corner: Option<(UiCornerKind, f32)>,
    },
    Disc {
        at: P,
        radius: f32,
    },
    /// Pieces, each with the stroke's half width at its two ends, and
    /// whether they close round an inside.
    Line {
        pieces: Vec<(P, P, f32, f32)>,
        closed: bool,
    },
}

impl Field {
    pub fn new(solid: &UiSolid, size: [u32; 2]) -> Result<Self, String> {
        let size = size.map(|v| v as f32);
        let (form, bounds) = match &solid.shape {
            UiShape::Box { rect, corner } => {
                let [l, t, r, b] = *rect;
                if l >= r || t >= b {
                    return Err(format!(
                        "its box [{l}, {t}, {r}, {b}] is left, top, right, bottom, and has no area"
                    ));
                }
                let half = [(r - l) / 2.0, (b - t) / 2.0];
                let corner = corner.as_ref().map(|c| (c.kind, c.size));
                let most = half[0].min(half[1]);
                if let Some((_, c)) = corner
                    && c > most
                {
                    return Err(format!(
                        "its corners are {c} px and its box leaves {most}, half its shorter side"
                    ));
                }
                let mid = [(l + r) / 2.0, (t + b) / 2.0];
                (Form::Box { mid, half, corner }, *rect)
            }
            UiShape::Disc { at, radius } => (
                Form::Disc {
                    at: *at,
                    radius: *radius,
                },
                [
                    at[0] - radius,
                    at[1] - radius,
                    at[0] + radius,
                    at[1] + radius,
                ],
            ),
            UiShape::Outline { points, smooth } => {
                let points = curve(points, true, smooth.unwrap_or(false));
                line(&points, true, 0.0, 0.0)
            }
            UiShape::Stroke {
                points,
                width,
                end,
                smooth,
            } => {
                let points = curve(points, false, smooth.unwrap_or(false));
                line(&points, false, width / 2.0, end.unwrap_or(*width) / 2.0)
            }
        };
        let field = Self {
            form,
            rim: solid.rim,
            mirror: solid.mirror,
            size,
            bounds,
        };
        if !field
            .copies()
            .any(|b| b[2] > 0.0 && b[3] > 0.0 && b[0] < size[0] && b[1] < size[1])
        {
            return Err(format!(
                "it lies outside the picture: [{}, {}, {}, {}] on {} by {}",
                bounds[0], bounds[1], bounds[2], bounds[3], size[0], size[1]
            ));
        }
        Ok(field)
    }

    fn flips(&self) -> &'static [[bool; 2]] {
        match self.mirror {
            None => &[[false, false]],
            Some(UiMirror::X) => &[[false, false], [true, false]],
            Some(UiMirror::Y) => &[[false, false], [false, true]],
            Some(UiMirror::Xy) => &[[false, false], [true, false], [false, true], [true, true]],
        }
    }

    fn copies(&self) -> impl Iterator<Item = [f32; 4]> + '_ {
        self.flips().iter().map(|flip| {
            let mut b = self.bounds;
            for a in 0..2 {
                if flip[a] {
                    (b[a], b[a + 2]) = (self.size[a] - b[a + 2], self.size[a] - b[a]);
                }
            }
            b
        })
    }

    /// The box round the shape and its copies.
    pub fn bounds(&self) -> [f32; 4] {
        self.copies()
            .reduce(|a, b| {
                [
                    a[0].min(b[0]),
                    a[1].min(b[1]),
                    a[2].max(b[2]),
                    a[3].max(b[3]),
                ]
            })
            .expect("a shape is its own first copy")
    }

    /// The lowest value of [`Field::at`], within a tenth of a pixel: how far
    /// in the solid's middle lies.
    pub fn deepest(&self) -> f32 {
        let b = self.bounds;
        // Squares over it, the most promising first; one whose middle lies
        // too far out to hold a lower value goes.
        let side = (b[2] - b[0]).min(b[3] - b[1]).max(1.0);
        let mut squares = Vec::new();
        let mut y = b[1];
        while y < b[3] {
            let mut x = b[0];
            while x < b[2] {
                squares.push(([x + side / 2.0, y + side / 2.0], side / 2.0));
                x += side;
            }
            y += side;
        }
        let mut best = 0.0f32;
        while let Some((mid, half)) = squares.pop() {
            let d = self.at(mid);
            best = best.min(d);
            if half < 0.2 || d - half * 1.7 > best - 0.1 {
                continue;
            }
            let h = half / 2.0;
            for [sx, sy] in [[-h, -h], [h, -h], [-h, h], [h, h]] {
                squares.push(([mid[0] + sx, mid[1] + sy], h));
            }
        }
        best
    }

    /// The distance to its edge, or to its band's.
    pub fn at(&self, p: P) -> f32 {
        let mut d = f32::MAX;
        for flip in self.flips() {
            let q = [
                if flip[0] { self.size[0] - p[0] } else { p[0] },
                if flip[1] { self.size[1] - p[1] } else { p[1] },
            ];
            d = d.min(self.form.at(q));
        }
        match self.rim {
            Some(rim) => d.max(-d - rim),
            None => d,
        }
    }
}

impl Form {
    fn at(&self, p: P) -> f32 {
        match self {
            Form::Box { mid, half, corner } => {
                let q = [
                    (p[0] - mid[0]).abs() - half[0],
                    (p[1] - mid[1]).abs() - half[1],
                ];
                let plain = length([q[0].max(0.0), q[1].max(0.0)]) + q[0].max(q[1]).min(0.0);
                match *corner {
                    None => plain,
                    Some((UiCornerKind::Round, r)) => {
                        let q = [q[0] + r, q[1] + r];
                        length([q[0].max(0.0), q[1].max(0.0)]) + q[0].max(q[1]).min(0.0) - r
                    }
                    Some((UiCornerKind::Cut, s)) => {
                        plain.max((q[0] + q[1] + s) * std::f32::consts::FRAC_1_SQRT_2)
                    }
                    Some((UiCornerKind::Scoop, r)) => plain.max(r - length(q)),
                    Some((UiCornerKind::Step, s)) => {
                        // In from a notch's two walls, or round its inner point.
                        let n = [q[0] + s, q[1] + s];
                        let notch = if n[0] < 0.0 && n[1] < 0.0 {
                            -length(n)
                        } else {
                            n[0].min(n[1])
                        };
                        plain.max(notch)
                    }
                }
            }
            Form::Disc { at, radius } => length([p[0] - at[0], p[1] - at[1]]) - radius,
            Form::Line { pieces, closed } => {
                let mut d = f32::MAX;
                let mut inside = false;
                for &(a, b, ra, rb) in pieces {
                    let ab = [b[0] - a[0], b[1] - a[1]];
                    let ap = [p[0] - a[0], p[1] - a[1]];
                    let along = ab[0] * ab[0] + ab[1] * ab[1];
                    let t = if along > 0.0 {
                        ((ap[0] * ab[0] + ap[1] * ab[1]) / along).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    let off = length([ap[0] - ab[0] * t, ap[1] - ab[1] * t]);
                    d = d.min(off - ra - (rb - ra) * t);
                    if *closed
                        && (a[1] > p[1]) != (b[1] > p[1])
                        && p[0] < a[0] + ab[0] * (p[1] - a[1]) / ab[1]
                    {
                        inside = !inside;
                    }
                }
                if inside { -d } else { d }
            }
        }
    }
}

fn length(v: P) -> f32 {
    (v[0] * v[0] + v[1] * v[1]).sqrt()
}

/// A Catmull-Rom curve through the points, or the points themselves.
fn curve(points: &[P], closed: bool, smooth: bool) -> Vec<P> {
    if !smooth {
        return points.to_vec();
    }
    const STEPS: usize = 10;
    let n = points.len();
    let at = |i: isize| {
        if closed {
            points[i.rem_euclid(n as isize) as usize]
        } else {
            points[i.clamp(0, n as isize - 1) as usize]
        }
    };
    let spans = if closed { n } else { n - 1 };
    let mut out = Vec::with_capacity(spans * STEPS + 1);
    for i in 0..spans as isize {
        let [a, b, c, d] = [at(i - 1), at(i), at(i + 1), at(i + 2)];
        for s in 0..STEPS {
            let t = s as f32 / STEPS as f32;
            out.push([0, 1].map(|k| {
                0.5 * (2.0 * b[k]
                    + (c[k] - a[k]) * t
                    + (2.0 * a[k] - 5.0 * b[k] + 4.0 * c[k] - d[k]) * t * t
                    + (3.0 * b[k] - a[k] - 3.0 * c[k] + d[k]) * t * t * t)
            }));
        }
    }
    if !closed {
        out.push(points[n - 1]);
    }
    out
}

fn line(points: &[P], closed: bool, start: f32, end: f32) -> (Form, [f32; 4]) {
    let total: f32 = points
        .windows(2)
        .map(|w| length([w[1][0] - w[0][0], w[1][1] - w[0][1]]))
        .sum();
    let mut gone = 0.0;
    let mut pieces = Vec::with_capacity(points.len());
    let count = if closed {
        points.len()
    } else {
        points.len() - 1
    };
    for i in 0..count {
        let (a, b) = (points[i], points[(i + 1) % points.len()]);
        let next = gone + length([b[0] - a[0], b[1] - a[1]]);
        let width = |s: f32| start + (end - start) * if total > 0.0 { s / total } else { 0.0 };
        pieces.push((a, b, width(gone), width(next)));
        gone = next;
    }
    let far = start.max(end);
    let mut bounds = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
    for p in points {
        bounds = [
            bounds[0].min(p[0] - far),
            bounds[1].min(p[1] - far),
            bounds[2].max(p[0] + far),
            bounds[3].max(p[1] + far),
        ];
    }
    (Form::Line { pieces, closed }, bounds)
}
