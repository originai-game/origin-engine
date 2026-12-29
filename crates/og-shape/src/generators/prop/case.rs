//! Cases: cabinets, wardrobes, chests of drawers, shelves and counters are
//! one carcass of boards, its front cut into bays and those into cells. And
//! the chest with a lid.

use super::maker::{At, curve, rounded};
use super::stuff::{GLASS, GOODS, MAIN, METAL, TRIM};
use super::support::Frame;
use super::{Bay, Cell, Fill, Goods, Kind, LegShape, Make, Use, Work};
use glam::{DVec2, DVec3, Vec2Swizzles};
use og_core::math::double::{FRAC_PI_2, PI, sin_cos};

const fn cell(fill: Fill, share: f64, shelves: u32) -> Cell {
    Cell {
        fill,
        share,
        shelves,
    }
}

/// How far a door swings.
const SWING: f64 = 1.9;

impl Work<'_> {
    fn own_bays(&mut self) -> Vec<Bay> {
        use Fill::*;
        let wide = self.size.x;
        let n = |each: f64| (wide / each).round().max(1.0) as usize;
        let count = self.d.count;
        let bay = |cells: Vec<Cell>| Bay { share: 1.0, cells };
        match self.d.kind {
            Kind::Drawers => {
                let rows = if count > 0 {
                    count as usize
                } else {
                    self.choose(&[4, 3, 5])
                };
                let split = wide > 0.7 && self.d.variation > 0.0 && self.m.chance(0.6);
                let mut rows: Vec<Cell> = (0..rows)
                    .map(|k| cell(Drawer, 1.0 + 0.16 * k as f64, 0))
                    .collect();
                if split {
                    // Two small ones side by side on top.
                    rows[0].shelves = 2;
                }
                vec![bay(rows); n(1.4)]
            }
            Kind::Wardrobe => {
                let drawer = self.d.variation > 0.0 && self.m.chance(0.55);
                let door = cell(Door, 1.0, 1);
                let mut bays = vec![
                    bay(if drawer {
                        vec![door, cell(Drawer, 0.17, 0)]
                    } else {
                        vec![door]
                    });
                    n(0.52)
                ];
                if bays.len() == 2 && drawer {
                    bays = vec![bay(vec![cell(Doors, 1.0, 1), cell(Drawer, 0.17, 0)])];
                }
                bays
            }
            Kind::Shelf => {
                let shelves = if count > 0 {
                    count
                } else {
                    (self.size.y / 0.36).round().max(1.0) as u32
                } - 1;
                vec![bay(vec![cell(Open, 1.0, shelves)]); n(1.05)]
            }
            Kind::Counter => {
                // The keeper's side; the front is panelled.
                let shelves = if count > 0 { count } else { 1 };
                vec![bay(vec![cell(Open, 1.0, shelves)]); n(0.9)]
            }
            _ => {
                let shelves = if count > 0 { count } else { 1 };
                let doors = if wide > 0.75 {
                    cell(Doors, 1.0, shelves)
                } else {
                    cell(Door, 1.0, shelves)
                };
                let tall = self.size.y > 1.45;
                match self.choose(&[0, 1, 2, 3]) {
                    _ if tall => {
                        let glass = cell(Glass, 1.3, 3);
                        vec![bay(vec![glass, cell(Drawer, 0.22, 0), doors]); n(1.2)]
                    }
                    0 => vec![bay(vec![cell(Drawer, 0.28, 0), doors]); n(1.2)],
                    1 => vec![bay(vec![doors]); n(1.2)],
                    2 if wide > 0.8 => vec![
                        bay(vec![cell(Door, 1.0, shelves)]),
                        bay(vec![
                            cell(Drawer, 1.0, 0),
                            cell(Drawer, 1.0, 0),
                            cell(Drawer, 1.2, 0),
                        ]),
                        bay(vec![cell(Door, 1.0, shelves)]),
                    ],
                    _ => vec![bay(vec![cell(Drawer, 0.28, 0), cell(Door, 1.0, shelves)]); n(0.55)],
                }
            }
        }
    }

    /// Bays between uprights in a box `size` standing on `a`, its front at
    /// +z; `closed` gives it a floor and a back of its own.
    pub(super) fn bays(&mut self, a: At, size: DVec3, bays: &[Bay], closed: bool) {
        let t = 0.019 * self.stout.max(0.85);
        let total: f64 = bays.iter().map(|b| b.share).sum();
        let mut x = -size.x / 2.0;
        for (i, b) in bays.iter().enumerate() {
            let wide = size.x * b.share / total;
            let mid = x + wide / 2.0;
            x += wide;
            if b.cells.is_empty() {
                continue;
            }
            let own = closed;
            if own || i > 0 {
                self.m.board(
                    MAIN,
                    a.go(
                        mid - wide / 2.0 + if own { t / 2.0 } else { 0.0 },
                        size.y / 2.0,
                        0.0,
                    ),
                    t,
                    size.y,
                    size.z,
                );
            }
            if own {
                self.m.board(
                    MAIN,
                    a.go(mid + wide / 2.0 - t / 2.0, size.y / 2.0, 0.0),
                    t,
                    size.y,
                    size.z,
                );
                self.m
                    .board(MAIN, a.go(mid, t / 2.0, 0.0), wide - 2.0 * t, t, size.z);
                self.m.board(
                    MAIN,
                    a.go(mid, size.y / 2.0, -size.z / 2.0 + 0.006),
                    wide - 2.0 * t,
                    size.y,
                    0.01,
                );
            }
            let leaves = self.m.solids.len();
            let inner = wide - if own { 2.0 * t } else { t };
            let shares: f64 = b.cells.iter().map(|c| c.share).sum();
            let floor = if own { t } else { 0.0 };
            let mut top = size.y;
            for (k, c) in b.cells.iter().enumerate() {
                let tall = (size.y - floor) * c.share / shares;
                let foot = top - tall;
                if k + 1 < b.cells.len() {
                    self.m
                        .board(MAIN, a.go(mid, foot, 0.0), inner, t, size.z - 0.002);
                }
                let (lo, hi) = (
                    foot + if k + 1 < b.cells.len() { t / 2.0 } else { 0.0 },
                    top - if k > 0 { t / 2.0 } else { 0.0 },
                );
                let across = if c.fill == Fill::Drawer {
                    c.shelves.max(1) as usize
                } else {
                    1
                };
                for j in 0..across {
                    let each = inner / across as f64;
                    let at = a.go(mid + each * (j as f64 + 0.5) - inner / 2.0, lo, 0.0);
                    if j > 0 {
                        self.m.board(
                            MAIN,
                            at.go(-each / 2.0, (hi - lo) / 2.0, 0.0),
                            t * 0.8,
                            hi - lo,
                            size.z * 0.98,
                        );
                    }
                    self.cell(
                        at,
                        DVec3::new(
                            each - if across > 1 { t * 0.8 } else { 0.0 },
                            hi - lo,
                            size.z,
                        ),
                        c,
                    );
                }
                top = foot;
            }
            if own {
                let size = DVec3::new(wide, size.y, size.z);
                self.m.shell(a.go(mid, size.y / 2.0, 0.0), size, leaves);
            }
        }
    }

    fn cell(&mut self, a: At, size: DVec3, c: &Cell) {
        let t = 0.017 * self.stout.max(0.85);
        let face = size.z / 2.0;
        if c.fill == Fill::Panel {
            self.front(
                a.go(0.0, size.y / 2.0, face - t / 2.0),
                DVec2::new(size.x, size.y),
                t,
                false,
            );
            return;
        }
        if c.fill != Fill::Drawer {
            let n = c.shelves as usize + 1;
            let mut y = 0.0;
            for k in 0..n {
                let next = size.y * (k + 1) as f64 / n as f64
                    + if k + 1 < n {
                        self.m.stray(0.012 * self.d.variation)
                    } else {
                        0.0
                    };
                let deep = size.z - if c.fill == Fill::Open { 0.004 } else { 0.03 };
                let b = a.go(0.0, y, if c.fill == Fill::Open { 0.0 } else { -0.013 });
                if k > 0 {
                    self.m.board(MAIN, b, size.x, t, deep);
                }
                let up = if k > 0 { t / 2.0 } else { 0.0 };
                let room = DVec3::new(size.x, next - y - up - t / 2.0, deep);
                self.m.spot("shelf", Use::Put, b.go(0.0, up, 0.0), room);
                self.stock(b.go(0.0, up, 0.0), room);
                y = next;
            }
        }
        let gap = 0.0018 + 0.002 * self.d.wear;
        match c.fill {
            Fill::Door | Fill::Doors | Fill::Glass => {
                let pair = c.fill == Fill::Doors || c.fill == Fill::Glass && size.x > 0.62;
                let wide = if pair { size.x / 2.0 } else { size.x };
                let left = !pair && self.d.variation > 0.0 && self.m.chance(0.5);
                for s in if pair {
                    vec![-1.0, 1.0]
                } else if left {
                    vec![-1.0]
                } else {
                    vec![1.0]
                } {
                    // `s` the side its hinges are on; it opens outward.
                    let hinge = a.point(DVec3::new(s * size.x / 2.0, 0.0, face));
                    self.m.moving("door", false, hinge, DVec3::Y * s, SWING);
                    let mid = if pair { s * wide / 2.0 } else { 0.0 };
                    let at = a.go(mid, size.y / 2.0, face - t / 2.0);
                    let d = DVec2::new(wide - 2.0 * gap, size.y - 2.0 * gap);
                    self.front(at, d, t, c.fill == Fill::Glass);
                    let high = if size.y > 1.2 {
                        -size.y * 0.02
                    } else {
                        size.y * 0.16
                    };
                    let grip = at.go(-s * (wide / 2.0 - 0.035), high, t / 2.0);
                    self.handle(grip, false);
                    self.m.spot(
                        "handle",
                        Use::Hold,
                        grip.go(0.0, 0.0, 0.03).yaw(PI),
                        DVec3::splat(0.08),
                    );
                    if matches!(self.make(), Make::Rustic | Make::Country) {
                        for y in [-0.34, 0.34] {
                            self.strap(
                                at.go(s * wide / 2.0, y * size.y, t / 2.0),
                                -s * wide * 0.42,
                            );
                        }
                    }
                    self.m.solid(at, d.x, d.y, t);
                    self.m.on = None;
                }
            }
            Fill::Drawer => {
                let reach = size.z * 0.78;
                self.m.moving(
                    "drawer",
                    true,
                    a.point(DVec3::new(0.0, 0.0, face)),
                    DVec3::Z,
                    reach,
                );
                let d = DVec2::new(size.x - 2.0 * gap, size.y - 2.0 * gap);
                let at = a.go(0.0, size.y / 2.0, face - t / 2.0);
                self.front(at, d, t, false);
                // The box behind it.
                let (deep, tall, b) = (size.z * 0.9, d.y * 0.78, 0.01);
                let back = a.go(0.0, gap + tall / 2.0, face - t - deep / 2.0);
                self.m.fine(|m| {
                    for s in [-1.0, 1.0] {
                        m.board(MAIN, back.go(s * (d.x / 2.0 - b), 0.0, 0.0), b, tall, deep);
                    }
                    m.board(MAIN, back.go(0.0, 0.0, -deep / 2.0), d.x - 2.0 * b, tall, b);
                    m.board(
                        MAIN,
                        back.go(0.0, -tall / 2.0 + b / 2.0, 0.0),
                        d.x - 2.0 * b,
                        b,
                        deep,
                    );
                });
                self.m.spot(
                    "drawer",
                    Use::Put,
                    back.go(0.0, b - tall / 2.0, 0.0),
                    DVec3::new(d.x - 0.03, tall - b, deep - 0.02),
                );
                let n = if d.x > 0.55 { 2 } else { 1 };
                for k in 0..n {
                    let x = if n == 1 {
                        0.0
                    } else {
                        (k as f64 - 0.5) * d.x * 0.52
                    };
                    self.handle(at.go(x, 0.0, t / 2.0), true);
                }
                self.m.spot(
                    "handle",
                    Use::Hold,
                    at.go(0.0, 0.0, t / 2.0 + 0.03).yaw(PI),
                    DVec3::splat(0.08),
                );
                self.m.solid(at, d.x, d.y, t);
                self.m.on = None;
            }
            Fill::Open | Fill::Panel => {}
        }
    }

    /// A door, a drawer's front or a panel `d` across about the middle of
    /// `a`, as the make joins one.
    pub(super) fn front(&mut self, a: At, d: DVec2, t: f64, glass: bool) {
        let make = self.make();
        let planks = make == Make::Rustic || make == Make::Industrial && !glass;
        if !glass && (make == Make::Modern || d.y < 0.13 || make == Make::Rustic && d.y < 0.3) {
            self.m.board(MAIN, a, d.x, d.y, t);
            return;
        }
        if planks && !glass {
            let n = (d.x / 0.13).round().max(1.0);
            for k in 0..n as usize {
                self.m.board(
                    MAIN,
                    a.go(d.x * ((k as f64 + 0.5) / n - 0.5), 0.0, 0.0),
                    d.x / n - 0.0015,
                    d.y,
                    t,
                );
            }
            if d.x > d.y * 2.0 {
                return;
            }
            for y in [-0.32, 0.32] {
                self.m.board(
                    MAIN,
                    a.go(0.0, y * d.y, -t * 0.9),
                    d.x * 0.92,
                    0.07_f64.min(d.y * 0.2),
                    t * 0.8,
                );
            }
            return;
        }
        let rail = (d.min_element() * 0.2).clamp(0.03, 0.075);
        for s in [-1.0, 1.0] {
            self.m
                .board(MAIN, a.go(s * (d.x - rail) / 2.0, 0.0, 0.0), rail, d.y, t);
            self.m.board(
                MAIN,
                a.go(0.0, s * (d.y - rail) / 2.0, 0.0),
                d.x - 2.0 * rail,
                rail,
                t,
            );
        }
        let inner = d - DVec2::splat(2.0 * rail);
        if glass {
            self.m
                .board(GLASS, a, inner.x + 0.008, inner.y + 0.008, 0.004);
            // Bars in the panes.
            let (n, m) = (
                (inner.x / 0.2).round() as usize,
                (inner.y / 0.26).round() as usize,
            );
            let bar = 0.012;
            for k in 1..n {
                self.m.board(
                    MAIN,
                    a.go(inner.x * (k as f64 / n as f64 - 0.5), 0.0, 0.0),
                    bar,
                    inner.y,
                    t * 0.7,
                );
            }
            for k in 1..m {
                self.m.board(
                    MAIN,
                    a.go(0.0, inner.y * (k as f64 / m as f64 - 0.5), 0.0),
                    inner.x,
                    bar,
                    t * 0.66,
                );
            }
        } else if d.y > 0.95 {
            // A tall door has a lock rail.
            let y = -d.y * 0.06;
            self.m.board(MAIN, a.go(0.0, y, 0.0), inner.x, rail, t);
            for (lo, hi) in [
                (-inner.y / 2.0, y - rail / 2.0),
                (y + rail / 2.0, inner.y / 2.0),
            ] {
                self.panel(
                    a.go(0.0, (lo + hi) / 2.0, 0.0),
                    DVec2::new(inner.x, hi - lo),
                    t,
                );
            }
        } else {
            self.panel(a, inner, t);
        }
    }

    /// A panel let into a frame, its field raised where the make is fine.
    fn panel(&mut self, a: At, d: DVec2, t: f64) {
        let b = a.go(0.0, 0.0, -t * 0.3);
        self.m.board(MAIN, b, d.x + 0.004, d.y + 0.004, t * 0.36);
        if self.make() == Make::Classic && d.min_element() > 0.09 {
            let half = d / 2.0;
            let ring = |by: f64, z: f64| -> Vec<DVec3> {
                rounded(half - DVec2::splat(by), 0.0, 1)
                    .into_iter()
                    .map(|p| DVec3::new(p.x, p.y, z))
                    .collect()
            };
            let rings = [
                ring(0.012, 0.0),
                ring(0.03, t * 0.42),
                ring(0.034, t * 0.42),
            ];
            self.m.fine(|m| {
                let grain = super::maker::Grain::Axis(DVec3::Y);
                m.skin(MAIN, b, &rings, &[], [false, true], grain);
            });
        }
    }

    /// A pull on a face looking along `a`'s z.
    fn handle(&mut self, a: At, drawer: bool) {
        let h = a.pitch(FRAC_PI_2);
        match self.make() {
            Make::Rustic | Make::Industrial => {
                // A ring of bar, or a bent strap.
                let (w, o) = (0.05, 0.028);
                let along = |x: f64, z: f64| {
                    if drawer {
                        DVec3::new(x, 0.0, z)
                    } else {
                        DVec3::new(0.0, x, z)
                    }
                };
                let path = curve(
                    &[
                        along(-w, 0.0),
                        along(-w * 0.9, o),
                        along(w * 0.9, o),
                        along(w, 0.0),
                    ],
                    3,
                );
                self.m.rod(METAL, a, &path, 0.0045);
            }
            Make::Country => {
                self.m.turned(
                    MAIN,
                    h,
                    &[
                        (0.009, 0.0),
                        (0.008, 0.008),
                        (0.017, 0.016),
                        (0.018, 0.022),
                        (0.011, 0.028),
                        (0.0, 0.029),
                    ],
                );
            }
            Make::Classic => {
                self.m.turned(
                    METAL,
                    h,
                    &[
                        (0.017, 0.0),
                        (0.017, 0.002),
                        (0.006, 0.004),
                        (0.006, 0.01),
                        (0.012, 0.017),
                        (0.011, 0.023),
                        (0.0, 0.026),
                    ],
                );
                if drawer {
                    let path = curve(
                        &[
                            DVec3::new(-0.035, 0.002, 0.012),
                            DVec3::new(-0.03, -0.022, 0.016),
                            DVec3::new(0.03, -0.022, 0.016),
                            DVec3::new(0.035, 0.002, 0.012),
                        ],
                        4,
                    );
                    self.m.rod(METAL, a, &path, 0.0028);
                }
            }
            Make::Modern => {
                let l = 0.12;
                if drawer {
                    self.m.board(METAL, a.go(0.0, 0.0, 0.02), l, 0.008, 0.008);
                } else {
                    self.m.board(METAL, a.go(0.0, 0.0, 0.02), 0.008, l, 0.008);
                }
                for s in [-1.0, 1.0] {
                    let p = if drawer {
                        (s * l * 0.4, 0.0)
                    } else {
                        (0.0, s * l * 0.4)
                    };
                    self.m
                        .board(METAL, a.go(p.0, p.1, 0.009), 0.007, 0.007, 0.018);
                }
            }
        }
    }

    /// An iron strap `long` from a hinge (the sign its way), nailed on.
    pub(super) fn strap(&mut self, a: At, long: f64) {
        let l = long.abs().min(0.4);
        let s = long.signum();
        self.m.beam(
            METAL,
            a,
            DVec3::new(0.0, 0.0, 0.0015),
            DVec3::new(s * l, 0.0, 0.0015),
            DVec2::new(0.003, 0.028).yx(),
            DVec2::new(0.003, 0.014).yx(),
        );
        for k in [0.12, 0.5, 0.86] {
            self.m
                .nail(METAL, a.go(s * l * k, 0.0, 0.003).pitch(FRAC_PI_2), 0.0045);
        }
        self.m.pole(
            METAL,
            a,
            DVec3::new(0.0, -0.018, 0.0),
            DVec3::new(0.0, 0.018, 0.0),
            0.006,
            0.006,
        );
    }

    /// Fills a shelf's room as full as asked.
    pub(super) fn stock(&mut self, a: At, room: DVec3) {
        if self.d.filled <= 0.0 || room.y < 0.06 || room.x < 0.08 {
            return;
        }
        let of = match self.d.goods {
            Goods::Mixed => {
                self.m
                    .pick(&[Goods::Books, Goods::Jars, Goods::Crockery, Goods::Boxes])
            }
            g => g,
        };
        let mut x = -room.x / 2.0 + 0.012;
        let end = room.x / 2.0 - 0.012;
        while x < end {
            let bare = !self.m.chance(self.d.filled);
            let took = match of {
                Goods::Books => self.books(a, room, x, end, bare),
                Goods::Crockery => self.crockery(a, room, x, end, bare),
                Goods::Boxes => {
                    let w = self.m.range(0.14, 0.3).min(room.x * 0.8);
                    if x + w <= end && !bare {
                        let h = self.m.range(0.09, 0.2).min(room.y * 0.86);
                        let d = self.m.range(0.7, 0.92) * room.z;
                        self.m.tint = self.dye(0.7);
                        let turn = self.m.stray(0.06);
                        self.m
                            .board(GOODS, a.go(x + w / 2.0, h / 2.0, 0.0).yaw(turn), w, h, d);
                        self.m.board(
                            GOODS,
                            a.go(x + w / 2.0, h + 0.004, 0.0).yaw(turn),
                            w + 0.008,
                            0.012,
                            d + 0.008,
                        );
                    }
                    w + 0.02
                }
                _ => {
                    let r = self.m.range(0.032, 0.062).min(room.z * 0.42);
                    let h = (if of == Goods::Bottles {
                        r * 6.0
                    } else {
                        r * self.m.range(2.1, 3.4)
                    })
                    .min(room.y * 0.85);
                    if x + 2.0 * r <= end && !bare {
                        self.m.tint = self.dye(0.9);
                        let z = self.m.stray((room.z / 2.0 - r) * 0.4);
                        let b = a.go(x + r, 0.0, z);
                        if of == Goods::Bottles {
                            let r = r * 0.8;
                            self.m.turned(
                                GOODS,
                                b,
                                &[
                                    (r * 0.9, 0.0),
                                    (r, 0.006),
                                    (r, h * 0.6),
                                    (r * 0.42, h * 0.76),
                                    (r * 0.36, h * 0.95),
                                    (r * 0.45, h * 0.955),
                                    (r * 0.45, h),
                                ],
                            );
                        } else if of == Goods::Produce {
                            for _ in 0..3 {
                                let q = b.go(self.m.stray(r * 0.4), r * 0.7, self.m.stray(r));
                                self.m.turned(
                                    GOODS,
                                    q,
                                    &[
                                        (0.0, -r * 0.6),
                                        (r * 0.5, -r * 0.45),
                                        (r * 0.7, 0.0),
                                        (r * 0.5, r * 0.45),
                                        (0.0, r * 0.55),
                                    ],
                                );
                            }
                        } else {
                            self.m.turned(
                                GOODS,
                                b,
                                &[
                                    (r * 0.72, 0.0),
                                    (r * 0.95, h * 0.12),
                                    (r, h * 0.5),
                                    (r * 0.8, h * 0.78),
                                    (r * 0.66, h * 0.82),
                                    (r * 0.72, h * 0.84),
                                ],
                            );
                            self.m.tint = DVec3::new(0.3, 0.22, 0.13);
                            self.m.turned(
                                GOODS,
                                b.go(0.0, h * 0.84, 0.0),
                                &[
                                    (r * 0.74, 0.0),
                                    (r * 0.76, h * 0.1),
                                    (r * 0.5, h * 0.16),
                                    (0.0, h * 0.16),
                                ],
                            );
                        }
                    }
                    2.0 * r + self.m.range(0.006, 0.03)
                }
            };
            x += took;
        }
        self.m.tint = DVec3::ONE;
    }

    /// A colour for one thing among many, `k` as strong.
    pub(super) fn dye(&mut self, k: f64) -> DVec3 {
        let c = self.m.pick(&[
            DVec3::new(0.34, 0.09, 0.06),
            DVec3::new(0.10, 0.18, 0.27),
            DVec3::new(0.12, 0.22, 0.13),
            DVec3::new(0.42, 0.30, 0.13),
            DVec3::new(0.24, 0.13, 0.07),
            DVec3::new(0.55, 0.49, 0.37),
            DVec3::new(0.11, 0.09, 0.09),
            DVec3::new(0.33, 0.2, 0.09),
        ]);
        let v = self.m.range(0.75, 1.2) * k;
        c * v
    }

    fn books(&mut self, a: At, room: DVec3, x: f64, end: f64, bare: bool) -> f64 {
        if bare {
            return self.m.range(0.03, 0.12);
        }
        // A run of one height, now and then a pile lying down.
        let deep = (room.z * 0.86).min(0.24);
        if room.y > 0.14 && self.m.chance(0.12) && x + 0.2 < end {
            let mut y = 0.0;
            for _ in 0..3 {
                let t = self.m.range(0.02, 0.045);
                if y + t > room.y * 0.8 {
                    break;
                }
                self.m.tint = self.dye(1.0);
                let turn = self.m.stray(0.12);
                self.m.board(
                    GOODS,
                    a.go(x + 0.095, y + t / 2.0, 0.0).yaw(turn),
                    0.17,
                    t,
                    deep * 0.92,
                );
                y += t + 0.001;
            }
            return 0.2;
        }
        let tall = self.m.range(0.62, 0.88) * room.y.min(0.36);
        let mut at = x;
        for _ in 0..(3.0 + self.m.unit() * 6.0) as usize {
            let t = self.m.range(0.014, 0.042);
            if at + t > end {
                break;
            }
            let h = tall * self.m.range(0.86, 1.04).min(room.y / tall);
            let d = deep * self.m.range(0.78, 1.0);
            self.m.tint = self.dye(1.0);
            let b = a.go(at + t / 2.0, h / 2.0, (deep - d) * 0.5);
            // Its cover, and the pages a little in from it.
            self.m.board(GOODS, b, t, h, d);
            self.m.tint = DVec3::new(0.7, 0.62, 0.47);
            self.m
                .board(GOODS, b.go(0.0, 0.0011, -0.0011), t * 0.72, h, d);
            at += t + 0.0008;
        }
        (at - x).max(0.02)
    }

    fn crockery(&mut self, a: At, room: DVec3, x: f64, end: f64, bare: bool) -> f64 {
        let r = self.m.range(0.055, 0.12).min(room.z * 0.46);
        if x + 2.0 * r <= end && !bare {
            self.m.tint = if self.m.chance(0.6) {
                DVec3::new(0.72, 0.69, 0.61)
            } else {
                self.dye(1.3)
            };
            let b = a.go(x + r, 0.0, 0.0);
            if r > 0.085 {
                let n = 2 + (self.m.unit() * 6.0) as usize;
                for k in 0..n {
                    let y = k as f64 * 0.009;
                    if y + 0.03 > room.y {
                        break;
                    }
                    self.m.hollow(
                        GOODS,
                        b.go(0.0, y, 0.0),
                        &[(r * 0.55, 0.0), (r * 0.62, 0.006), (r, 0.02)],
                        0.004,
                        0.004,
                    );
                }
            } else {
                let h = (r * 1.7).min(room.y * 0.8);
                self.m.hollow(
                    GOODS,
                    b,
                    &[(r * 0.7, 0.0), (r * 0.9, h * 0.25), (r, h)],
                    0.004,
                    0.006,
                );
            }
        }
        2.0 * r + self.m.range(0.01, 0.04)
    }
}

