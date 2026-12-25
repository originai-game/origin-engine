//! The world's edge: [`step`], what an entity's [`EdgeRule`] makes of
//! standing where it does in the [`Region`] og.WorldBounds describes. The
//! rule's system and the default invariants read the same region.

use og_core::Reflect;
use og_core::bounds::Region;
use og_core::glam::Vec3;

/// og.EdgeRule.
#[derive(Clone, Copy, Debug, PartialEq, Reflect)]
#[reflect(name = "og.EdgeRule")]
pub struct EdgeRule {
    /// What it does at the edge.
    #[reflect(variants = ["hold", "tell", "bounce", "push", "wrap", "despawn", "back", "same"])]
    pub action: u32,
    /// What it does under the region's lowest height.
    #[reflect(
        variants = ["hold", "tell", "bounce", "push", "wrap", "despawn", "back", "same"],
        default = 7
    )]
    pub below: u32,
    /// How far from the edge its middle is stopped.
    #[reflect(min = 0, unit = "m", tunable)]
    pub radius: f32,
    /// How far inside the edge it is near.
    #[reflect(min = 0, unit = "m", tunable)]
    pub margin: f32,
    /// push: the acceleration at the edge.
    #[reflect(min = 0, default = 20, tunable)]
    pub strength: f32,
    /// bounce: the share of the speed kept.
    #[reflect(min = 0, max = 1, default = 0.5, tunable)]
    pub restitution: f32,
    /// despawn, back: seconds it may stay outside.
    #[reflect(min = 0, unit = "s", tunable)]
    pub after: f32,
    /// back: where it is put.
    #[reflect(unit = "m")]
    pub to: Vec3,
    /// Where it is (written).
    #[reflect(variants = ["inside", "near", "out"])]
    pub place: u32,
    /// How far inside the edge (written).
    #[reflect(unit = "m")]
    pub distance: f32,
    /// Seconds outside (written).
    #[reflect(name = "outFor", unit = "s")]
    pub out_for: f32,
    /// Where it was after the last tick (written).
    #[reflect(unit = "m")]
    pub last: Vec3,
    /// Whether the rule has run (written).
    pub seen: bool,
}

/// og.EdgeEvent.
#[derive(Clone, Copy, Debug, PartialEq, Reflect)]
#[reflect(name = "og.EdgeEvent")]
pub struct EdgeEvent {
    pub entity: u64,
    #[reflect(variants = ["inside", "near", "out"])]
    pub place: u32,
    #[reflect(variants = ["hold", "tell", "bounce", "push", "wrap", "despawn", "back", "same"])]
    pub action: u32,
    pub acted: bool,
    #[reflect(unit = "m")]
    pub distance: f32,
    #[reflect(unit = "m")]
    pub point: Vec3,
    pub normal: Vec3,
}

pub const HOLD: u32 = 0;
pub const TELL: u32 = 1;
pub const BOUNCE: u32 = 2;
pub const PUSH: u32 = 3;
pub const WRAP: u32 = 4;
pub const DESPAWN: u32 = 5;
pub const BACK: u32 = 6;
pub const SAME: u32 = 7;

pub const INSIDE: u32 = 0;
pub const NEAR: u32 = 1;
pub const OUT: u32 = 2;

/// How far inside an entity that was out must come before it counts as in:
/// one resting against the edge stays at it.
const REST: f64 = 0.02;

/// An entity as its rule sees it after the tick's physics.
#[derive(Clone, Copy, Debug)]
pub struct Moved {
    pub at: Vec3,
    pub velocity: Vec3,
    /// The tick's scaled length.
    pub dt: f32,
}

/// What a rule does with its entity.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Answer {
    /// Where to put it.
    pub at: Option<Vec3>,
    /// What to add to its velocity.
    pub velocity: Vec3,
    /// `at` is a cut, not a stop at the edge.
    pub cut: bool,
    /// Its velocity is gone.
    pub still: bool,
    pub despawn: bool,
}

