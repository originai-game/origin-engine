//! Guns: what fires along +z. A gun is laid out from its breech, its bore on
//! y = 0 and its muzzle ahead, as its action asks for: where the hand goes,
//! what feeds it and what moves. A cannon stands on a carriage. Each is
//! stood on its place by [`Work::fit`].

use super::maker::{At, at, curve, rounded};
use super::stuff::{GLASS, MAIN, METAL, Slot, Stuff, TRIM, rgb};
use super::{Action, Kind, Make, Shape, Sight, Use, Work};
use glam::{DVec2, DVec3};
use og_core::math::double::{FRAC_PI_2, PI, TAU, pow, sin_cos};

const O: DVec3 = DVec3::ZERO;

fn p(z: f64, y: f64) -> DVec2 {
    DVec2::new(z, y)
}

/// The middle of all.
fn a() -> At {
    at(0.0, 0.0, 0.0)
}

impl Work<'_> {
    /// A bored tube from `from` to `to` along z, `y` off the bore.
    fn tube(
        &mut self,
        slot: Slot,
        [x, y]: [f64; 2],
        [from, to]: [f64; 2],
        [r, end]: [f64; 2],
        bore: f64,
    ) {
        let l = to - from;
        let deep = (bore * 5.0).min(l * 0.5);
        self.m.turned(
            slot,
            at(x, y, from).pitch(FRAC_PI_2),
            &[
                (r, 0.0),
                (end, l - 0.001),
                (end * 0.94, l),
                (bore, l),
                (bore, l - deep),
                (0.0, l - deep),
            ],
        );
    }

    fn block(&mut self, slot: Slot, y: [f64; 2], z: [f64; 2], wide: f64) {
        self.m.board(
            slot,
            at(0.0, (y[0] + y[1]) / 2.0, (z[0] + z[1]) / 2.0),
            wide,
            y[1] - y[0],
            z[1] - z[0],
        );
    }

    /// The bow under the trigger, and the trigger that turns in it.
    fn trigger(&mut self, slot: Slot, z: f64, y: f64, bow: bool) {
        if bow {
            let path = curve(
                &[
                    DVec3::new(0.0, y, z + 0.035),
                    DVec3::new(0.0, y - 0.022, z + 0.026),
                    DVec3::new(0.0, y - 0.029, z),
                    DVec3::new(0.0, y - 0.024, z - 0.022),
                    DVec3::new(0.0, y, z - 0.03),
                ],
                self.m.smooth(),
            );
            let strip = rounded(DVec2::new(0.0045, 0.0014), 0.0, 1);
            self.m
                .swept(slot, a(), &path, &strip, DVec3::Y, false, &|_| 1.0);
        }
        self.m
            .moving("trigger", false, DVec3::new(0.0, y, z), DVec3::X, 0.3);
        let blade = curve(
            &[
                DVec3::new(0.0, y + 0.002, z),
                DVec3::new(0.0, y - 0.01, z + 0.001),
                DVec3::new(0.0, y - 0.021, z + 0.006),
            ],
            2,
        );
        self.m.rod(METAL, a(), &blade, 0.0026);
        self.m.on = None;
    }

    fn hammer(&mut self, z: f64, y: f64, tall: f64) {
        self.m
            .moving("hammer", false, DVec3::new(0.0, y, z), -DVec3::X, 0.9);
        let spur = [
            p(z - 0.006, y),
            p(z + 0.007, y),
            p(z + 0.004, y + tall * 0.7),
            p(z - 0.012, y + tall),
            p(z - 0.016, y + tall * 0.86),
            p(z - 0.004, y + tall * 0.6),
        ];
        self.m.cut(METAL, a(), &spur, 0.007);
        self.m.on = None;
    }

    /// Where the hands go, what it gives and where it is looked along.
    fn handled(
        &mut self,
        grip: [f64; 2],
        lean: f64,
        fore: Option<[f64; 2]>,
        muzzle: DVec3,
        sight: DVec3,
    ) {
        let size = DVec3::new(0.035, 0.1, 0.045);
        self.m.spot(
            "grip",
            Use::Hold,
            at(0.0, grip[1], grip[0]).pitch(lean),
            size,
        );
        if let Some([z, y]) = fore {
            self.m.spot(
                "fore",
                Use::Hold,
                at(0.0, y, z),
                DVec3::new(0.05, 0.045, 0.12),
            );
        }
        self.m.spot(
            "muzzle",
            Use::Emit,
            at(muzzle.x, muzzle.y, muzzle.z),
            DVec3::splat(0.02),
        );
        self.m.spot(
            "sight",
            Use::Mount,
            at(sight.x, sight.y, sight.z),
            DVec3::splat(0.03),
        );
    }

    /// Something to aim by over the top at `y`, from `z` to `on`.
    fn sights(&mut self, own: Sight, y: f64, z: f64, on: f64) -> DVec3 {
        let kind = self.d.weapon.sight.unwrap_or(own);
        let bead = |w: &mut Self| w.block(METAL, [y - 0.009, y + 0.007], [on - 0.008, on], 0.003);
        match kind {
            Sight::None => return DVec3::new(0.0, y + 0.004, z),
            Sight::Iron => {
                bead(self);
                for x in [-1.0, 1.0] {
                    self.m
                        .board(METAL, at(x * 0.0045, y + 0.004, z), 0.005, 0.008, 0.007);
                }
                return DVec3::new(0.0, y + 0.007, z);
            }
            Sight::Dot => {
                self.block(METAL, [y, y + 0.012], [z - 0.02, z + 0.022], 0.024);
                let eye = y + 0.029;
                let window = rounded(DVec2::new(0.017, 0.016), 0.005, 2);
                let ring: Vec<DVec3> = window
                    .iter()
                    .map(|q| DVec3::new(q.x, eye + q.y, z))
                    .collect();
                let bar = rounded(DVec2::new(0.0022, 0.013), 0.0, 1);
                self.m
                    .swept(METAL, a(), &ring, &bar, DVec3::Z, true, &|_| 1.0);
                self.glaze();
                self.m
                    .board(GLASS, at(0.0, eye, z + 0.004), 0.03, 0.028, 0.0015);
                return DVec3::new(0.0, eye, z);
            }
            Sight::Scope => {}
        }
        let (eye, l) = (y + 0.032, 0.26_f64.min((on - z).abs() + 0.12));
        let from = z - 0.05;
        let r = 0.0135;
        let tube = [
            (0.017, 0.0),
            (0.0195, 0.003),
            (0.0195, l * 0.16),
            (r, l * 0.24),
            (r, l * 0.68),
            (0.0235, l * 0.82),
            (0.0235, l),
            (0.021, l),
            (0.021, l - 0.012),
        ];
        let along = at(0.0, eye, from).pitch(FRAC_PI_2);
        self.m
            .lathe(METAL, along, &tube, self.m.round(r).max(10), [false; 2]);
        self.glaze();
        for (r, y) in [(0.0208, l - 0.01), (0.0165, 0.003)] {
            let back = y < 0.1;
            let lens = [(r, y), (0.0, y + if back { -0.001 } else { 0.001 })];
            if back {
                self.m.lathe(
                    GLASS,
                    along.pitch(PI).go(0.0, -2.0 * y, 0.0),
                    &lens,
                    12,
                    [false; 2],
                );
            } else {
                self.m.lathe(GLASS, along, &lens, 12, [false; 2]);
            }
        }
        for k in [0.32, 0.6] {
            self.block(
                METAL,
                [y - 0.002, eye - r * 0.5],
                [from + l * k - 0.008, from + l * k + 0.008],
                0.014,
            );
            self.m
                .band(METAL, along.go(0.0, l * k, 0.0), r, 0.016, 0.003, 0.0, 0);
        }
        self.m.fine(|m| {
            let knob = [(0.009, 0.0), (0.009, 0.012), (0.007, 0.014)];
            m.turned_by(METAL, at(0.0, eye + r * 0.8, from + l * 0.46), &knob, 8);
            m.turned_by(
                METAL,
                at(-r * 0.8, eye, from + l * 0.46).roll(FRAC_PI_2),
                &knob,
                8,
            );
        });
        DVec3::new(0.0, eye, from)
    }

    fn glaze(&mut self) {
        self.coloured(GLASS, Stuff::Tinted, rgb(0.03, 0.05, 0.08));
    }

    /// A flint's lock: its plate, its pan and the cock that falls on it.
    fn lock(&mut self, z: f64, y: f64, side: f64) {
        let plate = [
            p(z - 0.055, y - 0.004),
            p(z - 0.03, y - 0.013),
            p(z + 0.045, y - 0.011),
            p(z + 0.052, y + 0.004),
            p(z - 0.02, y + 0.01),
        ];
        self.m.cut(METAL, at(side, 0.0, 0.0), &plate, 0.005);
        self.block(
            METAL,
            [y + 0.004, y + 0.009],
            [z + 0.012, z + 0.032],
            2.0 * side + 0.02,
        );
        let x = side + 0.006;
        self.m
            .moving("hammer", false, DVec3::new(x, y, z - 0.018), DVec3::X, 0.7);
        let cock = curve(
            &[
                DVec3::new(x, y - 0.002, z - 0.018),
                DVec3::new(x, y + 0.02, z - 0.03),
                DVec3::new(x, y + 0.034, z - 0.018),
                DVec3::new(x, y + 0.036, z - 0.002),
            ],
            3,
        );
        self.m.rod(METAL, a(), &cock, 0.0042);
        self.m
            .board(TRIM, at(x, y + 0.036, z + 0.003), 0.01, 0.007, 0.014);
        self.m.on = None;
        let steel = [
            p(z + 0.024, y + 0.008),
            p(z + 0.032, y + 0.008),
            p(z + 0.024, y + 0.036),
            p(z + 0.018, y + 0.034),
        ];
        self.m.cut(METAL, at(x - 0.001, 0.0, 0.0), &steel, 0.013);
    }
}