pub(super) fn case(w: &mut Work<'_>) {
    let (make, kind) = (w.make(), w.d.kind);
    let shelf = kind == Kind::Shelf;
    let counter = kind == Kind::Counter;
    if make == Make::Modern && !shelf && w.d.variation > 0.0 && w.m.chance(0.4) {
        w.finish(MAIN, super::stuff::Stuff::Painted);
    }
    let a = w.origin();
    let size = w.size;
    let t = 0.021 * w.stout;
    let bays = if w.d.bays.is_empty() {
        w.own_bays()
    } else {
        w.d.bays.clone()
    };
    let over = w.d.top.overhang.unwrap_or(match (kind, make) {
        (Kind::Shelf, Make::Classic) => 0.025,
        (Kind::Shelf, _) | (_, Make::Modern) => 0.0,
        (Kind::Counter, _) => 0.045,
        _ => 0.018,
    });
    let top = w.thick(if counter { 0.04 } else { 0.024 });
    let body = DVec3::new(size.x - 2.0 * over, size.y - top, size.z - over);
    let b = a.go(0.0, 0.0, -over / 2.0);
    // What it stands on: feet, a plinth, or its own sides.
    let foot = match (kind, make) {
        (Kind::Shelf, _) => 0.05_f64,
        (Kind::Counter, _) => 0.08,
        (_, Make::Modern) => 0.14,
        (_, Make::Rustic) => 0.07,
        _ => 0.1,
    }
    .min(size.y * 0.25);
    let framed = shelf && make == Make::Industrial;
    if framed {
        // Iron uprights and rungs, boards on them.
        let half = DVec2::new(body.x, body.z) / 2.0;
        let r = DVec2::splat(0.026);
        for p in super::corners(half - DVec2::splat(0.013)) {
            w.m.beam(
                METAL,
                b,
                DVec3::new(p.x, 0.0, p.y),
                DVec3::new(p.x, size.y, p.y),
                r,
                r,
            );
        }
        let n = bays[0]
            .cells
            .iter()
            .map(|c| c.shelves + 1)
            .sum::<u32>()
            .max(1);
        for k in 0..=n {
            let y = 0.12 + (size.y - 0.14) * k as f64 / n as f64;
            for s in [-1.0, 1.0] {
                let x = s * (half.x - 0.013);
                w.m.beam(
                    METAL,
                    b,
                    DVec3::new(x, y - 0.02, -half.y),
                    DVec3::new(x, y - 0.02, half.y),
                    r * 0.7,
                    r * 0.7,
                );
            }
            w.m.board(MAIN, b.go(0.0, y, 0.0), body.x, 0.028, body.z);
            if k < n {
                let room = DVec3::new(body.x - 0.06, (size.y - 0.14) / n as f64 - 0.03, body.z);
                w.m.spot("shelf", Use::Put, b.go(0.0, y + 0.014, 0.0), room);
                w.stock(b.go(0.0, y + 0.014, 0.0), room);
            }
        }
        for s in [-1.0, 1.0] {
            let z = -half.y + 0.006;
            w.m.rod(
                METAL,
                b,
                &[
                    DVec3::new(-s * half.x, 0.15, z),
                    DVec3::new(s * half.x, size.y - 0.05, z),
                ],
                0.004,
            );
        }
        w.m.solid(a.go(0.0, size.y / 2.0, 0.0), size.x, size.y, size.z);
        w.front = 0.5;
        return;
    }
    let legged = !shelf && !counter && foot > 0.08;
    if legged {
        let half = DVec2::new(body.x, body.z) / 2.0;
        let shape = match make {
            Make::Modern => w.leg_shape(&[LegShape::Splayed, LegShape::Taper, LegShape::Sled]),
            Make::Classic => w.leg_shape(&[LegShape::Turned, LegShape::Taper]),
            _ => w.leg_shape(&[LegShape::Square, LegShape::Turned, LegShape::Taper]),
        };
        let solids = w.m.solids.len();
        w.legs(
            b,
            MAIN,
            shape,
            &Frame {
                half,
                top: foot,
                leg: 0.05,
                rails: false,
            },
        );
        w.m.solids.truncate(solids);
    } else {
        let deep = body.z - 0.05;
        w.m.board(
            MAIN,
            b.go(0.0, foot / 2.0, body.z / 2.0 - 0.04),
            body.x - 2.0 * t,
            foot,
            t,
        );
        w.m.board(
            MAIN,
            b.go(0.0, foot / 2.0, body.z / 2.0 - 0.02 - deep),
            body.x - 2.0 * t,
            foot,
            t,
        );
    }
    let rise = body.y - foot;
    for s in [-1.0, 1.0] {
        // The sides of a shelf reach the floor.
        let (lo, x) = (if legged { foot } else { 0.0 }, s * (body.x - t) / 2.0);
        if make == Make::Classic && !shelf {
            let side = b.go(x, (lo + body.y) / 2.0, 0.0).yaw(s * FRAC_PI_2);
            w.front(side, DVec2::new(body.z, body.y - lo), t, false);
        } else {
            w.m.board(
                MAIN,
                b.go(x, (lo + body.y) / 2.0, 0.0),
                t,
                body.y - lo,
                body.z,
            );
        }
    }
    let inner = DVec3::new(body.x - 2.0 * t, rise - t, body.z - 0.012);
    let shelf_at = if counter { b.yaw(PI) } else { b };
    w.m.board(MAIN, b.go(0.0, foot + t / 2.0, 0.0), inner.x, t, body.z);
    // The back: boards, let in from the edge; a counter's faces the room.
    let back = shelf_at.go(0.0, foot + rise / 2.0, -body.z / 2.0 + 0.009);
    if counter {
        let n = (inner.x / 0.62).round().max(1.0);
        for k in 0..n as usize {
            let d = DVec2::new(inner.x / n, rise);
            w.front(
                back.yaw(PI)
                    .go(inner.x * ((k as f64 + 0.5) / n - 0.5), 0.0, 0.0),
                d,
                t,
                false,
            );
        }
    } else if !(shelf && w.d.back.shape == Some(super::BackShape::None)) {
        let n = if make == Make::Modern {
            1.0
        } else {
            (inner.x / 0.16).round().max(1.0)
        };
        for k in 0..n as usize {
            w.m.board(
                MAIN,
                back.go(inner.x * ((k as f64 + 0.5) / n - 0.5), 0.0, 0.0),
                inner.x / n - 0.001,
                rise,
                0.01,
            );
        }
    }
    let leaves = w.m.solids.len();
    w.bays(shelf_at.go(0.0, foot + t, 0.0), inner, &bays, false);
    // The top, and a moulding under it where the make has one.
    let half = DVec2::new(size.x, size.z) / 2.0;
    let own = w.d.finishes.iter().any(|f| f.slot == TRIM);
    if own {
        let wood = w.finishes[0].stuff;
        w.finish(TRIM, wood);
    }
    let boards = if counter { w.boards(size.z) } else { 1 };
    w.m.slab(
        if own { TRIM } else { MAIN },
        a.go(0.0, body.y, 0.0),
        &rounded(half, 0.004, 1),
        top,
        boards,
    );
    if over > 0.0 && matches!(make, Make::Classic | Make::Country) {
        let m = DVec3::new(body.x + over, 0.02, body.z + over / 2.0);
        w.m.board(MAIN, b.go(0.0, body.y - 0.011, over / 4.0), m.x, m.y, m.z);
        if kind == Kind::Wardrobe || shelf {
            let y = foot + 0.02;
            w.m.board(
                MAIN,
                b.go(0.0, y / 2.0, body.z / 2.0 + 0.004),
                body.x + 0.016,
                y,
                0.016,
            );
        }
    }
    let on = w.m.on;
    w.m.on = None;
    w.m.shell(a.go(0.0, size.y / 2.0, 0.0), size, leaves);
    w.m.on = on;
    w.m.spot(
        "top",
        Use::Put,
        a.go(0.0, size.y, 0.0),
        DVec3::new(size.x, 0.4, size.z),
    );
    if counter {
        w.m.spot(
            "keeper",
            Use::Stand,
            a.go(0.0, 0.0, -size.z / 2.0 - 0.4),
            DVec3::new(0.7, 1.8, 0.7),
        );
        let n = ((size.x - 0.1) / 0.65).floor().max(1.0);
        for k in 0..n as usize {
            let x = size.x * ((k as f64 + 0.5) / n - 0.5);
            w.m.spot(
                "place",
                Use::Stand,
                a.go(x, 0.0, size.z / 2.0 + 0.3).yaw(PI),
                DVec3::new(0.6, 1.8, 0.6),
            );
        }
    }
    w.front = if shelf || counter { 0.5 } else { 0.7 };
}

