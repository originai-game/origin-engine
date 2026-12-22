use super::super::{DVec2, Data, Gait, Generator, Input, LEAD, Live, Mode, search_cost};
use super::Capture;

// Provisional until measured against v10's takeoff slip and rejection rate.
const MAX_ENTRY_SPEED: f64 = 0.30;
const SUPPORT: f64 = 0.02;

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct JumpTarget {
    pub height: Option<f64>,
    pub distance: Option<f64>,
}

impl JumpTarget {
    pub fn validate(self) -> Result<(), String> {
        if self.height.is_none() && self.distance.is_none() {
            return Err("expected a jump target".into());
        }
        if self.height.is_some_and(|h| !(0.18..=0.38).contains(&h)) {
            return Err("jumpHeight must be 0.18 to 0.38 m".into());
        }
        if self.distance.is_some_and(|d| !(0.0..=2.2).contains(&d)) {
            return Err("jumpDistance must be 0 to 2.2 m".into());
        }
        Ok(())
    }

    fn error(self, c: Capture) -> Option<u32> {
        let mm = |x: f64| (1000. * x).round() as u32;
        let d = self.distance.unwrap_or(0.);
        let band = if d <= 0.1 {
            0..=100
        } else if d <= 0.6 {
            101..=600
        } else if d >= 1.1 {
            1100..=2400
        } else {
            return None;
        };
        if !band.contains(&mm(c.distance)) || c.entry_speed > f64::from(MAX_ENTRY_SPEED as f32) {
            return None;
        }
        let dh = self.height.map_or(0, |h| mm(h).abs_diff(mm(c.height)));
        let dd = self.distance.map_or(0, |x| mm(x).abs_diff(mm(c.distance)));
        if dh > 30 || dd > 100 {
            return None;
        }
        // Common denominator for (dh/30)^2 + (dd/100)^2.
        Some(100 * dh * dh + 9 * dd * dd)
    }
}

impl Generator {
    fn select_jump(
        &self,
        input: Input,
        target: JumpTarget,
        measured: f64,
        supported: bool,
    ) -> Result<(usize, Capture), &'static str> {
        if self.db.jumps.is_empty() {
            return Err("unsupported");
        }
        if self.mode != Mode::Stand || input.crouch || self.i < self.db.until[self.i] {
            return Err("busy");
        }
        if input.velocity.length() > MAX_ENTRY_SPEED || measured > MAX_ENTRY_SPEED {
            return Err("moving");
        }
        if !supported {
            return Err("unsupportedStance");
        }
        let q = self.query(input);
        let norm = q.iter().map(|&x| f64::from(x).powi(2)).sum();
        self.db
            .jumps
            .iter()
            .copied()
            .enumerate()
            .filter_map(|(row, c)| {
                let error = target.error(c)?;
                Some((error, search_cost(self.db.row(c.entry), &q, norm), row, c))
            })
            .min_by(|a, b| {
                a.0.cmp(&b.0)
                    .then_with(|| a.1.total_cmp(&b.1))
                    .then_with(|| a.2.cmp(&b.2))
            })
            .map(|(_, _, row, c)| (row, c))
            .ok_or("unreachable")
    }

    fn commit_jump(&mut self, c: Capture, heading: f64) {
        self.jump(c.entry);
        self.yaw = heading;
        self.mode = Mode::Jump;
        self.gait = Gait::Auto;
        self.turning = false;
        self.blend = 0.15;
    }
}

#[derive(Clone, Copy, Debug)]
pub struct JumpDecision {
    pub serial: u32,
    pub tick: usize,
    pub target: JumpTarget,
    pub reason: Option<&'static str>,
}