pub(super) fn gun(w: &mut Work<'_>) {
    if w.d.kind == Kind::Cannon {
        cannon(w);
        return w.fit();
    }
    let make = w.make();
    // Blued or browned; bright where it is meant to be seen.
    let k = match make {
        Make::Rustic => 0.34,
        Make::Classic => 0.4,
        Make::Country => 0.13,
        _ => 0.085,
    };
    let k = w.about(k, 0.1);
    w.coloured(METAL, Stuff::Steel, rgb(k, k, k * 1.06));
    match make {
        Make::Modern => {
            let shade = w.choose(&[
                rgb(0.02, 0.02, 0.022),
                rgb(0.17, 0.13, 0.08),
                rgb(0.05, 0.06, 0.04),
            ]);
            w.coloured(MAIN, Stuff::Plastic, shade);
        }
        Make::Rustic => {}
        _ => {
            let wood = w.choose(&[Stuff::Walnut, Stuff::Oak, Stuff::Mahogany]);
            w.finish(MAIN, wood);
        }
    }
    w.finish(
        TRIM,
        match make {
            Make::Classic | Make::Country => Stuff::Brass,
            Make::Rustic => Stuff::Iron,
            _ => Stuff::Steel,
        },
    );
    w.m.ease = 0.0018;
    w.m.rough = 0.0;
    let pistol = w.d.kind == Kind::Pistol;
    let of: &[Action] = match (pistol, make) {
        (_, Make::Rustic) => &[Action::Flintlock],
        (true, Make::Country) => &[Action::Revolver],
        (true, Make::Classic) => &[Action::Flintlock, Action::Revolver],
        (true, Make::Industrial) => &[Action::SelfLoading, Action::Revolver],
        (true, Make::Modern) => &[Action::SelfLoading],
        (_, Make::Country) => &[Action::Lever, Action::BreakOpen, Action::Bolt],
        (_, Make::Classic) => &[Action::BreakOpen, Action::Bolt, Action::Flintlock],
        (_, Make::Industrial) => &[Action::Bolt, Action::SelfLoading],
        _ => &[Action::SelfLoading, Action::Pump],
    };
    let drawn = w.choose(of);
    let action = w.d.weapon.action.unwrap_or(drawn);
    if pistol {
        handgun(w, action)
    } else {
        long_gun(w, action)
    }
    w.fit();
}

