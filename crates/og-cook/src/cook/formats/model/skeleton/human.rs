//! Where a person's joints are, read off the solid's cross-sections.
//! Proportions (Drillis and Contini, 1966) only say where along a measured
//! limb a joint that does not show is.
use super::solid::{Blob, Solid};
use super::{Found, Problem};
use glam::DVec3;
use std::collections::BTreeMap;

/// Shoulder joint over a person's height.
pub(super) const SHOULDER: f64 = 0.818;
/// Elbow and wrist over the way from shoulder to fingertip.
const ELBOW: f64 = 0.423;
const WRIST: f64 = 0.755;
/// Shoulder to fingertip over the shoulder's height: people, and the short
/// and long arms of drawn ones.
const ARM: [f64; 2] = [0.36, 0.68];
/// A person's own.
const REACH: f64 = 0.53;
/// Arms, or legs, that differ more than this are not a pair.
const PAIR: f64 = 1.14;

/// A limb's middle and thickness, cross-section by cross-section.
#[derive(Clone, Default)]
pub(super) struct Chain {
    pub at: Vec<DVec3>,
    pub radius: Vec<f64>,
}

impl Chain {
    pub fn push(&mut self, b: &Blob) {
        self.at.push(b.centre);
        self.radius.push(b.radius);
    }

    pub fn length(&self) -> f64 {
        self.at.windows(2).map(|p| p[0].distance(p[1])).sum()
    }

    /// Evens the steps cells leave.
    pub fn smooth(&mut self) {
        let n = self.at.len();
        self.at = (0..n)
            .map(|i| {
                let k = 3.min(i).min(n - 1 - i);
                self.at[i - k..=i + k].iter().sum::<DVec3>() / (2 * k + 1) as f64
            })
            .collect();
    }

    /// The place `s` along it, and the thickness there.
    pub fn along(&self, s: f64) -> (DVec3, f64) {
        let mut left = s;
        for i in 1..self.at.len() {
            let step = self.at[i - 1].distance(self.at[i]);
            if left <= step && step > 0.0 {
                return (self.at[i - 1].lerp(self.at[i], left / step), self.radius[i]);
            }
            left -= step;
        }
        let last = self.at.len() - 1;
        (self.at[last], self.radius[last])
    }

    fn middle(&self, from: f64, to: f64) -> f64 {
        let n = self.radius.len() as f64;
        let (a, b) = ((from * n) as usize, ((to * n) as usize).max(1));
        let mut r = self.radius[a.min(self.radius.len() - 1)..b.min(self.radius.len())].to_vec();
        r.sort_by(f64::total_cmp);
        r[r.len() / 2]
    }
}

pub(super) fn metres(v: f64) -> String {
    format!("{v:.2} m")
}

struct Arm {
    /// From where it leaves the trunk to the hand.
    chain: Chain,
    shoulder: DVec3,
    length: f64,
}