impl EdgeRule {
    /// What it does for an entity whose lowest point is at `y`.
    fn doing(&self, y: f64, region: &Region) -> u32 {
        let own = if self.action == SAME {
            HOLD
        } else {
            self.action
        };
        if y < region.lowest() && self.below != SAME {
            self.below
        } else {
            own
        }
    }

    /// Whether an entity at `at` after a tick of `dt` shows that the rule was
    /// not kept; how it should have been otherwise.
    pub fn broken(&self, region: &Region, at: Vec3, dt: f32) -> Option<&'static str> {
        let (p, r) = (at.as_dvec3(), f64::from(self.radius.max(0.0)));
        // An f32 place on the edge of a large world is off by its rounding.
        let slack = 1e-3 + p.abs().max_element() * 1e-6;
        if !self.seen || region.edge(p).distance >= -slack {
            return None;
        }
        match self.doing(p.y - r, region) {
            HOLD | BOUNCE | WRAP => Some("inside: its og.EdgeRule keeps it in"),
            DESPAWN | BACK if self.out_for > self.after + dt * 1.5 => {
                Some("inside, or outside no longer than its og.EdgeRule.after")
            }
            _ => None,
        }
    }
}

/// Runs `rule` for an entity after a tick: what to do with it, and the event
/// to send, its entity left 0. The rule's written fields are updated.
pub fn step(rule: &mut EdgeRule, region: &Region, moved: Moved) -> (Answer, Option<EdgeEvent>) {
    let mut answer = Answer::default();
    if !moved.at.is_finite() {
        return (answer, None);
    }
    let p = moved.at.as_dvec3();
    let v = moved.velocity.as_dvec3();
    let r = f64::from(rule.radius.max(0.0));
    let edge = region.edge(p);
    let inside = edge.distance - r;
    let action = rule.doing(p.y - r, region);
    let holds = matches!(action, HOLD | BOUNCE);
    // Over a notch of the outline and in again within the tick: it met the
    // edge on the way, unless the game put it there (farther than it moves).
    let went = (p - rule.last.as_dvec3()).length();
    let own = went <= v.length() * f64::from(moved.dt) * 1.5 + 0.01;
    let mut met = None;
    let mut out = inside < 0.0;
    if holds && rule.seen && own {
        let end = if out { region.hold(p, r).0 } else { p };
        met = region.leaves(rule.last.as_dvec3(), end);
        out |= met.is_some();
    }
    let was = rule.place;
    let mut stands = p;
    let mut acted = false;
    if out {
        rule.out_for = if was == OUT && !holds && action != WRAP {
            rule.out_for + moved.dt
        } else {
            0.0
        };
    } else {
        rule.out_for = 0.0;
    }
    match action {
        HOLD | BOUNCE if out => {
            let (at, normals) = match met {
                Some((at, normal)) => (region.hold(at + normal * 1e-3, r).0, vec![normal]),
                None => region.hold(p, r),
            };
            stands = at;
            let mut now = v;
            let share = if action == BOUNCE {
                1.0 + f64::from(rule.restitution.clamp(0.0, 1.0))
            } else {
                1.0
            };
            for n in normals {
                now -= n * now.dot(n).min(0.0) * share;
            }
            answer.velocity = (now - v).as_vec3();
        }
        PUSH => {
            let margin = f64::from(rule.margin.max(0.0));
            let depth = if margin > 0.0 {
                ((margin - inside) / margin).clamp(0.0, 2.0)
            } else {
                f64::from(u8::from(out))
            };
            let push = f64::from(rule.strength.max(0.0)) * depth * f64::from(moved.dt);
            answer.velocity = (edge.normal * push).as_vec3();
        }
        WRAP if out => {
            stands = region.across(p, r);
            answer.cut = true;
            acted = true;
        }
        DESPAWN | BACK if out && rule.out_for + 1e-4 >= rule.after => {
            answer.despawn = action == DESPAWN;
            if action == BACK {
                stands = rule.to.as_dvec3();
                answer.cut = true;
                answer.still = true;
            }
            acted = true;
        }
        _ => {}
    }
    if stands != p {
        answer.at = Some(stands.as_vec3());
    }
    let now = if stands == p {
        inside
    } else {
        region.edge(stands).distance - r
    };
    let placed = |d: f64| {
        if d < f64::from(rule.margin) {
            NEAR
        } else {
            INSIDE
        }
    };
    // Put somewhere that is outside too, it goes on being out.
    let still_out = if acted {
        now < 0.0
    } else {
        out || (was == OUT && now <= REST)
    };
    rule.place = if still_out { OUT } else { placed(now) };
    if acted && !still_out {
        rule.out_for = 0.0;
    }
    rule.distance = now as f32;
    rule.last = stands.as_vec3();
    let event = (acted || rule.place != was).then(|| EdgeEvent {
        entity: 0,
        place: if acted { OUT } else { rule.place },
        action,
        acted,
        distance: inside as f32,
        point: edge.point.as_vec3(),
        normal: edge.normal.as_vec3(),
    });
    rule.seen = true;
    (answer, event)
}

