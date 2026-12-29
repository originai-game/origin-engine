//! Tables and desks: a top of boards on legs, with bays of drawers under a
//! desk's ends.

use super::maker::{circle, oval, rounded};
use super::stuff::{MAIN, METAL, TRIM};
use super::support::Frame;
use super::{Bay, Cell, Fill, Kind, LegShape, Make, Outline, Use, Work, corners};
use glam::{DVec2, DVec3};
use og_core::math::double::{FRAC_PI_2, PI, pow};

pub(super) fn outline(o: Outline, half: DVec2, soft: f64, n: usize) -> Vec<DVec2> {
    match o {
        Outline::Rect => rounded(half, soft, if soft > 0.03 { 4 } else { 1 }),
        Outline::Round => {
            let r = half.min_element();
            circle(r, n)
        }
        Outline::Oval => oval(half, n),
        Outline::Octagon => rounded(half, half.min_element() * 0.58, 1),
        Outline::Pointed => {
            // Its sides fall straight, then draw in to the point.
            let n = (n / 2).max(3);
            let side = (0..=n).map(|i| {
                let t = i as f64 / n as f64;
                let k = 1.0 - (1.0 - t) * (1.0 - t);
                let y = 0.35 - 1.35 * k;
                let x = (1.0 - pow((0.35 - y) / 1.35, 1.9)).max(0.0);
                DVec2::new(x, y) * half
            });
            let left: Vec<DVec2> = side.collect();
            let right = left[..n].iter().rev().copied();
            std::iter::once(half * DVec2::new(-1.0, 1.0))
                .chain(left.iter().map(|p| DVec2::new(-p.x, p.y)))
                .chain(right)
                .chain([half])
                .collect()
        }
    }
}

impl Work<'_> {
    /// Boards across `depth`, unless told how many.
    pub(super) fn boards(&mut self, depth: f64) -> usize {
        if self.d.top.boards > 0 {
            return self.d.top.boards as usize;
        }
        let each = match self.make() {
            Make::Rustic => 0.2,
            Make::Country => 0.15,
            Make::Industrial => 0.12,
            // One board as far as the eye can tell: veneer, or glued true.
            Make::Classic | Make::Modern => return 1,
        };
        let each = self.about(each, 0.2);
        (depth / each).round().max(1.0) as usize
    }

    pub(super) fn thick(&mut self, usual: f64) -> f64 {
        match self.d.top.thickness {
            t if t > 0.0 => t,
            _ => {
                let t = usual * self.stout;
                self.about(t, 0.1)
            }
        }
    }
}