/// `points` are the surface's, for what is thinner than a cell: fingertips
/// and toes. Joints that `given` holds are not looked for.
pub(super) fn measure(solid: &Solid, points: &[DVec3], given: &BTreeMap<String, DVec3>) -> Found {
    let mut found = Found::default();
    let (mut low, mut high) = (f64::INFINITY, f64::NEG_INFINITY);
    for p in points {
        low = low.min(p.y);
        high = high.max(p.y);
    }
    let tall = high - low;
    let ys = solid.slices(1);
    let fine = 1.4 * solid.cell;

    // The legs, from the shins up to where they meet.
    let shin = solid.level(1, low + 0.12 * tall);
    let mut feet: Vec<Blob> = big(&ys[shin].blobs, fine);
    // What hangs to the ground between them.
    let mut hems = Vec::new();
    if feet.len() > 2 {
        feet = standing(solid, low, tall);
        let x = feet.iter().map(|b| b.centre.x).sum::<f64>() / feet.len().max(1) as f64;
        let ground = &ys[..solid.level(1, low + 0.05 * tall)];
        hems.extend(ground.iter().flat_map(|s| &s.blobs).copied());
        hems.retain(|b| b.lo[1] < x && x < b.hi[1]);
    }
    feet.sort_by(|a, b| b.centre.x.total_cmp(&a.centre.x));
    let mut legs: Option<[Chain; 2]> = None;
    let mut crotch = low + 0.47 * tall;
    let mut trunk_from = solid.level(1, low + 0.3 * tall);
    let mut middle = feet.iter().map(|b| b.centre).sum::<DVec3>() / feet.len().max(1) as f64;
    if let [l, r] = feet[..] {
        let apart = l.centre - r.centre;
        if apart.z.abs() > apart.x.abs() {
            let toes = toward(solid, points, low, tall);
            found.problems.push(Problem {
                joints: vec!["*"],
                why: format!(
                    "its feet stand side by side along Z, so it faces {}: turn it to +Z with front: '{}'",
                    if toes.x > 0.0 { "+X" } else { "-X" },
                    if toes.x > 0.0 { "+x" } else { "-x" }
                ),
            });
            return found;
        }
        let mut pair = [Chain::default(), Chain::default()];
        for (chain, blob) in pair.iter_mut().zip([l, r]) {
            // Down to the ankle first, then up.
            let mut from = blob;
            let mut below = Vec::new();
            for level in (0..shin).rev() {
                let Some(next) = nearest(&ys[level].blobs, &from, solid.cell) else {
                    break;
                };
                below.push(next);
                from = next;
            }
            below.iter().rev().for_each(|b| chain.push(b));
            chain.push(&blob);
        }
        let mut now = [l, r];
        let most = solid.level(1, low + 0.75 * tall);
        for (level, slice) in ys.iter().enumerate().take(most).skip(shin + 1) {
            let next = now.map(|b| nearest(&slice.blobs, &b, solid.cell));
            let [Some(a), Some(b)] = next else { break };
            if a.centre == b.centre {
                crotch = solid.place(1, level);
                trunk_from = level;
                middle = a.centre;
                break;
            }
            pair[0].push(&a);
            pair[1].push(&b);
            now = [a, b];
        }
        if trunk_from > shin && crotch < low + 0.66 * tall && crotch > low + 0.12 * tall {
            legs = Some(pair);
        }
    }
    if legs.is_none() {
        if feet.len() > 2 {
            found.problems.push(Problem {
                joints: vec!["*"],
                why: format!(
                    "{} limbs reach the ground at {} up, where a person has two legs",
                    feet.len(),
                    metres(0.12 * tall)
                ),
            });
            return found;
        }
        let level = solid.level(1, low + 0.47 * tall);
        if let Some(b) = widest(&ys[level].blobs) {
            middle = b.centre;
            trunk_from = level;
        }
    }

    // The trunk, from there to the top of the head.
    let mut trunk = Chain::default();
    let mut widths = Vec::new();
    let mut at = middle;
    for slice in &ys[trunk_from..] {
        let near = slice
            .blobs
            .iter()
            .filter(|b| b.radius >= fine && (b.centre.x - at.x).abs() < 0.12 * tall)
            .max_by(|a, b| {
                let score = |b: &Blob| b.radius - 0.35 * b.centre.distance(at);
                score(a).total_cmp(&score(b))
            });
        let Some(b) = near else { continue };
        trunk.push(b);
        widths.push(b.hi[1] - b.lo[1]);
        at = b.centre;
    }
    if trunk.at.len() < 8 {
        found.problems.push(Problem {
            joints: vec!["hips", "spine", "chest", "upperChest", "neck", "head"],
            why: "no trunk rises above the legs".into(),
        });
        return found;
    }

    // The arms.
    let sides = ["left", "right"];
    let mut arms: [Option<Arm>; 2] = [None, None];
    for (k, side) in sides.iter().enumerate() {
        let sign = if k == 0 { 1.0 } else { -1.0 };
        let limb = arm(solid, &trunk, legs.as_ref(), middle.x, sign, crotch, tall);
        let names: Vec<String> = ["UpperArm", "LowerArm", "Hand"]
            .iter()
            .map(|b| format!("{side}{b}"))
            .collect();
        if names.iter().all(|n| given.contains_key(n)) {
            continue;
        }
        match limb {
            Some(a) => arms[k] = Some(a),
            None => found.problems.push(Problem {
                joints: found_names(&names),
                why: format!(
                    "no {side} arm stands apart from the body: between {} and {} every cross-section shows the arm and the body as one piece. Give {}, or generate it with the arms held away from the body",
                    metres(crotch - low),
                    metres(0.8 * tall),
                    names.join(", ")
                ),
            }),
        }
    }
    // Armour on one shoulder is no shoulder: the pair stands level.
    if let [Some(l), Some(r)] = &mut arms
        && (l.shoulder.y - r.shoulder.y).abs() > 0.04 * tall
    {
        let head = &trunk.at[trunk.at.len() * 4 / 5..];
        let x = head.iter().map(|p| p.x).sum::<f64>() / head.len() as f64;
        let off = |a: &Arm| (a.shoulder.y - (low + SHOULDER * tall)).abs();
        let (like, other, name) = if off(l) <= off(r) {
            (l, r, 1)
        } else {
            (r, l, 0)
        };
        found.notes.push(format!(
            "the {} shoulder measures {} up and the other {}: what covers it is no shoulder, so it mirrors the other",
            sides[name],
            metres(other.shoulder.y - low),
            metres(like.shoulder.y - low)
        ));
        other.shoulder = DVec3::new(2.0 * x - like.shoulder.x, like.shoulder.y, like.shoulder.z);
    }
    let shoulder_y = {
        let stated = ["leftUpperArm", "rightUpperArm"].map(|n| given.get(n).map(|p| p.y));
        let all: Vec<f64> = (0..2)
            .filter_map(|k| stated[k].or(arms[k].as_ref().map(|a| a.shoulder.y)))
            .collect();
        if all.is_empty() {
            low + SHOULDER * tall
        } else {
            all.iter().sum::<f64>() / all.len() as f64
        }
    };
    for (k, a) in arms.iter_mut().enumerate() {
        let Some(a) = a else { continue };
        let sign = if k == 0 { 1.0 } else { -1.0 };
        let shown = a.shoulder.distance(a.chain.at[0]) + a.chain.length();
        a.length = shown + fingertip(points, &a.chain, sign, 0.1 * tall);
        // A hand on the thigh, or in a pocket, ends the arm's own
        // cross-sections; the elbow shows, and the hand is on from there.
        let end = a.chain.at[a.chain.at.len() - 1];
        let before = a.chain.at[a.chain.at.len() * 7 / 8];
        let way = (end - before).normalize_or(DVec3::NEG_Y);
        let whole = REACH * (a.shoulder.y - low);
        let r = a.chain.radius[a.chain.radius.len() - 1];
        let past = end + way * 2.0 * r;
        let within = |c: &Chain, blob: &Blob| {
            // [`Blob::lo`] of a level cross-section is z, then x.
            c.at.iter().any(|p| {
                (p.y - past.y).abs() < solid.cell
                    && (blob.lo[0]..blob.hi[0]).contains(&p.z)
                    && (blob.lo[1]..blob.hi[1]).contains(&p.x)
            })
        };
        let body_past = solid.blob(1, past, solid.cell).is_some_and(|b| {
            let b = &solid.slices(1)[solid.level(1, past.y)].blobs[b];
            within(&trunk, b) || legs.iter().flatten().any(|l| within(l, b))
        });
        if way.y < -0.8 && body_past && shown < 0.95 * whole && shown > 0.6 * whole {
            a.chain.at.push(end + way * (whole - shown));
            a.chain.radius.push(r);
            a.length = whole;
            let side = sides[k];
            found.problems.push(Problem {
                joints: found_names(&[format!("{side}Hand")]),
                why: format!(
                    "the {side} hand is one piece with the {side} hip from {} up, so raising the arm would tear one from the other. Generate it with the arms held away from the body, or give {side}Hand to cut it free there all the same",
                    metres(end.y - low)
                ),
            });
        }
    }
    let body = (shoulder_y - low) / SHOULDER;
    // What a hand holds, or what an arm is stuck to, makes it no pair with
    // the other, or no arm's length.
    let lengths = [0, 1].map(|k| arms[k].as_ref().map(|a| a.length));
    if let [Some(l), Some(r)] = lengths {
        let (long, short) = if l > r { (0, 1) } else { (1, 0) };
        let fits = |v: f64| (ARM[0]..ARM[1]).contains(&(v / (shoulder_y - low)));
        let (a, b) = (l.max(r), l.min(r));
        if a > PAIR * b {
            if fits(b) {
                // Past the other hand's length is what this one holds.
                found.notes.push(format!(
                    "the {} arm goes on for {} past the {} one's {}: what is past it follows its hand",
                    sides[long],
                    metres(a - b),
                    sides[short],
                    metres(b)
                ));
                arms[long].as_mut().expect("measured").length = b;
            } else {
                found.problems.push(Problem {
                    joints: found_names(&[
                        format!("{}LowerArm", sides[long]),
                        format!("{}Hand", sides[long]),
                    ]),
                    why: format!(
                        "the {} arm measures {} and the {} one {}: a hand holds something or touches the body. Give {}Hand and {}LowerArm",
                        sides[long],
                        metres(a),
                        sides[short],
                        metres(b),
                        sides[long],
                        sides[long]
                    ),
                });
            }
        } else {
            for (k, v) in [l, r].into_iter().enumerate() {
                if !fits(v) {
                    let side = sides[k];
                    found.problems.push(Problem {
                        joints: found_names(&[format!("{side}LowerArm"), format!("{side}Hand")]),
                        why: format!(
                            "the {side} arm measures {} from a shoulder {} up, which is no arm's length: it holds something, or is one piece with the body past there. Give {side}LowerArm and {side}Hand",
                            metres(v),
                            metres(shoulder_y - low)
                        ),
                    });
                }
            }
        }
    }
    for (k, a) in arms.iter().enumerate() {
        let Some(a) = a else { continue };
        let mut line = a.chain.clone();
        line.at.insert(0, a.shoulder);
        line.radius.insert(0, a.chain.radius[0]);
        let whole = a.length;
        let mut wrist = WRIST;
        let mut least = f64::INFINITY;
        for i in 0..=20 {
            let s = 0.66 + 0.01 * f64::from(i);
            let (_, r) = line.along(s * whole);
            let off = (s - WRIST) / 0.1;
            let score = r * (1.0 + 0.25 * off * off);
            if score < least {
                (least, wrist) = (score, s);
            }
        }
        let hand = line.along(wrist * whole).0;
        let (elbow, r) = line.along(wrist * ELBOW / WRIST * whole);
        let elbow = bent(a.shoulder, elbow, hand, -DVec3::Z, r);
        let side = sides[k];
        found.set(&format!("{side}UpperArm"), a.shoulder);
        found.set(&format!("{side}LowerArm"), elbow);
        found.set(&format!("{side}Hand"), hand);
    }

    // The neck is the least of the trunk above the shoulders.
    let from = trunk.at.iter().position(|p| p.y > shoulder_y);
    let Some(from) = from.filter(|_| high - shoulder_y > 0.07 * body) else {
        found.problems.push(Problem {
            joints: vec!["neck", "head"],
            why: format!(
                "nothing rises above the shoulders, {} up: no head was found",
                metres(shoulder_y - low)
            ),
        });
        return found;
    };
    let to = (from + (trunk.at.len() - from) * 55 / 100).max(from + 1);
    let mut slim = from;
    for i in from..to {
        if trunk.radius[i] < trunk.radius[slim] - 1e-9 {
            slim = i;
        }
    }
    let neck_y = (trunk.at[slim].y - 0.03 * body).max(shoulder_y + 0.01 * body);
    let head_y = (trunk.at[slim].y + 0.012 * body).max(neck_y + 0.03 * body);
    let trunk_at = |y: f64| {
        let i = trunk
            .at
            .partition_point(|p| p.y < y)
            .min(trunk.at.len() - 1);
        let k = 4.min(i).min(trunk.at.len() - 1 - i);
        let near = &trunk.at[i - k..=i + k];
        let p = near.iter().sum::<DVec3>() / near.len() as f64;
        DVec3::new(p.x, y, p.z)
    };
    // A body leans and turns little: its joints lie on one line across.
    let x = trunk_at(head_y).x * 0.5 + trunk_at(crotch + 0.06 * body).x * 0.5;
    let on = |y: f64, back: f64| {
        let p = trunk_at(y);
        DVec3::new(x, y, p.z - back * body)
    };
    // The hips.
    let hip_y = if legs.is_some() {
        crotch + 0.055 * body
    } else {
        low + 0.53 * body
    };
    let hips = on(hip_y + 0.02 * body, 0.0);
    let neck = on(neck_y, 0.008);
    found.set("hips", hips);
    for (name, share) in [("spine", 0.2), ("chest", 0.45), ("upperChest", 0.7)] {
        found.set(name, on(hips.y + (neck.y - hips.y) * share, 0.012));
    }
    found.set("neck", neck);
    found.set("head", on(head_y, 0.004));
    for (k, a) in arms.iter().enumerate() {
        let Some(a) = a else { continue };
        let out = a.shoulder.x - x;
        found.set(
            &format!("{}Shoulder", sides[k]),
            DVec3::new(
                x + 0.2 * out,
                a.shoulder.y + 0.012 * body,
                0.5 * (a.shoulder.z + neck.z),
            ),
        );
    }

    let Some(legs) = legs else {
        // Under a skirt to the floor there is nothing to measure.
        found.notes.push(
            "no legs show below the clothes: hips, knees and feet are placed by proportion".into(),
        );
        for (k, side) in sides.iter().enumerate() {
            let sign = if k == 0 { 1.0 } else { -1.0 };
            let at = |y: f64, out: f64, z: f64| {
                DVec3::new(x + sign * out * body, low + y * body, hips.z + z * body)
            };
            found.set(&format!("{side}UpperLeg"), at(0.53, 0.052, 0.0));
            found.set(&format!("{side}LowerLeg"), at(0.285, 0.055, 0.008));
            found.set(&format!("{side}Foot"), at(0.045, 0.058, -0.012));
            found.set(&format!("{side}Toes"), at(0.012, 0.062, 0.07));
        }
        return found;
    };
    let mut heights = [0.0; 2];
    for (k, mut leg) in legs.into_iter().enumerate() {
        let side = sides[k];
        let sign = if k == 0 { 1.0 } else { -1.0 };
        // Where the foot stops reaching further forward than the shin does.
        let shins = leg.at.partition_point(|p| p.y < low + 0.11 * body);
        let shin = leg.middle(
            shins as f64 / leg.at.len() as f64,
            (shins as f64 + 8.0) / leg.at.len() as f64,
        );
        let reach = |i: usize| {
            let p = leg.at[i];
            points
                .iter()
                .filter(|q| {
                    (q.y - p.y).abs() < solid.cell
                        && (q.x - p.x).abs() < 3.0 * shin
                        && (q.x - middle.x) * sign > 0.0
                })
                .map(|q| q.distance(p))
                .fold(0.0, f64::max)
        };
        let mut ankle = shins;
        for i in (0..shins).rev() {
            if reach(i) > 2.1 * shin && leg.at[i].y < low + 0.09 * body {
                break;
            }
            ankle = i;
        }
        let ankle_y = leg.at[ankle.min(leg.at.len() - 1)]
            .y
            .clamp(low + 0.035 * body, low + 0.1 * body);
        leg.smooth();
        let on_leg = |y: f64| {
            let i = leg.at.partition_point(|p| p.y < y).min(leg.at.len() - 1);
            (leg.at[i], leg.radius[i])
        };
        let above = on_leg(ankle_y + 1.2 * shin).0;
        let foot = DVec3::new(above.x, ankle_y, above.z);
        // The thigh's line, carried on up into the pelvis.
        let top = crotch - 0.03 * body;
        let (a, b) = (on_leg(top).0, on_leg(top - 0.12 * body).0);
        let slope = (a - b) / (a.y - b.y).max(1e-6);
        let hip = a + slope * (hip_y - a.y);
        let out = ((hip.x - x) * sign).clamp(0.04 * body, 0.085 * body);
        let hip = DVec3::new(x + sign * out, hip_y, 0.5 * (hip.z + hips.z));
        let (knee, r) = on_leg(foot.y + 0.5 * (hip.y - foot.y));
        let knee = bent(hip, knee, foot, DVec3::Z, r);
        // The toes.
        let sole: Vec<DVec3> = points
            .iter()
            .copied()
            .filter(|p| {
                p.y < foot.y
                    && (p.x - middle.x) * sign > 0.0
                    && !hems.iter().any(|b| b.covers(p, solid.cell))
                    && p.with_y(0.0).distance(foot.with_y(0.0)) < 0.25 * body
            })
            .collect();
        let far = |p: &DVec3| (*p - foot).with_y(0.0).length();
        let tip = sole
            .iter()
            .copied()
            .max_by(|a, b| far(a).total_cmp(&far(b)))
            .unwrap_or(foot + DVec3::Z * 0.1 * body);
        let way = (tip - foot).with_y(0.0);
        if way.z < 0.2 * way.length() && k == 0 {
            found.problems.push(Problem {
                joints: vec!["*"],
                why: if way.z < -0.5 * way.length() {
                    "its toes point to -Z, so it faces away: turn it to +Z with front: '-z'".into()
                } else {
                    format!(
                        "its left foot points along ({:.1}, {:.1}) in x and z, not ahead to +Z: state front, the axis its toes point to",
                        way.x / way.length(),
                        way.z / way.length()
                    )
                },
            });
        }
        found.set(&format!("{side}UpperLeg"), hip);
        found.set(&format!("{side}LowerLeg"), knee);
        found.set(&format!("{side}Foot"), foot);
        found.set(
            &format!("{side}Toes"),
            DVec3::new(
                foot.x + 0.62 * way.x,
                low + 0.3 * (foot.y - low),
                foot.z + 0.62 * way.z,
            ),
        );
        heights[k] = hip.distance(knee) + knee.distance(foot);
    }
    if heights[0].max(heights[1]) > PAIR * heights[0].min(heights[1]) {
        found.problems.push(Problem {
            joints: vec!["leftLowerLeg", "leftFoot", "rightLowerLeg", "rightFoot"],
            why: format!(
                "the left leg measures {} and the right one {}: they are not a pair standing straight. Give the feet and the lower legs",
                metres(heights[0]),
                metres(heights[1])
            ),
        });
    }
    found
}