#[cfg(test)]
mod tests {
    use super::*;
    use og_core::bounds::Form;

    const XZ: &[usize] = &[0, 2];

    fn region(form: Form, corners: &[f32]) -> Region {
        let (min, max) = (Vec3::new(-20.0, -5.0, -10.0), Vec3::new(40.0, 50.0, 10.0));
        Region::new(min, max, form, XZ, corners)
    }

    /// A U open towards +z about the middle (10, 0): two arms and a base.
    fn notched() -> Region {
        let u = [
            -20.0, -9.0, 20.0, -9.0, 20.0, 9.0, 10.0, 9.0, 10.0, -3.0, -10.0, -3.0, -10.0, 9.0,
            -20.0, 9.0,
        ];
        region(Form::Polygon, &u)
    }

    fn rule(action: u32) -> EdgeRule {
        EdgeRule {
            action,
            below: SAME,
            radius: 0.0,
            margin: 0.0,
            strength: 20.0,
            restitution: 0.5,
            after: 0.0,
            to: Vec3::ZERO,
            place: INSIDE,
            distance: 0.0,
            out_for: 0.0,
            last: Vec3::ZERO,
            seen: false,
        }
    }

    fn at(at: Vec3, velocity: Vec3) -> Moved {
        Moved {
            at,
            velocity,
            dt: 0.1,
        }
    }

    #[test]
    fn one_thrown_far_past_the_edge_in_a_tick_is_held_at_it() {
        for (r, z) in [
            (region(Form::Box, &[]), 10.0),
            (region(Form::Ellipse, &[]), 10.0),
        ] {
            let mut own = EdgeRule {
                radius: 1.0,
                ..rule(HOLD)
            };
            let fast = Vec3::new(0.0, 0.0, 9000.0);
            let (a, e) = step(&mut own, &r, at(Vec3::new(10.0, 0.0, 900.0), fast));
            let stands = a.at.unwrap();
            assert!((stands.z - (z - 1.0)).abs() < 1e-3, "{stands}");
            assert!((a.velocity + fast).length() < 1.0, "{}", a.velocity);
            assert_eq!((e.unwrap().place, own.place), (OUT, OUT));
            assert_eq!(own.broken(&r, stands, 0.1), None);
            assert!(own.broken(&r, Vec3::new(10.0, 0.0, 30.0), 0.1).is_some());
            // Against the edge it stays out, and says so once.
            let (_, again) = step(&mut own, &r, at(stands, Vec3::ZERO));
            assert_eq!((again, own.place), (None, OUT));
        }
    }

    #[test]
    fn a_notch_is_not_jumped_but_a_place_the_game_gives_is_taken() {
        let r = notched();
        let (from, to) = (Vec3::new(-5.0, 0.0, 5.0), Vec3::new(25.0, 0.0, 5.0));
        assert!(r.edge(from.as_dvec3()).distance > 0.0);
        assert!(r.edge(to.as_dvec3()).distance > 0.0);
        for (velocity, x) in [(Vec3::X * 300.0, 0.0), (Vec3::ZERO, 25.0)] {
            let mut own = EdgeRule {
                last: from,
                seen: true,
                ..rule(HOLD)
            };
            let (a, _) = step(&mut own, &r, at(to, velocity));
            let stands = a.at.unwrap_or(to);
            assert!((stands.x - x).abs() < 0.01, "{stands}");
        }
    }