#[derive(Clone, Copy, Debug)]
pub struct JumpAttempt {
    pub decision: JumpDecision,
    pub row: usize,
    pub capture: Capture,
    pub heading: f64,
    pub takeoff: Option<usize>,
    pub land: Option<usize>,
    pub actual: Option<(f64, f64)>,
    pub interrupted: bool,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct JumpReport {
    pub latest: Option<JumpDecision>,
    pub attempt: Option<JumpAttempt>,
}

#[derive(Clone, Copy)]
struct Sample {
    feet: DVec2,
    low: [f64; 2],
    height: f64,
    speed: f64,
}

impl Sample {
    fn read(data: &mut Data, ids: [usize; 4], stand: f64) -> Self {
        let (com, vel) = data.centre_of_mass();
        let toe = |i: usize| DVec2::from_slice(&data.xpos()[i]);
        let [a, b, c, d] = ids.map(|i| data.sphere_low(i));
        Self {
            feet: (toe(ids[1]) + toe(ids[3])) * 0.5,
            low: [a.min(b), c.min(d)],
            height: com[2] - stand,
            speed: DVec2::from_slice(&vel).length(),
        }
    }
}

#[derive(Clone, Copy)]
struct Flight {
    ids: [usize; 4],
    stand: f64,
    origin: DVec2,
    peak: f64,
    clear: usize,
}

impl Flight {
    fn sample(&mut self, a: &mut JumpAttempt, tick: usize, s: Sample) {
        let low = s.low[0].min(s.low[1]);
        if low <= SUPPORT {
            if self.clear >= 8 {
                a.land = Some(tick);
                a.actual = Some((self.peak, s.feet.distance(self.origin)));
            } else {
                self.origin = s.feet;
                self.peak = f64::NEG_INFINITY;
                self.clear = 0;
                a.takeoff = None;
            }
        } else {
            a.takeoff.get_or_insert(tick);
            self.peak = self.peak.max(s.height);
            if self.clear < 8 {
                self.clear = if low > 0.04 { self.clear + 1 } else { 0 };
            }
        }
    }
}

#[derive(Clone, Default)]
pub(in super::super) struct Attempts {
    report: JumpReport,
    flight: Option<Flight>,
}

impl Attempts {
    pub(in super::super) fn observe(&mut self, data: &mut Data, tick: usize, failed: bool) {
        let Some(f) = &mut self.flight else { return };
        let a = self.report.attempt.as_mut().expect("accepted jump");
        if !failed && a.land.is_none() {
            f.sample(a, tick, Sample::read(data, f.ids, f.stand));
        }
        if failed || tick >= a.decision.tick + LEAD + a.capture.release - a.capture.entry {
            a.interrupted = failed || a.land.is_none();
            self.flight = None;
        }
    }
}

impl Live {
    pub fn jump_report(&self) -> JumpReport {
        self.jumps.report
    }