fn found_names(names: &[String]) -> Vec<&'static str> {
    names
        .iter()
        .filter_map(|n| og_anim::HUMAN_BONES.iter().copied().find(|b| b == n))
        .collect()
}

pub(super) fn big(blobs: &[Blob], fine: f64) -> Vec<Blob> {
    let most = blobs.iter().map(|b| b.radius).fold(0.0, f64::max);
    let real = |b: &&Blob| b.radius >= fine && b.radius > 0.4 * most;
    blobs.iter().filter(real).copied().collect()
}

fn widest(blobs: &[Blob]) -> Option<Blob> {
    blobs
        .iter()
        .copied()
        .max_by(|a, b| a.radius.total_cmp(&b.radius))
}

/// The blob that goes on from `from` in the next cross-section.
pub(super) fn nearest(blobs: &[Blob], from: &Blob, cell: f64) -> Option<Blob> {
    blobs
        .iter()
        .copied()
        .filter(|b| b.radius > 0.4 * from.radius && b.radius >= cell)
        .min_by(|a, b| (a.centre.distance(from.centre)).total_cmp(&b.centre.distance(from.centre)))
        .filter(|b| b.centre.distance(from.centre) < 0.8 * from.radius.max(b.radius) + 1.5 * cell)
}

/// One cross-section of the shins for each foot on the ground, where more
/// shows at their height than legs: hems and capes end above it or hang
/// between the feet, and a bare shin's bones and plates are one leg's, told
/// by the one that goes on highest.
pub(super) fn standing(solid: &Solid, low: f64, tall: f64) -> Vec<Blob> {
    let ys = solid.slices(1);
    let [ground, shin, knee] = [0.05, 0.12, 0.4].map(|h| solid.level(1, low + h * tall));
    let mut feet = big(&ys[ground].blobs, solid.cell);
    let across = |pick: fn(f64, f64) -> f64| feet.iter().map(|b| b.centre.x).reduce(pick);
    let (Some(right), Some(left)) = (across(f64::min), across(f64::max)) else {
        return feet;
    };
    let (middle, half) = ((left + right) / 2.0, (left - right) / 2.0);
    if feet.len() > 2 {
        feet.retain(|b| (b.centre.x - middle).abs() > half / 3.0);
    }
    let height = |from: &Blob| {
        let mut at = *from;
        let up = ys[shin + 1..knee].iter();
        up.map_while(|slice| {
            at = nearest(&slice.blobs, &at, solid.cell)?;
            Some(())
        })
        .count()
    };
    let shins: Vec<Blob> = (ys[shin].blobs.iter().copied())
        .filter(|b| b.radius >= solid.cell)
        .collect();
    let over = |foot: &Blob, b: &Blob| {
        let nearer = |f: &Blob| f.centre.distance(b.centre) < foot.centre.distance(b.centre);
        !feet.iter().any(nearer)
            // A blob bounds z, then x.
            && (0..2).all(|k| {
                let c = [b.centre.x, b.centre.z][k];
                let [f, r] = [[foot.centre.x, foot.centre.z][k], 0.06 * tall];
                (c - f).abs() < r.max(foot.hi[1 - k] - foot.lo[1 - k])
            })
    };
    let mut legs = Vec::new();
    for foot in &feet {
        let of = shins.iter().filter(|b| over(foot, b));
        let best = of.max_by(|a, b| {
            (height(a).cmp(&height(b))).then(a.radius.total_cmp(&b.radius))
        });
        legs.push(*best.unwrap_or(foot));
    }
    legs
}