pub(super) fn table(w: &mut Work<'_>) {
    let desk = w.d.kind == Kind::Desk;
    let make = w.make();
    if make == Make::Industrial || (w.d.finishes.iter().any(|f| f.slot == TRIM)) {
        let wood = w.finishes[0].stuff;
        w.finish(TRIM, wood);
    }
    let a = w.origin();
    let shape = match w.d.top.outline {
        Some(o) => o,
        None if desk || w.d.size.x > 0.0 && w.d.size.z > 0.0 && w.size.x > w.size.z * 1.05 => {
            Outline::Rect
        }
        None => w.choose(&[
            Outline::Rect,
            Outline::Rect,
            Outline::Rect,
            Outline::Round,
            Outline::Oval,
        ]),
    };
    if shape == Outline::Round {
        // As wide as it is deep: what is given, else between the two.
        let r = match (w.d.size.x, w.d.size.z) {
            (x, z) if x > 0.0 && z > 0.0 => x.min(z),
            (x, z) if x > 0.0 || z > 0.0 => x.max(z),
            _ => (w.size.x * w.size.z).sqrt().min(1.3),
        };
        (w.size.x, w.size.z) = (r, r);
    }
    let size = w.size;
    let thick = w.thick(0.032);
    let under = size.y - thick;
    let half = DVec2::new(size.x, size.z) / 2.0;
    let soft = match make {
        Make::Modern => 0.03,
        Make::Classic => 0.02,
        _ => 0.006,
    };
    let n = w.m.round(half.max_element()).max(16);
    let o = outline(shape, half, soft, n);
    let boards = w.boards(size.z);
    let top = if w.d.finishes.iter().any(|f| f.slot == TRIM) || make == Make::Industrial {
        TRIM
    } else {
        MAIN
    };
    w.m.slab(top, a.go(0.0, under, 0.0), &o, thick, boards);
    if boards > 1 && make == Make::Rustic {
        // Battens hold the boards; the nails that hold them show.
        for s in [-1.0, 1.0] {
            let x = s * half.x * 0.62;
            let across = if shape == Outline::Rect { 0.86 } else { 0.64 };
            w.m.board(
                MAIN,
                a.go(x, under - 0.02, 0.0),
                0.09,
                0.04,
                size.z * across,
            );
        }
    }
    let legs: &[LegShape] = match (make, shape) {
        (Make::Industrial, _) => &[
            LegShape::Square,
            LegShape::Cross,
            LegShape::Sled,
            LegShape::Splayed,
        ],
        (Make::Classic | Make::Country, Outline::Round | Outline::Oval | Outline::Octagon) => {
            &[LegShape::Pedestal]
        }
        (Make::Rustic, Outline::Rect) => &[
            LegShape::Trestle,
            LegShape::Square,
            LegShape::Cross,
            LegShape::Slab,
        ],
        (Make::Rustic, _) => &[LegShape::Square, LegShape::Splayed],
        (Make::Country, _) => &[
            LegShape::Turned,
            LegShape::Square,
            LegShape::Trestle,
            LegShape::Taper,
        ],
        (Make::Classic, _) => &[LegShape::Turned, LegShape::Taper],
        (Make::Modern, _) => &[
            LegShape::Splayed,
            LegShape::Taper,
            LegShape::Sled,
            LegShape::Round,
        ],
    };
    let kind = if desk && w.d.legs.shape.is_none() {
        if make == Make::Industrial {
            LegShape::Square
        } else {
            LegShape::Taper
        }
    } else {
        w.leg_shape(legs)
    };
    let over = w.d.top.overhang.unwrap_or(match (shape, make) {
        (Outline::Rect, Make::Modern) => 0.03,
        (Outline::Rect, _) => 0.06,
        _ => half.min_element() * 0.2,
    });
    // A round top's legs stand in its square.
    let k = if shape == Outline::Rect || kind == LegShape::Pedestal {
        1.0
    } else {
        0.76
    };
    let frame = ((half - DVec2::splat(over)) * k).max(DVec2::splat(0.06));
    let leg = if make == Make::Industrial {
        0.042
    } else {
        0.07
    } * (size.y / 0.75).clamp(0.6, 1.2);
    let slot = if make == Make::Industrial {
        METAL
    } else {
        MAIN
    };
    let rails = matches!(make, Make::Rustic | Make::Industrial) && !desk;
    let framed = matches!(
        kind,
        LegShape::Square | LegShape::Taper | LegShape::Turned | LegShape::Round
    );
    let front = desk || !w.d.bays.is_empty();
    w.legs(
        a,
        slot,
        kind,
        &Frame {
            half: frame,
            top: under,
            leg,
            rails,
        },
    );
    if framed && !front {
        let tall = w.about(0.095, 0.1) * (size.y / 0.75).clamp(0.5, 1.1);
        if slot == METAL {
            for (p, q) in corners(frame - DVec2::splat(leg / 2.0)).into_iter().zip({
                let mut c = corners(frame - DVec2::splat(leg / 2.0));
                c.rotate_left(1);
                c
            }) {
                let s = DVec2::splat(leg * 0.8);
                let y = under - leg / 2.0;
                w.m.beam(
                    METAL,
                    a,
                    DVec3::new(p.x, y, p.y),
                    DVec3::new(q.x, y, q.y),
                    s,
                    s,
                );
            }
        } else {
            w.apron(a, frame, leg * w.stout, under, tall);
        }
    }
    if front {
        let t = leg * w.stout * 0.5;
        let inner = (frame - DVec2::splat(t)) * 2.0;
        let bays = if w.d.bays.is_empty() {
            // Drawers at one end or both, and room for the knees.
            let deep = |n: usize| Bay {
                share: 1.0,
                cells: vec![
                    Cell {
                        fill: Fill::Drawer,
                        share: 1.0,
                        shelves: 0
                    };
                    n
                ],
            };
            let both = size.x > 1.3 && w.d.variation > 0.0 && w.m.chance(0.5);
            let knees = Bay {
                share: if both { 1.7 } else { 2.1 },
                cells: Vec::new(),
            };
            let n = if w.d.variation > 0.0 {
                2 + (w.m.unit() * 3.0) as usize
            } else {
                3
            };
            if both {
                vec![deep(n), knees, deep(n)]
            } else {
                vec![knees, deep(n)]
            }
        } else {
            w.d.bays.clone()
        };
        let deepest = bays.iter().map(|b| b.cells.len()).max().unwrap_or(1).min(3) as f64;
        let tall = (0.15 * deepest).min(under * 0.8);
        w.bays(
            a.go(0.0, under - tall, 0.0),
            DVec3::new(inner.x, tall, inner.y),
            &bays,
            true,
        );
        w.front = 0.75;
    }
    w.m.solid(a.go(0.0, under + thick / 2.0, 0.0), size.x, thick, size.z);
    w.m.spot(
        "top",
        Use::Put,
        a.go(0.0, size.y, 0.0),
        DVec3::new(size.x * k, 0.5, size.z * k),
    );
    // Where chairs go: along each side and at the ends.
    let round = shape == Outline::Round;
    if desk {
        w.m.spot(
            "place",
            Use::Stand,
            a.go(0.0, 0.0, half.y + 0.25).yaw(PI),
            DVec3::new(0.6, 1.8, 0.6),
        );
    } else if round {
        let n = ((size.x * PI / 0.68) as usize).clamp(2, 12);
        for k in 0..n {
            let b = a.yaw(2.0 * PI * k as f64 / n as f64);
            w.m.spot(
                "place",
                Use::Stand,
                b.go(0.0, 0.0, half.x + 0.2).yaw(PI),
                DVec3::new(0.6, 1.8, 0.6),
            );
        }
    } else {
        let n = ((size.x - 0.1) / 0.62).floor().max(1.0) as usize;
        for s in [0.0, PI] {
            for k in 0..n {
                let x = size.x * ((k as f64 + 0.5) / n as f64 - 0.5);
                let b = a.yaw(s).go(x, 0.0, half.y + 0.2).yaw(PI);
                w.m.spot("place", Use::Stand, b, DVec3::new(0.6, 1.8, 0.6));
            }
        }
        if size.z > 0.7 {
            for s in [-1.0, 1.0] {
                let b = a.yaw(s * FRAC_PI_2).go(0.0, 0.0, half.x + 0.2).yaw(PI);
                w.m.spot("place", Use::Stand, b, DVec3::new(0.6, 1.8, 0.6));
            }
        }
    }
}