fn handgun(w: &mut Work<'_>, action: Action) {
    let make = w.make();
    let long = w.size.z;
    let r = 0.0072;
    match action {
        Action::SelfLoading | Action::Bolt | Action::Pump | Action::Lever => {
            // What is behind the breech is a fifth of it.
            let ahead = if w.d.weapon.barrel > 0.0 {
                w.d.weapon.barrel
            } else {
                long * 0.78
            };
            let (back, on) = (-long * 0.22, ahead);
            let wide = 0.026;
            let round = make == Make::Industrial;
            let frame = [
                p(back + 0.012, -0.012),
                p(back - 0.004, -0.02),
                p(back + 0.004, -0.034),
                p(back - 0.012, -0.108),
                p(back + 0.038, -0.112),
                p(back + 0.054, -0.044),
                p(back + 0.066, -0.032),
                p(on * 0.9, -0.03),
                p(on * 0.94, -0.012),
            ];
            let slot = if make == Make::Modern { MAIN } else { METAL };
            w.m.cut(slot, a(), &frame, wide * 0.92);
            if slot == METAL {
                // Its cheeks.
                let cheek = [
                    p(back + 0.007, -0.04),
                    p(back - 0.006, -0.101),
                    p(back + 0.032, -0.104),
                    p(back + 0.044, -0.046),
                ];
                w.m.cut(MAIN, a(), &cheek, wide * 1.24);
            } else {
                w.m.fine(|m| {
                    for i in 0..7 {
                        let t = f64::from(i) / 6.0;
                        let z = back + 0.021 - 0.014 * t;
                        m.board(
                            MAIN,
                            at(0.0, -0.05 - 0.044 * t, z).pitch(0.22),
                            wide,
                            0.0025,
                            0.034,
                        );
                    }
                });
            }
            w.trigger(slot, back + 0.074, -0.03, true);
            w.tube(METAL, [0.0, 0.0], [0.0, on + 0.002], [r, r], 0.0048);
            w.m.moving("slide", true, O, -DVec3::Z, 0.036);
            let h = if round { 0.013 } else { 0.0125 };
            let box_ = [
                DVec2::new(-wide / 2.0, -0.011),
                DVec2::new(wide / 2.0, -0.011),
                DVec2::new(wide / 2.0, h * 0.62),
                DVec2::new(wide * if round { 0.26 } else { 0.36 }, h),
                DVec2::new(-wide * if round { 0.26 } else { 0.36 }, h),
                DVec2::new(-wide / 2.0, h * 0.62),
            ];
            w.m.swept(
                METAL,
                a(),
                &[DVec3::new(0.0, 0.0, back), DVec3::new(0.0, 0.0, on - 0.002)],
                &box_,
                DVec3::Y,
                false,
                &|_| 1.0,
            );
            w.m.fine(|m| {
                for i in 0..6 {
                    let z = back + 0.009 + 0.0045 * f64::from(i);
                    m.board(METAL, at(0.0, 0.0, z), wide + 0.0014, 0.016, 0.002);
                }
                m.tint = DVec3::splat(0.35);
                m.board(
                    METAL,
                    at(wide * 0.36, h * 0.6, on * 0.2),
                    wide * 0.32,
                    0.009,
                    0.034,
                );
                m.tint = DVec3::ONE;
            });
            let sight = w.sights(Sight::Iron, h, back + 0.01, on - 0.008);
            w.m.on = None;
            w.m.moving("magazine", true, O, DVec3::new(0.0, -0.978, -0.209), 0.1);
            w.m.board(
                slot,
                at(0.0, -0.113, back + 0.012).pitch(-0.08),
                wide * 1.02,
                0.007,
                0.052,
            );
            w.m.on = None;
            if make != Make::Modern {
                w.hammer(back + 0.002, -0.012, 0.024);
            }
            w.handled(
                [back + 0.02, -0.07],
                0.21,
                None,
                DVec3::new(0.0, 0.0, on),
                sight,
            );
            w.m.solid(at(0.0, 0.0, (back + on) / 2.0), wide, 0.028, on - back);
            w.m.solid(at(0.0, -0.066, back + 0.02).pitch(0.21), wide, 0.1, 0.052);
        }
        Action::Revolver => {
            let ahead = if w.d.weapon.barrel > 0.0 {
                w.d.weapon.barrel
            } else {
                long * 0.56
            };
            let back = -0.09;
            let count = if w.d.count > 0 {
                w.d.count.clamp(4, 10)
            } else {
                6
            };
            let drum = 0.0205;
            let axis = -drum * 0.62;
            // A frame round the cylinder.
            w.block(METAL, [0.006, 0.0135], [-0.052, 0.014], 0.013);
            let frame = [
                p(0.016, 0.0135),
                p(0.016, axis - drum - 0.002),
                p(-0.002, axis - drum - 0.006),
                p(-0.05, axis - drum - 0.006),
                p(-0.064, -0.05),
                p(-0.076, -0.044),
                p(-0.076, -0.012),
                p(-0.052, 0.0135),
                p(-0.044, 0.0135),
                p(-0.044, axis - drum - 0.0005),
                p(0.003, axis - drum - 0.0005),
                p(0.003, 0.0135),
            ];
            w.m.cut(METAL, a(), &frame, 0.014);
            w.tube(METAL, [0.0, 0.0], [0.014, ahead], [0.0088, 0.0078], 0.005);
            let rod = if make == Make::Classic { 0.35 } else { 0.62 };
            w.tube(
                METAL,
                [0.0, axis],
                [0.014, 0.014 + (ahead - 0.014) * rod],
                [0.0055, 0.005],
                0.002,
            );
            w.m.moving(
                "cylinder",
                false,
                DVec3::new(0.0, axis, 0.0),
                DVec3::Z,
                TAU / f64::from(count),
            );
            let c = at(0.0, axis, -0.043).pitch(FRAC_PI_2);
            // Fluted between its chambers.
            let n = 4 * count as usize;
            let ring = |k: f64, flute: f64, y: f64| -> Vec<DVec3> {
                (0..n)
                    .map(|i| {
                        let (s, q) = sin_cos(TAU * i as f64 / n as f64);
                        let r = drum * k * if i % 4 == 2 { 1.0 - flute } else { 1.0 };
                        DVec3::new(q * r, y, -s * r)
                    })
                    .collect()
            };
            let rings = [
                ring(0.95, 0.0, 0.0),
                ring(1.0, 0.0, 0.002),
                ring(1.0, 0.0, 0.014),
                ring(1.0, 0.15, 0.021),
                ring(0.97, 0.15, 0.044),
            ];
            w.m.skin(METAL, c, &rings, &[], [true; 2], super::maker::Grain::Rings);
            w.m.on = None;
            let butt = curve(
                &[
                    DVec3::new(0.0, -0.022, -0.07),
                    DVec3::new(0.0, -0.05, -0.084),
                    DVec3::new(0.0, -0.085, -0.094),
                    DVec3::new(0.0, -0.118, -0.088),
                ],
                w.m.smooth() + 1,
            );
            w.m.swept(
                MAIN,
                a(),
                &butt,
                &rounded(DVec2::new(0.0155, 0.018), 0.009, 2),
                DVec3::Z,
                false,
                &|t| 0.82 + 0.4 * t * t,
            );
            w.trigger(METAL, -0.036, axis - drum - 0.005, true);
            w.hammer(-0.06, 0.002, 0.03);
            let sight = w.sights(Sight::Iron, 0.0105, -0.046, ahead - 0.004);
            w.handled(
                [back + 0.002, -0.07],
                0.2,
                None,
                DVec3::new(0.0, 0.0, ahead),
                sight,
            );
            w.m.solid(
                at(0.0, -0.007, (ahead - 0.075) / 2.0),
                2.0 * drum,
                0.05,
                ahead + 0.075,
            );
            w.m.solid(
                at(0.0, -0.075, back + 0.004).pitch(0.15),
                0.033,
                0.095,
                0.045,
            );
        }
        Action::Flintlock | Action::BreakOpen => {
            let ahead = if w.d.weapon.barrel > 0.0 {
                w.d.weapon.barrel
            } else {
                long * 0.64
            };
            let two = action == Action::BreakOpen;
            // One piece of wood from under the barrel into the hand.
            let line = curve(
                &[
                    DVec3::new(0.0, -0.012, ahead * 0.86),
                    DVec3::new(0.0, -0.013, ahead * 0.4),
                    DVec3::new(0.0, -0.014, 0.0),
                    DVec3::new(0.0, -0.024, -0.045),
                    DVec3::new(0.0, -0.058, -0.082),
                    DVec3::new(0.0, -0.1, -0.1),
                ],
                w.m.smooth() + 1,
            );
            let wide = if two { 0.018 } else { 0.0135 };
            w.m.swept(
                MAIN,
                a(),
                &line,
                &rounded(DVec2::new(wide, 0.0125), 0.007, 2),
                DVec3::Y,
                false,
                &|t| 0.8 + 0.42 * (1.0 - pow(2.6 * (t - 0.52), 2.0)).max(0.0),
            );
            let cap = [
                (0.0, -0.013),
                (0.018, -0.004),
                (0.019, 0.006),
                (0.011, 0.014),
            ];
            w.m.turned(TRIM, at(0.0, -0.106, -0.1).pitch(0.3), &cap);
            let sides: &[f64] = if two { &[-0.0095, 0.0095] } else { &[0.0] };
            for x in sides {
                w.tube(METAL, [*x, 0.0], [-0.02, ahead], [0.0115, 0.0088], 0.0062);
            }
            if two {
                w.hammer(-0.034, -0.004, 0.026);
            } else {
                w.lock(0.004, -0.006, 0.0165);
                w.m.pole(
                    TRIM,
                    a(),
                    DVec3::new(0.0, -0.026, ahead * 0.3),
                    DVec3::new(0.0, -0.022, ahead * 0.96),
                    0.003,
                    0.0036,
                );
            }
            w.trigger(TRIM, -0.022, -0.026, true);
            let sight = w.sights(Sight::None, 0.0115, -0.015, ahead - 0.01);
            w.handled(
                [-0.084, -0.064],
                0.5,
                None,
                DVec3::new(0.0, 0.0, ahead),
                sight,
            );
            w.m.solid(
                at(0.0, -0.007, (ahead - 0.05) / 2.0),
                2.0 * wide + 0.008,
                0.042,
                ahead + 0.05,
            );
            w.m.solid(at(0.0, -0.07, -0.085).pitch(0.45), 0.036, 0.1, 0.04);
        }
    }
}

