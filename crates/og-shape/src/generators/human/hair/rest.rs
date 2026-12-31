//! What hanging hair rests on: capsules inside the head, the ears, the neck,
//! the shoulders and the upper back, as wide as each is on this person.
use super::super::Grown;
use super::head::Head;
use glam::DVec3;

/// A capsule in the space of `bone`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Contact {
    pub bone: &'static str,
    pub a: DVec3,
    pub b: DVec3,
    pub radius: f64,
}

/// What a slice across the person measures, left and right alike.
struct Slice {
    /// Half its width.
    half: f64,
    back: f64,
    /// Its front beside the nose.
    front: f64,
}

fn slice(points: &[DVec3], y: f64, keep: impl Fn(&DVec3) -> bool) -> Option<Slice> {
    let near = || (points.iter()).filter(|p| (p.y - y).abs() < 0.012 && keep(p));
    let half = near().fold(0.0f64, |w, p| w.max(p.x.abs()));
    let back = near().fold(f64::MAX, |z, p| z.min(p.z));
    let front = near()
        .filter(|p| p.x.abs() > 0.35 * half)
        .fold(f64::MIN, |z, p| z.max(p.z));
    (half > 0.0 && front > back).then_some(Slice { half, back, front })
}

pub(super) fn contacts(head: &Head, on: &Grown) -> Vec<Contact> {
    let find = |name: &str| on.bones.iter().find(|b| b.name == name).map(|b| b.head);
    let (Some(origin), Some(neck), Some(chest), Some(arm)) = (
        find("head"),
        find("neck"),
        find("upperChest"),
        find("leftUpperArm"),
    ) else {
        return Vec::new();
    };
    let (skin, all) = head.points();
    let mut out = Vec::new();
    // From a point in the head's space to one in the bone's.
    let mut add = |bone: &'static str, at: DVec3, a: DVec3, b: DVec3, radius: f64| {
        let to = origin - at;
        out.push(Contact {
            bone,
            a: a + to,
            b: b + to,
            radius,
        });
    };
    let along_z = |s: &Slice, y: f64, radius: f64| {
        let middle = (s.back + s.front) / 2.0;
        let back = (s.back + radius).min(middle);
        let front = (s.front - radius).max(middle);
        [DVec3::new(0.0, y, back), DVec3::new(0.0, y, front)]
    };
    // Below the chin the front falls back to the neck.
    let nose = slice(skin, head.eyes.y - 0.03, |_| true).map_or(0.0, |s| s.front);
    let chin = (0..40)
        .map(|k| head.eyes.y - 0.03 - 0.005 * f64::from(k))
        .find(|&y| slice(skin, y, |_| true).is_none_or(|s| s.front < 0.72 * nose))
        .unwrap_or(2.0 * head.eyes.y - head.high.y);
    // Rounder than the head at its corners, a contact stays under its skin.
    let within = |a: DVec3, b: DVec3, most: f64| {
        let way = b - a;
        head.crust().fold(most, |r, p| {
            let along = (p - a).dot(way) / way.length_squared().max(1e-12);
            r.min(p.distance(a + way * along.clamp(0.0, 1.0)))
        })
    };
    // An ear is wider than the head it is on, and has its own.
    let beside = head.ear.z + 0.02;
    let behind = head.ear.z - 0.055;
    let ears = |y: f64| y > head.ear.y - 0.08 && y < head.ear.y + 0.04;
    let wide = |y: f64, z: f64| {
        (skin.iter())
            .filter(|p| (p.y - y).abs() < 0.012 && (p.z - z).abs() < 0.015)
            .filter(|p| !ears(y) || p.z > beside || p.z < behind)
            .fold(0.0f64, |w, p| w.max(p.x.abs()))
    };
    // Down the middle of the skull.
    for k in 1..4 {
        let y = chin + 0.045 + (head.high.y - 0.07 - chin - 0.045) * f64::from(k) / 3.0;
        let Some(s) = slice(skin, y, |p| !ears(y) || p.z > beside || p.z < behind) else {
            continue;
        };
        let radius = s.half.min(y - chin).min(head.high.y - y);
        let [a, b] = along_z(&s, y, radius.min((s.front - s.back) / 2.0));
        add("head", origin, a, b, within(a, b, radius));
    }
    // Along the jaw.
    let (y, radius) = (chin + 0.035, 0.03);
    if let Some(s) = slice(skin, y, |_| true) {
        let [a, b] = along_z(&s, y, radius);
        let at = |p: DVec3, side: f64| p + DVec3::X * (side * (wide(y, p.z) - radius).max(0.0));
        for side in [1.0, -1.0] {
            add("head", origin, at(a, side), at(b, side), radius);
        }
    }
    // Where the skull is wider than it is round: over the ears, as far to the
    // back and the temples as they fit.
    let (y, radius) = (head.ear.y + 0.045, 0.045);
    if let Some(s) = slice(skin, y, |_| true) {
        let x = s.half - radius;
        let fits = |z: f64| {
            let at = DVec3::new(x, y, z);
            within(at, at, radius) > radius - 0.002
        };
        let steps = ((s.front - s.back) / 0.004) as u32;
        let held = (0..=steps)
            .map(|k| s.back + 0.004 * f64::from(k))
            .filter(|z| fits(*z));
        let (from, to) = held.fold((f64::MAX, f64::MIN), |(a, b), z| (a.min(z), b.max(z)));
        if from <= to {
            for side in [1.0, -1.0] {
                let at = |z: f64| DVec3::new(x * side, y, z);
                add("head", origin, at(from), at(to), radius);
            }
        }
    }
    const EAR: f64 = 0.024;
    for side in [1.0, -1.0] {
        let tip = (skin.iter())
            .filter(|p| p.y > head.ear.y - 0.07 && p.y < head.ear.y + 0.01)
            .max_by(|a, b| (a.x * side).total_cmp(&(b.x * side)));
        if let Some(tip) = tip {
            let at = *tip - DVec3::X * (side * EAR);
            add("head", origin, at, at, EAR);
        }
    }
    if let Some(s) = slice(skin, -0.06, |_| true) {
        let radius = s.half.min((s.front - s.back) / 2.0);
        let z = s.back + radius;
        let at = |y: f64| DVec3::new(0.0, y, z);
        add("neck", neck, at(-0.11), at(-0.02), radius);
    }
    let arm = arm - origin;
    let over = (all.iter())
        .filter(|p| (p.x.abs() - 0.6 * arm.x.abs()).abs() < 0.012)
        .fold(f64::MIN, |y, p| y.max(p.y));
    // From the neck's foot down to each arm.
    let foot = DVec3::new(0.0, neck.y - origin.y, arm.z);
    let radius = (over - foot.lerp(arm, 0.6).y).clamp(0.03, 0.08);
    for side in [1.0, -1.0] {
        let end = DVec3::new(arm.x * side, arm.y, arm.z);
        add("upperChest", chest, foot, end, radius);
    }
    let y = neck.y - origin.y - 0.12;
    if let Some(s) = slice(all, y, |p| p.x.abs() < 0.03) {
        let radius = (s.front - s.back) / 2.0;
        let at = |x: f64| DVec3::new(x, y, s.back + radius);
        let x = (arm.x.abs() - radius).max(0.0);
        add("upperChest", chest, at(-x), at(x), radius);
    }
    out
}