/// Which way the feet's low flesh reaches from the shins above it.
fn toward(solid: &Solid, points: &[DVec3], low: f64, tall: f64) -> DVec3 {
    let feet: Vec<_> = points.iter().filter(|p| p.y < low + 0.03 * tall).collect();
    let foot = feet.iter().copied().sum::<DVec3>() / feet.len().max(1) as f64;
    let shins = big(
        &solid.slices(1)[solid.level(1, low + 0.12 * tall)].blobs,
        solid.cell,
    );
    foot - shins.iter().map(|b| b.centre).sum::<DVec3>() / shins.len().max(1) as f64
}

/// The longest limb on one side that is neither trunk nor leg: followed down
/// for an arm that hangs, inwards for one held out.
fn arm(
    solid: &Solid,
    trunk: &Chain,
    legs: Option<&[Chain; 2]>,
    middle: f64,
    sign: f64,
    crotch: f64,
    tall: f64,
) -> Option<Arm> {
    let fine = 1.4 * solid.cell;
    let taken = |b: &Blob| {
        let on = |c: &Chain| {
            c.at.iter().any(|p| {
                (p.y - b.centre.y).abs() < 0.5 * solid.cell && p.distance(b.centre) < 0.5 * b.radius
            })
        };
        on(trunk) || legs.is_some_and(|l| on(&l[0]) || on(&l[1]))
    };
    let mut best: Option<Chain> = None;
    let mut keep = |chain: Chain| {
        if best.as_ref().is_none_or(|b| chain.length() > b.length()) {
            best = Some(chain);
        }
    };
    let top = trunk.at[trunk.at.len() - 1].y;
    let ys = solid.slices(1);
    let mut live: Vec<Chain> = Vec::new();
    for level in (solid.level(1, crotch - 0.2 * tall)..=solid.level(1, top)).rev() {
        let blobs: Vec<Blob> = ys[level]
            .blobs
            .iter()
            .copied()
            .filter(|b| b.radius >= fine && (b.centre.x - middle) * sign > 0.0 && !taken(b))
            .collect();
        let mut used = vec![false; blobs.len()];
        let mut next = Vec::new();
        for mut chain in live {
            let last = Blob {
                centre: chain.at[chain.at.len() - 1],
                radius: chain.radius[chain.radius.len() - 1],
                area: 0.0,
                lo: [0.0; 2],
                hi: [0.0; 2],
            };
            let go = nearest(&blobs, &last, solid.cell)
                .and_then(|b| blobs.iter().position(|c| c.centre == b.centre))
                .filter(|&i| !used[i]);
            match go {
                Some(i) => {
                    used[i] = true;
                    chain.push(&blobs[i]);
                    next.push(chain);
                }
                None => keep(chain),
            }
        }
        for (b, _) in blobs.iter().zip(&used).filter(|(_, u)| !**u) {
            // An arm leaves the trunk between the waist and the neck.
            if b.centre.y > crotch + 0.4 * (top - crotch) - 0.1 * tall {
                let mut chain = Chain::default();
                chain.push(b);
                next.push(chain);
            }
        }
        live = next;
    }
    live.into_iter().for_each(&mut keep);

    let xs = solid.slices(0);
    let ends = if sign > 0.0 {
        (0..xs.len()).rev().collect::<Vec<_>>()
    } else {
        (0..xs.len()).collect()
    };
    let mut out = Chain::default();
    for level in ends {
        if (solid.place(0, level) - middle) * sign < 0.0 {
            break;
        }
        let blobs = xs[level]
            .blobs
            .iter()
            .copied()
            .filter(|b| b.radius >= fine && b.centre.y > crotch + 0.15 * tall);
        let next = if let (Some(&p), Some(&r)) = (out.at.last(), out.radius.last()) {
            let last = Blob {
                centre: p,
                radius: r,
                area: 0.0,
                lo: [0.0; 2],
                hi: [0.0; 2],
            };
            nearest(&blobs.collect::<Vec<_>>(), &last, solid.cell)
        } else {
            blobs.max_by(|a, b| a.radius.total_cmp(&b.radius))
        };
        let Some(b) = next else {
            // A finger that ends beside the hand; a limb's own end is far on.
            if out.length() > 0.16 * tall {
                break;
            }
            out = Chain::default();
            continue;
        };
        // The trunk's side: cross-sections grow at once, or stand as tall as
        // no arm is thick.
        if out.radius.len() > 8 && b.radius > 1.7 * out.middle(0.5, 1.0)
            || b.hi[0] - b.lo[0] > 0.16 * tall
        {
            break;
        }
        out.push(&b);
    }
    if out.at.len() > 1 {
        out.at.reverse();
        out.radius.reverse();
        keep(out);
    }
    let mut chain = best.filter(|c| c.length() > 0.16 * tall)?;
    chain.smooth();
    let r = chain.middle(0.05, 0.4);
    let n = chain.at.len();
    let mean = |a: usize, b: usize| {
        chain.at[a..b.max(a + 1)].iter().sum::<DVec3>() / (b.max(a + 1) - a) as f64
    };
    let start = mean(n / 20, n / 8);
    let up = (start - mean(n * 30 / 100, n * 42 / 100)).normalize_or(DVec3::Y);
    let head = chain.at[0];
    let across = up.x.abs() > 0.85;
    let seam = if across { head.x } else { head.x - sign * r };
    let goal = seam - sign * 0.15 * r;
    let mut shoulder = head;
    let step = 0.5 * solid.cell;
    while shoulder.distance(head) < 0.16 * tall
        && (shoulder.x - goal) * sign > 0.0
        && solid.reach(shoulder, up, 2.0 * r) > 1.1 * r
    {
        shoulder += up * step;
    }
    Some(Arm {
        chain,
        shoulder,
        length: 0.0,
    })
}