/// A chest whose lid lifts on the hinges behind.
pub(super) fn chest(w: &mut Work<'_>) {
    let make = w.make();
    let a = w.origin();
    let size = w.size;
    let t = 0.022 * w.stout;
    let round = matches!(make, Make::Rustic | Make::Country) && w.choose(&[true, false]);
    let lid = if round { size.y * 0.32 } else { 0.03 * w.stout };
    let foot = if make == Make::Rustic { 0.0 } else { 0.05 };
    let body = size.y - lid;
    let half = DVec2::new(size.x, size.z) / 2.0;
    let rows = ((body - foot) / 0.15).round().max(1.0);
    let tall = (body - foot) / rows;
    let framed = make == Make::Classic;
    for s in [-1.0, 1.0] {
        if framed {
            let y = foot + (body - foot) / 2.0;
            w.front(
                a.go(0.0, y, s * (half.y - t / 2.0))
                    .yaw(if s > 0.0 { 0.0 } else { PI }),
                DVec2::new(size.x, body - foot),
                t,
                false,
            );
            w.front(
                a.go(s * (half.x - t / 2.0), y, 0.0).yaw(s * FRAC_PI_2),
                DVec2::new(size.z - 2.0 * t, body - foot),
                t,
                false,
            );
            continue;
        }
        for k in 0..rows as usize {
            let y = foot + tall * (k as f64 + 0.5);
            w.m.board(
                MAIN,
                a.go(0.0, y, s * (half.y - t / 2.0)),
                size.x,
                tall - 0.001,
                t,
            );
            w.m.board(
                MAIN,
                a.go(s * (half.x - t / 2.0), y, 0.0),
                t,
                tall - 0.001,
                size.z - 2.0 * t,
            );
        }
    }
    w.m.board(
        MAIN,
        a.go(0.0, foot + t / 2.0, 0.0),
        size.x - 2.0 * t,
        t,
        size.z - 2.0 * t,
    );
    if foot > 0.0 {
        w.m.board(
            MAIN,
            a.go(0.0, foot / 2.0 + 0.012, 0.0),
            size.x + 0.02,
            foot + 0.024,
            size.z + 0.02,
        );
    }
    let inside = DVec3::new(size.x - 2.0 * t, body - foot - t, size.z - 2.0 * t);
    w.m.spot("inside", Use::Put, a.go(0.0, foot + t, 0.0), inside);
    if w.d.filled > 0.0 {
        let filled = DVec3::new(inside.x, inside.y * 0.9, inside.z);
        w.stock(a.go(0.0, foot + t, 0.0), filled);
    }
    let bands: &[f64] = if size.x > 0.8 {
        &[-0.36, 0.0, 0.36]
    } else {
        &[-0.3, 0.3]
    };
    let iron = make != Make::Modern && !framed;
    if iron {
        for &x in bands {
            w.m.board(
                METAL,
                a.go(x * size.x, foot + (body - foot) / 2.0, half.y + 0.0015),
                0.032,
                body - foot,
                0.003,
            );
            for k in 0..3 {
                w.m.nail(
                    METAL,
                    a.go(
                        x * size.x,
                        foot + (body - foot) * (0.15 + 0.35 * k as f64),
                        half.y + 0.003,
                    )
                    .pitch(FRAC_PI_2),
                    0.006,
                );
            }
        }
    }
    w.m.moving(
        "lid",
        false,
        DVec3::new(0.0, body, -half.y),
        -DVec3::X,
        1.75,
    );
    if round {
        // Staves over an arch.
        let n = 7;
        let arc = |k: f64, r: f64| {
            let (s, c) = sin_cos(PI * k);
            DVec3::new(0.0, body + s * (lid - r), -c * (half.y - r))
        };
        for k in 0..n {
            let (p, q) = (k as f64 / n as f64, (k + 1) as f64 / n as f64);
            let quad = [arc(p, 0.0), arc(q, 0.0), arc(q, t), arc(p, t)];
            let ring = |x: f64| {
                quad.iter()
                    .rev()
                    .map(|p| *p + DVec3::X * x)
                    .collect::<Vec<_>>()
            };
            let rings = [ring(-half.x), ring(half.x)];
            w.m.skin(
                MAIN,
                a,
                &rings,
                &[],
                [true; 2],
                super::maker::Grain::Axis(DVec3::X),
            );
        }
        for s in [-1.0, 1.0] {
            let ring = |x: f64| -> Vec<DVec3> {
                (0..=n)
                    .map(|k| arc(k as f64 / n as f64, t * 0.5) + DVec3::X * x)
                    .rev()
                    .collect()
            };
            let x = s * (half.x - t * 0.6);
            w.m.skin(
                MAIN,
                a,
                &[ring(x - t / 2.0), ring(x + t / 2.0)],
                &[],
                [true; 2],
                super::maker::Grain::Axis(DVec3::Z),
            );
        }
        for &x in bands {
            let path: Vec<DVec3> = (0..=14)
                .map(|k| arc(k as f64 / 14.0, -0.0015) + DVec3::X * (x * size.x))
                .collect();
            w.m.swept(
                METAL,
                a,
                &path,
                &rounded(DVec2::new(0.0016, 0.016).yx(), 0.0, 1),
                DVec3::Y,
                false,
                &|_| 1.0,
            );
        }
        w.m.solid(
            a.go(0.0, body + lid * 0.42, 0.0),
            size.x,
            lid * 0.84,
            size.z,
        );
    } else {
        let boards = w.boards(size.z);
        w.m.slab(
            MAIN,
            a.go(0.0, body, 0.0),
            &rounded(
                half + DVec2::splat(if foot > 0.0 { 0.01 } else { 0.0 }),
                0.003,
                1,
            ),
            lid,
            boards,
        );
        if iron {
            for &x in bands {
                w.m.board(
                    METAL,
                    a.go(x * size.x, size.y + 0.0015, 0.0),
                    0.032,
                    0.003,
                    size.z,
                );
            }
        }
        w.m.solid(a.go(0.0, body + lid / 2.0, 0.0), size.x, lid, size.z);
    }
    let lock = a.go(0.0, body, half.y);
    w.m.board(METAL, lock.go(0.0, 0.0, 0.004), 0.045, 0.09, 0.006);
    w.m.spot(
        "lid",
        Use::Hold,
        lock.go(0.0, 0.0, 0.03).yaw(PI),
        DVec3::splat(0.1),
    );
    w.m.on = None;
    for s in [-1.0, 1.0] {
        let b = a
            .go(s * half.x, foot + (body - foot) * 0.68, 0.0)
            .yaw(s * FRAC_PI_2);
        let path = curve(
            &[
                DVec3::new(-0.06, 0.0, 0.004),
                DVec3::new(-0.055, -0.02, 0.03),
                DVec3::new(0.055, -0.02, 0.03),
                DVec3::new(0.06, 0.0, 0.004),
            ],
            3,
        );
        w.m.rod(METAL, b, &path, 0.006);
        w.m.spot(
            "grip",
            Use::Hold,
            b.go(0.0, -0.02, 0.03).yaw(PI),
            DVec3::new(0.11, 0.03, 0.03),
        );
    }
    w.m.solid(a.go(0.0, body / 2.0, 0.0), size.x, body, size.z);
    w.m.spot(
        "seat",
        Use::Sit,
        a.go(0.0, size.y, half.y * 0.2),
        DVec3::new(size.x, 0.9, size.z),
    );
    w.front = 0.6;
}