fn long_gun(w: &mut Work<'_>, action: Action) {
    let make = w.make();
    let long = w.size.z;
    let given = w.d.size.z > 0.0;
    // From the butt to the breech, then the barrel.
    let auto = action == Action::SelfLoading;
    let pull = (long * 0.52).min(if auto { 0.4 } else { 0.42 });
    let usual = match action {
        Action::Flintlock => 0.95,
        Action::BreakOpen | Action::Pump => 0.68,
        Action::Lever => 0.58,
        Action::Bolt => 0.62,
        _ => 0.46,
    };
    let ahead = if w.d.weapon.barrel > 0.0 {
        w.d.weapon.barrel
    } else if given {
        long - pull
    } else {
        w.about(usual, 0.08)
    };
    let back = -pull;
    let wide = 0.042 * w.stout.sqrt();
    let two = action == Action::BreakOpen;
    // What of the wood lies under the barrel.
    let fore = ahead
        * match action {
            Action::Flintlock => 0.9,
            Action::BreakOpen => 0.34,
            Action::Lever => 0.5,
            Action::Bolt if make == Make::Industrial => 0.82,
            Action::Bolt => 0.5,
            _ => 0.6,
        };
    let drop = w.range_of(0.03, 0.05);
    let muzzle = DVec3::new(0.0, 0.0, ahead);
    if auto {
        return carbine(w, back, ahead, wide);
    }
    let comb = -drop * 0.6;
    let butt = [
        p(back, comb - 0.004),
        p(back + 0.012, comb - 0.125),
        p(back + 0.09, comb - 0.105),
        p(-0.16, -0.072),
        p(-0.13, -0.068),
        p(-0.09, -0.046),
        p(-0.055, -0.04),
    ];
    let over = [
        p(-0.055, -0.008),
        p(-0.1, -0.014),
        p(-0.135, -0.024),
        p(-0.18, comb),
    ];
    let one_piece = matches!(action, Action::Bolt | Action::Flintlock);
    let mut stock = butt.to_vec();
    if one_piece {
        stock.extend([
            p(0.02, -0.044),
            p(0.12, -0.04),
            p(fore, -0.026),
            p(fore + 0.006, -0.008),
            p(0.02, -0.004),
        ]);
    }
    stock.extend(over);
    w.m.cut(MAIN, a(), &stock, wide * 0.94);
    w.m.board(
        if make == Make::Classic { TRIM } else { METAL },
        at(0.0, comb - 0.064, back + 0.002).pitch(-0.1),
        wide * 0.9,
        0.12,
        0.008,
    );
    let bore = if matches!(action, Action::BreakOpen | Action::Pump) {
        0.0092
    } else {
        0.0046
    };
    let r = if bore > 0.008 { 0.0118 } else { 0.0105 };
    let sides: &[f64] = if two { &[-0.0115, 0.0115] } else { &[0.0] };
    if two {
        // The barrels tip about a pin before the action.
        w.m.moving(
            "barrels",
            false,
            DVec3::new(0.0, -0.03, 0.05),
            DVec3::X,
            0.6,
        );
    }
    for x in sides {
        let to = ahead;
        w.tube(METAL, [*x, 0.0], [-0.03, to], [r * 1.3, r * 0.86], bore);
    }
    let mut hand = [ahead.min(0.5) * 0.52, -0.03];
    let mut top = r * 1.2;
    match action {
        Action::Flintlock => {
            w.lock(0.0, -0.012, wide * 0.5);
            for k in [0.35, 0.62, 0.86] {
                w.m.fine(|m| {
                    m.band(
                        TRIM,
                        at(0.0, -0.012, ahead * k).pitch(FRAC_PI_2),
                        0.0235,
                        0.018,
                        0.0015,
                        0.0,
                        0,
                    );
                });
            }
            w.m.pole(
                METAL,
                a(),
                DVec3::new(0.0, -0.032, ahead * 0.3),
                DVec3::new(0.0, -0.024, ahead * 0.97),
                0.0036,
                0.0036,
            );
        }
        Action::Bolt => {
            w.tube(METAL, [0.0, 0.0], [-0.15, 0.03], [0.0152, 0.0152], 0.009);
            w.m.moving("bolt", true, O, -DVec3::Z, 0.085);
            w.tube(
                METAL,
                [0.0, 0.002],
                [-0.185, -0.03],
                [0.0095, 0.0095],
                0.004,
            );
            let knob = [
                DVec3::new(0.0, 0.0, -0.13),
                DVec3::new(-0.028, -0.008, -0.13),
                DVec3::new(-0.052, -0.034, -0.136),
            ];
            w.m.rod(METAL, a(), &knob, 0.0042);
            w.m.turned(
                METAL,
                at(-0.054, -0.036, -0.136),
                &[
                    (0.0, -0.009),
                    (0.0085, -0.002),
                    (0.0085, 0.003),
                    (0.0, 0.009),
                ],
            );
            w.m.on = None;
            w.block(METAL, [-0.062, -0.04], [-0.075, 0.0], wide * 0.6);
            top = 0.0152;
            if make == Make::Industrial {
                for z in [fore * 0.62, fore * 0.96] {
                    w.m.band(
                        METAL,
                        at(0.0, -0.01, z).pitch(FRAC_PI_2),
                        0.0225,
                        0.014,
                        0.002,
                        0.0,
                        0,
                    );
                }
            }
        }
        Action::Lever => {
            let slot = if make == Make::Country && w.choose(&[true, false]) {
                TRIM
            } else {
                METAL
            };
            let body = [
                p(-0.115, -0.018),
                p(-0.105, -0.046),
                p(0.028, -0.044),
                p(0.034, 0.012),
                p(-0.075, 0.017),
            ];
            w.m.cut(slot, a(), &body, wide * 0.8);
            w.tube(
                METAL,
                [0.0, -0.022],
                [0.02, ahead * 0.94],
                [0.0085, 0.0085],
                0.003,
            );
            let under = [
                p(0.034, -0.04),
                p(fore, -0.036),
                p(fore, -0.006),
                p(0.034, -0.002),
            ];
            w.m.cut(MAIN, a(), &under, wide * 0.86);
            w.block(METAL, [-0.034, 0.004], [ahead * 0.9, ahead * 0.92], 0.024);
            w.m.moving("lever", false, DVec3::new(0.0, -0.044, 0.0), DVec3::X, 1.0);
            let loop_ = curve(
                &[
                    DVec3::new(0.0, -0.044, -0.004),
                    DVec3::new(0.0, -0.068, -0.03),
                    DVec3::new(0.0, -0.064, -0.075),
                    DVec3::new(0.0, -0.082, -0.09),
                    DVec3::new(0.0, -0.104, -0.15),
                    DVec3::new(0.0, -0.094, -0.182),
                    DVec3::new(0.0, -0.074, -0.17),
                    DVec3::new(0.0, -0.056, -0.09),
                ],
                w.m.smooth() + 1,
            );
            w.m.rod(METAL, a(), &loop_, 0.004);
            w.m.on = None;
            w.hammer(-0.098, 0.0, 0.03);
            top = 0.017;
        }
        Action::Pump => {
            let body = [
                p(-0.15, -0.016),
                p(-0.13, -0.05),
                p(0.045, -0.05),
                p(0.05, 0.016),
                p(-0.12, 0.018),
            ];
            w.m.cut(METAL, a(), &body, wide * 0.86);
            w.tube(
                METAL,
                [0.0, -0.028],
                [0.03, ahead * 0.86],
                [0.0115, 0.0115],
                0.004,
            );
            w.m.moving("pump", true, O, -DVec3::Z, 0.09);
            let grip = [
                p(0.16, -0.052),
                p(0.33, -0.05),
                p(0.33, -0.016),
                p(0.16, -0.012),
            ];
            w.m.cut(MAIN, a(), &grip, wide * 0.98);
            w.m.fine(|m| {
                for i in 0..8 {
                    let z = 0.175 + 0.02 * f64::from(i);
                    m.board(MAIN, at(0.0, -0.033, z), wide * 1.04, 0.026, 0.008);
                }
            });
            hand = [0.24, -0.034];
            w.m.on = None;
            top = 0.018;
        }
        _ => {
            let under = [
                p(0.055, -0.036),
                p(fore, -0.026),
                p(fore, -0.006),
                p(0.055, -0.004),
            ];
            w.m.cut(MAIN, a(), &under, wide * 0.96);
            w.block(METAL, [0.004, 0.009], [-0.02, ahead], 0.007);
            w.m.on = None;
            let body = [
                p(-0.075, -0.016),
                p(-0.06, -0.044),
                p(0.05, -0.04),
                p(0.052, -0.014),
                p(-0.03, -0.012),
                p(-0.032, 0.014),
                p(-0.05, 0.012),
            ];
            w.m.cut(METAL, a(), &body, wide * 1.02);
            w.m.rod(
                METAL,
                a(),
                &[
                    DVec3::new(0.0, 0.013, -0.044),
                    DVec3::new(0.004, 0.018, -0.075),
                ],
                0.004,
            );
        }
    }
    // It is held at the wrist behind the trigger.
    let bow = action != Action::Lever;
    let slot = if make == Make::Classic { TRIM } else { METAL };
    w.trigger(
        slot,
        -0.07,
        if action == Action::Pump {
            -0.05
        } else {
            -0.044
        },
        bow,
    );
    let own = match action {
        Action::BreakOpen | Action::Pump | Action::Flintlock => Sight::None,
        Action::Bolt if make != Make::Industrial => w.choose(&[Sight::Scope, Sight::Iron]),
        _ => Sight::Iron,
    };
    if own == Sight::None && w.d.weapon.sight.is_none() {
        w.m.turned(
            TRIM,
            at(0.0, r * 0.8, ahead - 0.012),
            &[(0.002, 0.0), (0.0024, 0.004), (0.0, 0.006)],
        );
    }
    let sight = w.sights(own, top, -0.09, ahead - 0.012);
    w.handled([-0.125, -0.045], 0.95, Some(hand), muzzle, sight);
    let deep = 0.13 + comb.abs();
    w.m.solid(
        at(0.0, comb - 0.065, back / 2.0 - 0.03),
        wide,
        0.125,
        pull - 0.06,
    );
    let low = if action == Action::Pump {
        -0.052
    } else {
        -0.044
    };
    let high = sight.y.max(top) + 0.004;
    w.m.solid(
        at(0.0, (low + high) / 2.0, (ahead - deep * 0.6) / 2.0),
        wide,
        high - low,
        ahead + deep * 0.6,
    );
}