/// How far the surface goes on past a chain's end, up to `most`: fingers
/// thinner than a cell.
fn fingertip(points: &[DVec3], chain: &Chain, sign: f64, most: f64) -> f64 {
    let n = chain.at.len();
    let end = chain.at[n - 1];
    let way = (end - chain.at[n - 1 - (n / 8).max(1).min(n - 1)]).normalize_or_zero();
    let r = chain.middle(0.7, 1.0);
    let mut heights: Vec<f64> = points
        .iter()
        .filter(|p| (p.x - end.x) * sign > -3.0 * r)
        .filter_map(|p| {
            let t = (*p - end).dot(way);
            let off = (*p - end - way * t).length();
            (t > 0.0 && off < 2.2 * r + 0.3 * t).then_some(t)
        })
        .collect();
    heights.sort_by(f64::total_cmp);
    // As far as the surface goes on without a gap.
    let mut reach = 0.0;
    for t in heights {
        if t - reach > 0.5 * r || t > most {
            break;
        }
        reach = t;
    }
    reach
}

/// A middle joint on the plane its limb bends in, never quite straight, so
/// every solver bends it the way a person does. A limb measured well bent
/// keeps its own plane.
pub(super) fn bent(a: DVec3, joint: DVec3, c: DVec3, way: DVec3, thick: f64) -> DVec3 {
    let line = (c - a).normalize_or(DVec3::NEG_Y);
    let on = a + line * (joint - a).dot(line);
    let off = joint - on;
    let way = (way - line * way.dot(line)).normalize_or(DVec3::Z);
    let bend = off.dot(way);
    let least = 0.012 * a.distance(c);
    if (off - way * bend).length() > 1.2 * thick && bend > least {
        return joint;
    }
    on + way * bend.max(least)
}