    #[test]
    fn wrap_comes_in_opposite_and_a_corner_wraps_both_ways() {
        let wrap = |r: &Region, p: Vec3| step(&mut rule(WRAP), r, at(p, Vec3::X)).0;
        let a = wrap(&region(Form::Box, &[]), Vec3::new(41.0, 0.0, -12.0));
        assert_eq!((a.at, a.cut), (Some(Vec3::new(-19.0, 0.0, 8.0)), true));
        let a = wrap(&region(Form::Ellipse, &[]), Vec3::new(45.0, 0.0, 0.0));
        assert!((a.at.unwrap() - Vec3::new(-20.0, 0.0, 0.0)).length() < 1e-3);
    }

    #[test]
    fn a_push_grows_from_the_margin_and_brings_back_what_is_outside() {
        let r = region(Form::Box, &[]);
        let own = EdgeRule {
            radius: 0.5,
            margin: 4.0,
            ..rule(PUSH)
        };
        let place = |inside: f32| Vec3::new(10.0, 20.0, 10.0 - 0.5 - inside);
        // 20 m/s² at the edge, for a tenth of a second.
        for (inside, push) in [
            (6.0, 0.0),
            (4.0, 0.0),
            (3.0, 0.5),
            (1.0, 1.5),
            (0.0, 2.0),
            (-2.0, 3.0),
            (-4.0, 4.0),
            (-90.0, 4.0),
        ] {
            let mut own = own;
            let (a, _) = step(&mut own, &r, at(place(inside), Vec3::ZERO));
            assert!(
                (a.velocity - Vec3::NEG_Z * push).length() < 1e-4,
                "{inside}: {}",
                a.velocity
            );
            assert_eq!((a.at, a.cut, a.despawn), (None, false, false));
        }
        // Still on its way out when it passed the edge.
        let (mut own, mut p, mut v) = (own, place(-3.0), Vec3::Z * 5.0);
        let mut ticks = 0;
        while r.edge(p.as_dvec3()).distance < 0.5 {
            v += step(&mut own, &r, at(p, v)).0.velocity;
            p += v * 0.1;
            assert_eq!(own.broken(&r, p, 0.1), None);
            ticks += 1;
            assert!(ticks < 30, "{p} {v}");
        }
        assert_eq!(own.place, OUT);
        step(&mut own, &r, at(p, v));
        assert_eq!(own.place, NEAR);
    }

    #[test]
    fn a_time_outside_is_allowed_and_then_kept() {
        let r = region(Form::Box, &[]);
        let mut own = EdgeRule {
            below: BACK,
            after: 0.3,
            to: Vec3::new(1.0, 2.0, 3.0),
            ..rule(TELL)
        };
        let fell = Vec3::new(0.0, -9.0, 0.0);
        for _ in 0..3 {
            let (a, _) = step(&mut own, &r, at(fell, Vec3::NEG_Y));
            assert_eq!((a, own.broken(&r, fell, 0.1)), (Answer::default(), None));
        }
        let (a, e) = step(&mut own, &r, at(fell, Vec3::NEG_Y));
        assert_eq!(
            (a.at, a.still, e.unwrap().acted),
            (Some(own.to), true, true)
        );
        assert_eq!((own.place, own.out_for), (INSIDE, 0.0));
        // Over the side it only tells.
        let side = Vec3::new(0.0, 0.0, 99.0);
        for _ in 0..9 {
            assert_eq!(step(&mut own, &r, at(side, Vec3::Z)).0, Answer::default());
        }
        assert_eq!(own.broken(&r, side, 0.1), None);
        own.out_for = 0.5;
        assert!(own.broken(&r, fell, 0.1).is_some());
    }
}