/// One that loads itself: a receiver, a grip and a magazine under it.
fn carbine(w: &mut Work<'_>, back: f64, ahead: f64, wide: f64) {
    let make = w.make();
    let modern = make == Make::Modern;
    let old = !modern;
    let body = [
        p(-0.2, 0.02),
        p(-0.205, -0.026),
        p(-0.16, -0.048),
        p(0.012, -0.048),
        p(0.03, -0.028),
        p(0.03, 0.03),
        p(-0.19, 0.03),
    ];
    w.m.cut(METAL, a(), &body, wide * 0.82);
    // Its butt: one of wood, or a post with a shoulder piece.
    if old {
        let butt = [
            p(back, -0.012),
            p(back + 0.012, -0.135),
            p(back + 0.08, -0.115),
            p(-0.2, -0.042),
            p(-0.2, 0.012),
        ];
        w.m.cut(MAIN, a(), &butt, wide * 0.86);
        w.block(
            METAL,
            [-0.13, -0.014],
            [back - 0.004, back + 0.004],
            wide * 0.8,
        );
    } else {
        w.tube(
            METAL,
            [0.0, -0.004],
            [back + 0.03, -0.195],
            [0.0145, 0.0145],
            0.004,
        );
        let piece = [
            p(back, 0.014),
            p(back, -0.115),
            p(back + 0.022, -0.115),
            p(back + 0.07, -0.05),
            p(back + 0.15, -0.026),
            p(back + 0.15, 0.014),
        ];
        w.m.cut(MAIN, a(), &piece, wide * 0.84);
    }
    // The pistol grip.
    let grip = [
        p(-0.152, -0.046),
        p(-0.185, -0.142),
        p(-0.145, -0.15),
        p(-0.108, -0.046),
    ];
    w.m.cut(MAIN, a(), &grip, wide * 0.72);
    w.trigger(METAL, -0.082, -0.047, true);
    // The magazine, bent as its rounds taper.
    let rounds = if w.d.count > 0 {
        f64::from(w.d.count)
    } else {
        30.0
    };
    let tall = (rounds * 0.0054).clamp(0.05, 0.3);
    let bent = w.range_of(0.2, 0.55) * if old { 1.3 } else { 0.8 } * (tall / 0.16).min(1.4);
    w.m.moving("magazine", true, O, -DVec3::Y, 0.12);
    let side = |f: f64| -> Vec<DVec2> {
        (0..=5)
            .map(|i| {
                let t = f64::from(i) / 5.0;
                p(-0.025 + f + bent * tall * t * t * 0.8, -0.042 - tall * t)
            })
            .collect()
    };
    let mut mag = side(-0.03);
    mag.extend(side(0.03).into_iter().rev());
    w.m.cut(METAL, a(), &mag, wide * 0.58);
    w.m.on = None;
    // Bolt handle, port and rail.
    w.m.moving("bolt", true, O, -DVec3::Z, 0.075);
    w.m.board(METAL, at(-wide * 0.5, 0.012, -0.035), 0.022, 0.008, 0.01);
    w.m.on = None;
    w.m.tint = DVec3::splat(0.35);
    w.m.board(METAL, at(-wide * 0.41, 0.006, -0.05), 0.002, 0.016, 0.06);
    w.m.tint = DVec3::ONE;
    let fore = ahead * if old { 0.52 } else { 0.66 };
    let guard = if old {
        [
            p(0.03, -0.034),
            p(fore, -0.03),
            p(fore, 0.012),
            p(0.03, 0.02),
        ]
    } else {
        [
            p(0.03, -0.028),
            p(fore, -0.026),
            p(fore, 0.026),
            p(0.03, 0.029),
        ]
    };
    w.m.cut(MAIN, a(), &guard, wide * 0.92);
    if old {
        // The gas tube over the barrel.
        w.tube(
            METAL,
            [0.0, 0.021],
            [0.03, fore * 1.3],
            [0.0085, 0.0085],
            0.003,
        );
        w.block(METAL, [0.0, 0.026], [fore * 1.26, fore * 1.36], 0.016);
    } else {
        w.m.fine(|m| {
            for i in 0..((fore - 0.06) / 0.034) as u32 {
                let z = 0.062 + 0.034 * f64::from(i);
                m.tint = DVec3::splat(0.3);
                m.board(MAIN, at(0.0, 0.002, z), wide * 0.93, 0.012, 0.02);
                m.tint = DVec3::ONE;
            }
        });
        let teeth = |m: &mut super::Maker| {
            for i in 0..((fore + 0.18) / 0.012) as u32 {
                m.board(
                    METAL,
                    at(0.0, 0.034, -0.178 + 0.012 * f64::from(i)),
                    0.02,
                    0.005,
                    0.006,
                );
            }
        };
        w.m.merged(teeth, |m| {
            m.board(
                METAL,
                at(0.0, 0.033, (fore - 0.18) / 2.0),
                0.02,
                0.005,
                fore + 0.18,
            );
        });
        w.block(METAL, [0.028, 0.032], [-0.18, fore - 0.004], 0.016);
    }
    w.tube(
        METAL,
        [0.0, 0.0],
        [0.0, ahead - 0.04],
        [0.0098, 0.0082],
        0.004,
    );
    w.tube(
        METAL,
        [0.0, 0.0],
        [ahead - 0.055, ahead],
        [0.0115, 0.0112],
        0.005,
    );
    let post = if old { 0.03 } else { 0.036 };
    let own = if old {
        Sight::Iron
    } else {
        w.choose(&[Sight::Dot, Sight::Scope, Sight::Iron])
    };
    let on = if old { ahead - 0.075 } else { fore - 0.012 };
    if old {
        w.block(METAL, [0.0, post], [on - 0.012, on + 0.004], 0.007);
    }
    let sight = w.sights(own, post, -0.1, on);
    w.handled(
        [-0.146, -0.095],
        0.32,
        Some([fore * 0.62, -0.03]),
        DVec3::new(0.0, 0.0, ahead),
        sight,
    );
    let high = sight.y.max(post) + 0.006;
    w.m.solid(
        at(0.0, (high - 0.048) / 2.0, (ahead - 0.2) / 2.0),
        wide,
        high + 0.048,
        ahead + 0.2,
    );
    w.m.solid(
        at(0.0, -0.055, (back - 0.2) / 2.0),
        wide * 0.86,
        0.14,
        -0.2 - back,
    );
    w.m.solid(at(0.0, -0.095, -0.147).pitch(0.32), wide * 0.72, 0.1, 0.042);
    w.m.solid(
        at(0.0, -0.042 - tall / 2.0, -0.025 + bent * tall * 0.3),
        wide * 0.58,
        tall,
        0.065,
    );
}