    /// Consume one explicit target immediately before its real control tick.
    /// Forecasts only advance the already committed capture.
    pub fn request_jump(
        &mut self,
        data: &mut Data,
        input: Input,
        serial: u32,
        target: JumpTarget,
        heading: f64,
    ) {
        let mut decision = JumpDecision {
            serial,
            tick: self.elapsed + 1,
            target,
            reason: None,
        };
        let mut start = || {
            if self.settling.is_some() || self.jumps.flight.is_some() {
                return Err("busy");
            }
            let db = &self.generator.db;
            if db.jumps.is_empty() {
                return Err("unsupported");
            }
            let [Some(a), Some(b), Some(c), Some(d)] =
                ["bone24", "bone25", "bone28", "bone29"].map(|n| data.model().body(n))
            else {
                return Err("unsupported");
            };
            let ids = [a, b, c, d];
            let stand = db.stand_com_z;
            let s = Sample::read(data, ids, stand);
            let (row, capture) = self.generator.select_jump(
                input,
                target,
                s.speed,
                s.low.iter().all(|&z| z <= SUPPORT),
            )?;
            self.generator.commit_jump(capture, heading);
            self.jumps.flight = Some(Flight {
                ids,
                stand,
                origin: s.feet,
                peak: f64::NEG_INFINITY,
                clear: 0,
            });
            self.jumps.report.attempt = Some(JumpAttempt {
                decision,
                row,
                capture,
                heading,
                takeoff: None,
                land: None,
                actual: None,
                interrupted: false,
            });
            Ok(())
        };
        decision.reason = start().err();
        self.jumps.report.latest = Some(decision);
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::gait::tests::database;
    use super::super::tests::captures;
    use super::*;
    use std::sync::Arc;

    #[test]
    fn measure_from_last_support_through_first_contact_not_clearance_crossings() {
        let mut db = database();
        db.read_jumps(captures).unwrap();
        let mut flight = Flight {
            ids: [0; 4],
            stand: 1.,
            origin: DVec2::ZERO,
            peak: f64::NEG_INFINITY,
            clear: 0,
        };
        let mut a = JumpAttempt {
            decision: JumpDecision {
                serial: 1,
                tick: 0,
                target: JumpTarget {
                    height: None,
                    distance: Some(1.9),
                },
                reason: None,
            },
            row: 1,
            capture: db.jumps[1],
            heading: 0.,
            takeoff: None,
            land: None,
            actual: None,
            interrupted: false,
        };
        // A brief foot lift, then a real flight with a low first and last tick.
        for tick in 0..=19 {
            let low = match tick {
                0 | 8 | 19 => 0.02,
                9 | 18 => 0.03,
                _ => 0.05,
            };
            flight.sample(
                &mut a,
                tick,
                Sample {
                    feet: DVec2::Y * tick as f64,
                    low: [0.1, low],
                    height: if tick == 12 { 0.33 } else { 0.1 },
                    speed: 0.,
                },
            );
        }
        assert_eq!((a.takeoff, a.land), (Some(9), Some(19)));
        assert_eq!(a.actual, Some((0.33, 11.)));
    }

    #[test]
    fn only_request_in_range_and_within_the_same_band() {
        let mut db = database();
        db.read_jumps(captures).unwrap();
        let mut c = db.jumps[0];
        let at = |distance| JumpTarget {
            height: None,
            distance: Some(distance),
        };
        assert_eq!(at(0.).error(c), Some(0));
        c.distance = 0.6;
        assert_eq!(at(0.6).error(c), Some(0));
        assert_eq!(at(0.60001).error(c), None);
        c.distance = 1.1;
        assert_eq!(at(1.09999).error(c), None);
        assert_eq!(at(1.1).error(c), Some(0));
        assert!(at(f64::NAN).validate().is_err());
        assert!(at(2.201).validate().is_err());
        assert!(
            JumpTarget {
                height: Some(0.34),
                distance: None
            }
            .error(c)
            .is_none()
        );
    }

    #[test]
    fn reject_without_substitution_and_lock_through_recovery() {
        let mut db = database();
        db.read_jumps(captures).unwrap();
        let mut g = Generator::new(Arc::new(db));
        let target = JumpTarget {
            height: None,
            distance: Some(1.9),
        };
        let idle = Input::default();
        for d in [0.60001, 0.85, 1.09999] {
            assert_eq!(
                g.select_jump(
                    idle,
                    JumpTarget {
                        distance: Some(d),
                        ..target
                    },
                    0.,
                    true
                )
                .unwrap_err(),
                "unreachable"
            );
        }
        assert_eq!(
            g.select_jump(
                idle,
                JumpTarget {
                    height: Some(0.38),
                    ..target
                },
                0.,
                true
            )
            .unwrap_err(),
            "unreachable"
        );
        assert_eq!(
            g.select_jump(idle, target, 0.301, true).unwrap_err(),
            "moving"
        );
        assert_eq!(
            g.select_jump(
                Input {
                    velocity: DVec2::Y * 0.301,
                    ..idle
                },
                target,
                0.,
                true
            )
            .unwrap_err(),
            "moving"
        );
        assert_eq!(
            g.select_jump(idle, target, 0., false).unwrap_err(),
            "unsupportedStance"
        );
        let (row, c) = g.select_jump(idle, target, 0.30, true).unwrap();
        assert_eq!(row, 1);
        g.commit_jump(c, 1.2);
        for frame in c.entry..c.release {
            assert_eq!(g.frame(), frame);
            assert_eq!(g.select_jump(idle, target, 0., true).unwrap_err(), "busy");
            g.step(Input {
                jump: true,
                facing: -1.,
                velocity: DVec2::X * 4.,
                ..idle
            });
        }
        assert_eq!(g.frame(), c.release);
        g.step(idle);
        assert_eq!(g.mode(), Mode::Stand);
    }
}