fn cannon(w: &mut Work<'_>) {
    let make = w.make();
    let size = w.size;
    let half = size.x / 2.0;
    let metal = match make {
        Make::Classic | Make::Country => w.choose(&[Stuff::Brass, Stuff::Iron]),
        _ => Stuff::Iron,
    };
    w.finish(TRIM, metal);
    w.finish(METAL, Stuff::Iron);
    if matches!(
        make,
        Make::Classic | Make::Country | Make::Industrial | Make::Modern
    ) {
        w.finish(MAIN, Stuff::Painted);
    }
    // On a field carriage's two tall wheels, or a ship's four small ones.
    let ship = if w.d.count > 0 {
        w.d.count >= 4
    } else {
        size.y < 0.95
    };
    let long = if w.d.weapon.barrel > 0.0 {
        w.d.weapon.barrel
    } else {
        size.z * if ship { 0.92 } else { 0.68 }
    };
    let r = long * 0.088;
    let axis = size.y - r * 1.25;
    // The trunnions are a little behind the middle, to rest on the quoin.
    let z0 = if ship {
        size.z * 0.04
    } else {
        size.z / 2.0 - long * 0.56
    };
    let hub = DVec3::new(0.0, axis, z0);
    w.m.moving("barrel", false, hub, -DVec3::X, 0.3);
    let rear = -long * 0.42;
    let b = at(0.0, axis, z0 + rear).pitch(FRAC_PI_2);
    let at_ = |t: f64| t * long;
    let mut line = vec![
        (0.0, at_(-0.075)),
        (r * 0.42, at_(-0.055)),
        (r * 0.42, at_(-0.035)),
        (r * 0.24, at_(-0.018)),
        (r * 0.8, at_(-0.008)),
        (r * 1.12, at_(0.0)),
        (r * 1.12, at_(0.022)),
        (r, at_(0.03)),
    ];
    for (t, k) in [(0.27, 0.93), (0.5, 0.8), (0.9, 0.62)] {
        line.push((r * k, at_(t)));
        if t < 0.6 && make != Make::Modern {
            line.extend([
                (r * k * 1.08, at_(t + 0.004)),
                (r * k * 1.08, at_(t + 0.022)),
                (r * (k - 0.05), at_(t + 0.026)),
            ]);
        }
    }
    let bore = r * 0.38;
    line.extend([
        (r * 0.78, at_(0.965)),
        (r * 0.78, at_(0.985)),
        (r * 0.66, at_(1.0)),
        (bore, at_(1.0)),
        (bore, at_(0.86)),
        (0.0, at_(0.86)),
    ]);
    w.m.turned(TRIM, b, &line);
    w.m.pole(
        TRIM,
        at(0.0, axis, z0),
        DVec3::new(-r * 1.75, 0.0, 0.0),
        DVec3::new(r * 1.75, 0.0, 0.0),
        r * 0.34,
        r * 0.34,
    );
    let mouth = z0 + rear + long;
    w.m.spot(
        "muzzle",
        Use::Emit,
        at(0.0, axis, mouth),
        DVec3::splat(2.0 * bore),
    );
    w.m.spot(
        "vent",
        Use::Emit,
        at(0.0, axis + r, z0 + rear + 0.05 * long),
        DVec3::splat(0.03),
    );
    w.m.solid(
        at(0.0, axis, z0 + rear + long * 0.5),
        2.0 * r,
        2.0 * r,
        long,
    );
    w.m.on = None;
    let cheek = 0.055 * w.stout.sqrt() * (size.y / 1.1).max(0.7);
    let x = r * 1.05 + cheek / 2.0;
    if ship {
        let wheel = (size.y * 0.15).clamp(0.05, 0.2);
        let bed = wheel * 1.2;
        let (f, e) = (z0 + long * 0.16, z0 + rear - 0.02 * long);
        let side = [
            p(f, bed),
            p(f, axis - r * 0.2),
            p(z0 - long * 0.07, axis - r * 0.2),
            p(z0 - long * 0.08, axis - r * 0.95),
            p(z0 - long * 0.22, axis - r * 1.0),
            p(z0 - long * 0.23, axis - r * 1.75),
            p(e, axis - r * 1.8),
            p(e, bed),
        ];
        let side: Vec<DVec2> = side.iter().map(|q| p(q.x, q.y.max(bed))).collect();
        for s in [-1.0, 1.0] {
            w.m.cut(MAIN, at(s * x, 0.0, 0.0), &side, cheek);
        }
        w.m.board(
            MAIN,
            at(0.0, bed + 0.03, (f + e) / 2.0),
            2.0 * x,
            0.05,
            f - e,
        );
        let quoin = [
            p(z0 - long * 0.2, bed + 0.05),
            p(z0 - long * 0.2, axis - r * 1.05),
            p(z0 - long * 0.36, axis - r * 1.02),
            p(z0 - long * 0.36, bed + 0.05),
        ];
        w.m.cut(MAIN, a(), &quoin, r * 0.9);
        // As wide as is asked for, else close to its cheeks.
        let near = x + cheek / 2.0 + 0.06;
        let out = if w.d.size.x > 0.0 {
            (half - 0.045).max(near)
        } else {
            near
        };
        for (z, name) in [(f - wheel, "front"), (e + wheel, "rear")] {
            // Its axle runs out to the wheels.
            w.m.board(MAIN, at(0.0, bed - 0.02, z), 2.0 * out - 0.08, 0.09, 0.1);
            for s in [-1.0, 1.0] {
                let hub = DVec3::new(s * out, wheel, z);
                let hand = if s < 0.0 { "right" } else { "left" };
                w.m.moving(&format!("wheel-{name}-{hand}"), false, hub, DVec3::X, TAU);
                let disc = [
                    (wheel * 0.94, -0.045),
                    (wheel, -0.038),
                    (wheel, 0.038),
                    (wheel * 0.94, 0.045),
                ];
                w.m.turned(MAIN, at(hub.x, hub.y, hub.z).roll(FRAC_PI_2), &disc);
                w.m.pole(
                    METAL,
                    at(hub.x, hub.y, hub.z),
                    DVec3::new(-0.05, 0.0, 0.0),
                    DVec3::new(0.05, 0.0, 0.0),
                    0.022,
                    0.022,
                );
                w.m.on = None;
            }
        }
        w.m.solid(
            at(0.0, (axis - r) / 2.0, (f + e) / 2.0),
            2.0 * out + 0.09,
            axis - r,
            f - e,
        );
    } else {
        let wheel = (axis * 0.78).min(0.8);
        let back = -size.z / 2.0;
        // Two cheeks, then a trail down to the ground.
        let trail = [
            p(z0 + r * 1.5, axis + r * 0.1),
            p(z0 + r * 1.4, axis - r * 1.7),
            p(z0 - long * 0.16, axis - r * 2.6),
            p(back, 0.0),
            p(back, 0.1),
            p(z0 - long * 0.36, axis - r * 1.25),
            p(z0 - r * 1.2, axis + r * 0.1),
        ];
        for s in [-1.0, 1.0] {
            w.m.cut(MAIN, at(s * x, 0.0, 0.0), &trail, cheek);
        }
        for k in [0.2, 0.55, 0.96] {
            let z = z0 - long * 0.2 + (back - z0 + long * 0.2) * k;
            let y = (axis - r * 2.1) * (1.0 - k) + 0.05 * k;
            w.m.board(MAIN, at(0.0, y, z), 2.0 * x, 0.07, 0.09);
        }
        w.m.board(MAIN, at(0.0, wheel, z0), 2.0 * half - 0.12, 0.11, 0.11);
        w.m.pole(
            METAL,
            a(),
            DVec3::new(0.0, axis - r * 2.2, z0 + rear * 0.78),
            DVec3::new(0.0, axis - r * 0.98, z0 + rear * 0.78),
            0.022,
            0.022,
        );
        let wide = 0.06 * w.stout.sqrt();
        for s in [-1.0, 1.0] {
            let c = DVec3::new(s * (half - wide * 1.75), wheel, z0);
            let hand = if s < 0.0 { "wheel-right" } else { "wheel-left" };
            w.m.moving(hand, false, c, DVec3::X, TAU);
            w.wheel(at(c.x, c.y, c.z), wheel, wide);
            w.m.collide(
                at(c.x, c.y, c.z).roll(FRAC_PI_2),
                Shape::Cylinder(wheel, wide * 3.4),
            );
            w.m.on = None;
        }
        let l = z0 - r - back;
        w.m.solid(
            at(0.0, axis * 0.4, back + l / 2.0),
            2.0 * x + cheek,
            axis * 0.8,
            l,
        );
    }
    w.m.spot(
        "gunner",
        Use::Stand,
        at(half + 0.3, 0.0, z0 + rear),
        DVec3::new(0.6, 1.8, 0.6),
    );
}
