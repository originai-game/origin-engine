//! Controls to a body: the mode weights they ask for, the face laid over the
//! head and the arms' rest.
use super::measure;
use super::model::{BODY, FACE, SKELETON};
use super::{Human, Model};
use glam::{DMat3, DMat4, DVec3, DVec4};
use og_core::math::double::{ln, sin_cos};
use og_core::rng::Rng;

/// How closely a girth is met against how far the build may stray, metres.
const GIRTH_TOLERANCE: f64 = 0.02;
/// The build that a sex and a weight ask for: body modes, each a plane in
/// [1, sex, weight, sex * weight].
///
/// They were fitted to half of ANSUR II (US Army, 2012; 4082 men and 1986
/// women), whose other half they were judged by: girth, depth and breadth of
/// the waist, girth of the seat and the thigh, and body mass index, held to a
/// smooth change that leaves the chest alone. Weight 0 is that survey's mean
/// woman (index 25.5) and a man leaner than its mean (24.4, not 27.7); -1 and
/// 1 are its thin and heavy ends (19 and 34; 18 and 31). Soldiers have
/// narrower waists than most people of their index.
#[rustfmt::skip]
const BUILD: [(usize, [f64; 4]); 16] = [
    (0, [-0.09, -0.37, 1.3, -0.09]),
    (1, [-0.33, 1.55, 0.24, 0.2]),
    (3, [0.06, 0.18, 0.39, -0.04]),
    (4, [0.26, 0.03, 1.08, 0.16]),
    (5, [0.19, -0.04, 0.76, 0.08]),
    (6, [0.04, 0.04, 0.4, 0.04]),
    (7, [0.12, 0.09, 0.54, -0.06]),
    (10, [-0.57, 0.18, -0.05, 0.06]),
    (13, [-0.36, -0.16, -0.25, 0.15]),
    (14, [0.39, 0.03, 0.2, -0.09]),
    (15, [-0.21, 0.09, -0.21, 0.04]),
    (17, [-0.01, 0.27, 0.1, -0.24]),
    (18, [0.3, 0.22, 0.39, -0.07]),
    (24, [0.33, 0.09, 0.39, -0.11]),
    (27, [0.12, -0.17, -0.33, 0.0]),
    (28, [0.35, 0.17, 0.33, -0.12]),
];
/// How far apart the shoulders' joints lie, a share of the height, over the
/// same terms: the survey's acromia by the ratio of the two on the model's
/// own mean person. The model's modes leave them where they are.
const SHOULDERS: [f64; 4] = [0.2015, -0.0042, 0.0046, -0.0013];
/// The skeleton modes that lengthen the collarbones, and all they carry.
const COLLARBONES: [usize; 2] = [6, 30];
/// Flesh on the outside of the shoulder, metres at weight 0 and more per unit
/// of weight. The survey's breadth across the deltoids asks half as much
/// again of the heaviest, which would stand out as a knob: some of theirs is
/// the arm that the trunk pushes out.
const DELTOID: (f64, f64) = (0.008, 0.014);

/// No body mode leaves this many deviations: past it nobody was measured.
const REACH: f64 = 3.0;
/// Nor does a drawn one of the face pass this many.
const DRAWN: f64 = 2.5;

/// The weight of each mode of the face, as people's fall.
fn features(h: &Human) -> [f64; FACE] {
    let Some(f) = h.features else {
        return [0.0; FACE];
    };
    let mut r = Rng::new(f.seed).fork("features");
    core::array::from_fn(|_| {
        let far = (-2.0 * ln(1.0 - r.next_f64())).sqrt();
        let (_, c) = sin_cos(core::f64::consts::TAU * r.next_f64());
        (far * c).clamp(-DRAWN, DRAWN) * f.strength
    })
}

/// Moves a named face's vertices by the features `h` asks for.
pub(super) fn move_features(m: &Model, h: &Human, face: &mut [DVec3]) {
    let mut moved = vec![DVec3::ZERO; m.template.len()];
    for (i, w) in features(h).into_iter().enumerate() {
        m.modes.add(SKELETON + BODY + i, w, &mut moved);
    }
    for (p, &i) in face.iter_mut().zip(&m.head) {
        *p += moved[i as usize];
    }
}

/// What sex and weight ask for by a rule's terms.
fn asked(h: &Human, [one, sex, weight, both]: [f64; 4]) -> f64 {
    one + sex * h.sex + weight * h.weight + both * h.sex * h.weight
}

/// The mode weights of `h`. Height moves the skeleton along the proportions
/// that go with it. Sex and weight set the build, and girths pull it, each
/// mode paying for how far it goes.
pub(super) fn coefficients(m: &Model, h: &Human) -> Vec<f64> {
    let mut c = vec![0.0; SKELETON];
    let mut build = vec![0.0; BODY];
    for (mode, terms) in BUILD {
        build[mode] = asked(h, terms);
    }
    c.extend_from_slice(&build);
    // A named face takes them itself, before it is laid.
    if h.face.is_none() {
        c.extend_from_slice(&features(h));
    }
    stretch(m, h, &mut c);
    let Some(want) = h.girths else { return c };
    let want = DVec4::new(want.bust, want.waist, want.hip, want.thigh);
    let slope = |i: usize| DVec4::from_array(core::array::from_fn(|g| m.girth_slopes[g][i]));
    let w = 1.0 / GIRTH_TOLERANCE;
    let mut gram = DMat4::IDENTITY;
    for i in 0..BODY {
        let a = slope(i) * w;
        gram += DMat4::from_cols(a * a.x, a * a.y, a * a.z, a * a.w);
    }
    let inverse = gram.inverse();
    for _ in 0..8 {
        let joints = m.joints(&c);
        let g = measure::girths(m, &body(m, h, &c, &joints), &joints);
        let mut r = want - DVec4::new(g.bust, g.waist, g.hip, g.thigh);
        for i in 0..BODY {
            r += slope(i) * (c[SKELETON + i] - build[i]);
        }
        let pull = inverse * (r * w);
        for i in 0..BODY {
            c[SKELETON + i] = (build[i] + (slope(i) * w).dot(pull)).clamp(-REACH, REACH);
        }
        stretch(m, h, &mut c);
    }
    c
}

/// Grows the skeleton until the body stands `height` tall: its flesh has a
/// share in that too. Then the shoulders' joints go as far apart as its build
/// has them.
fn stretch(m: &Model, h: &Human, c: &mut [f64]) {
    let (low, top) = m
        .positions(c)
        .iter()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), p| {
            (a.min(p.y), b.max(p.y))
        });
    for (c, t) in c.iter_mut().zip(&m.tall) {
        *c += t * (h.height - (top - low));
    }
    let arms = ["left_arm", "right_arm"].map(|n| m.joint(n));
    let apart = |of: &[DVec3]| of[arms[0]].x - of[arms[1]].x;
    // ANSUR II biacromial breadth: fit breadth to stature and mass per sex,
    // then take p2 and p98 of (observed / fitted - 1). Use relative errors
    // because joint centres lie inside the measured shoulder tips.
    let spread = if h.shoulders < 0.0 {
        0.08170 + 0.00721 * h.sex
    } else {
        0.07619 + 0.00459 * h.sex
    };
    let span = asked(h, SHOULDERS) * h.height * (1.0 + spread * h.shoulders);
    let more = span - apart(&m.joints(c));
    let each = |mode: usize| apart(&m.joint_modes[mode * m.joint_names.len()..]);
    let gain: f64 = COLLARBONES.map(each).iter().sum();
    for mode in COLLARBONES {
        c[mode] += more / gain;
    }
}

/// A smooth rise from 0 to 1, with flat ends.
fn ease(x: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// Artistic relief, in metres at average height. Work on the skin before
/// fitting the tape, cutting garments and computing their surface normals.
pub(super) fn body(m: &Model, h: &Human, c: &[f64], joints: &[DVec3]) -> Vec<DVec3> {
    let mut positions = m.positions(c);
    let old = ease((h.age - 0.2) / 0.8);
    if old == 0.0 && h.muscle == 0.0 {
        return positions;
    }
    let scale = h.height / 1.7;
    let power = h.muscle * if h.muscle < 0.0 { 0.55 } else { 1.0 };
    let upper = power - power.max(0.0) * (1.0 + h.sex) * 0.21;
    let belly = |x: f64, centre: f64, radius: f64| ease(1.0 - ((x - centre) / radius).abs());
    let chest = joints[m.joint("spine_3")];
    let waist = joints[m.joint("spine_1")];
    let sides = ["right", "left"].map(|side| {
        let joint = |name: &str| m.joint(&format!("{side}_{name}"));
        let arm = joint("arm");
        let leg = joint("leg");
        let shares: Vec<_> = m
            .rig_controls
            .iter()
            .map(|&j| (m.under(j, arm), m.under(j, leg)))
            .collect();
        (
            [
                arm,
                joint("elbow"),
                joint("hand"),
                leg,
                joint("knee"),
                joint("foot"),
            ]
            .map(|i| joints[i]),
            shares,
        )
    });
    for ((p, bones), weights) in positions.iter_mut().zip(&m.bones).zip(&m.weights) {
        let ([shoulder, elbow, wrist, hip, knee, ankle], shares) = &sides[usize::from(p.x > 0.0)];
        let (mut arm, mut leg) = (0.0, 0.0);
        for (b, w) in bones.iter().zip(weights) {
            let (a, l) = shares[*b as usize];
            if a {
                arm += f64::from(*w);
            }
            if l {
                leg += f64::from(*w);
            }
        }
        let mut delta = DVec3::ZERO;
        // Each belly tapers at its tendons. The different peaks on opposing
        // sides keep the limbs from turning into uniformly inflated tubes.
        let radial = |a: &DVec3, b: &DVec3| {
            let axis = *b - *a;
            let t = (*p - *a).dot(axis) / axis.length_squared();
            (t, (*p - *a - axis * t).normalize_or_zero())
        };
        let (t, n) = radial(shoulder, elbow);
        let outer = (n.x * p.x.signum() + n.y).clamp(0.0, 1.0);
        // The deltoid starts on the collarbone, before the arm has any
        // skinning weight. Carry its top and front across that joint.
        if upper > 0.0 {
            let local = (*p - *shoulder) / scale;
            let cap = ease((t + 0.44) / 0.52)
                * ease((0.62 - t) / 0.49)
                * ease((local.y + 0.12) / 0.10)
                * ease((0.19 - local.length()) / 0.09);
            delta += DVec3::new(n.x * outer, n.y.max(0.0), n.z * 0.75) * (upper * 0.014 * cap);
        } else {
            delta += n * arm * power * 0.023 * belly(t, 0.18, 0.30) * outer;
        }
        if arm > 0.0 {
            let biceps = belly(t, 0.61, 0.36) * (0.5 + 0.5 * n.z);
            let triceps = belly(t, 0.47, 0.45) * (0.5 - 0.5 * n.z);
            delta += n * arm * upper * (0.021 * biceps + 0.018 * triceps);
            delta.y -= arm * old * 0.014 * belly(t, 0.48, 0.45) * (1.0 - outer);
            let (t, n) = radial(elbow, wrist);
            delta += n * arm * upper * 0.011 * belly(t, 0.28, 0.5);
        }
        if leg > 0.0 {
            let (t, n) = radial(hip, knee);
            let outer = (n.x * p.x.signum()).max(0.0);
            delta += n
                * leg
                * power
                * (0.019 * belly(t, 0.46, 0.53) * outer
                    + 0.021 * belly(t, 0.55, 0.46) * n.z.max(0.0)
                    + 0.012 * belly(t, 0.35, 0.42) * (-n.z).max(0.0));
            let (t, n) = radial(knee, ankle);
            delta += n * leg * power * 0.016 * belly(t, 0.33, 0.4) * (0.7 - 0.3 * n.z);
        }
        let trunk = 1.0 - (arm + leg).min(1.0);
        let q = (*p - chest) / scale;
        let front = ease(q.z / 0.085);
        let pec = belly(q.x.abs(), 0.087, 0.095) * belly(q.y, 0.068, 0.105) * front;
        let breast = if upper > 0.0 {
            // A broad sheet from sternum to shoulder, with a level lower edge.
            let across = ease(q.x.abs() / 0.05) * ease((0.22 - q.x.abs()) / 0.105);
            let height = ease((q.y + 0.04) / 0.09) * ease((0.20 - q.y) / 0.105);
            upper * 0.020 * across * height * front
        } else {
            power * 0.028 * pec
        };
        let lat = belly(q.y, 0.01, 0.19) * ease((q.x.abs() - 0.06) / 0.09) * (1.0 - front);
        let mid = belly((p.y - waist.y) / scale, 0.04, 0.18);
        delta.z +=
            trunk * (breast - power * 0.014 * (lat + mid * front) + old * 0.024 * mid * front);
        delta.x += trunk
            * p.x.signum()
            * (power * (0.025 * lat - 0.012 * mid) + 0.009 * old * mid)
            * ease(q.x.abs() / 0.09);
        delta.y -= trunk * old * (0.023 * pec + 0.015 * mid * front);
        *p += delta * scale;
    }
    positions
}

/// Carry arms and head rigidly with the rounded upper spine. The forward
/// offsets are an appearance control, not a fit to ages in the Army survey.
pub(super) fn posture(m: &Model, h: &Human, positions: &mut [DVec3], joints: &mut [DVec3]) {
    let old = ease((h.age - 0.2) / 0.8);
    if old == 0.0 {
        return;
    }
    let chest = joints[m.joint("spine_3")].y;
    let neck = joints[m.joint("neck")].y;
    let arms = [m.joint("left_shoulder"), m.joint("right_shoulder")];
    let carried = |j| arms.iter().any(|&a| m.under(j, a));
    let shift = |y: f64, arm: f64| {
        let t = (y - chest) / (neck - chest);
        let spine = 0.069 * ease((t + 0.05) / 1.36) - 0.013 * ease(t + 1.0);
        old * h.height / 1.7 * (spine * (1.0 - arm) + 0.031 * arm)
    };
    let held: Vec<_> = m.rig_controls.iter().map(|&j| carried(j)).collect();
    for ((p, b), w) in positions.iter_mut().zip(&m.bones).zip(&m.weights) {
        let arm = (0..4)
            .filter(|&k| held[b[k] as usize])
            .map(|k| f64::from(w[k]))
            .sum();
        p.z += shift(p.y, arm);
    }
    for (i, p) in joints.iter_mut().enumerate() {
        p.z += shift(p.y, if carried(i) { 1.0 } else { 0.0 });
    }
}

/// The rotation that best turns `a` onto `b`, given their correlation
/// (sum of b aᵀ): Newton's iteration to the nearest orthogonal matrix.
fn nearest_rotation(correlation: DMat3) -> Option<DMat3> {
    let mut r = correlation
        * (1.0 / correlation.determinant().abs().max(1e-300))
            .sqrt()
            .min(1e9);
    for _ in 0..64 {
        let next = (r + r.inverse().transpose()) * 0.5;
        let moved = (0..3)
            .map(|i| (next.col(i) - r.col(i)).length_squared())
            .sum::<f64>();
        r = next;
        if moved < 1e-28 {
            break;
        }
    }
    (r.is_finite() && r.determinant() > 0.0).then_some(r)
}

/// How much of a head laid over the body's shows at each of the head's
/// vertices: nothing below the neck, fading in above it. The head's patch
/// reaches out over the shoulders, higher than the neck's root; they stay the
/// body's, as far as the neck does not move them.
fn above_neck(m: &Model, positions: &[DVec3], joints: &[DVec3]) -> Vec<f64> {
    let neck = m.joint("neck");
    let carried: Vec<bool> = m.rig_controls.iter().map(|&c| m.under(c, neck)).collect();
    let each = m.head.iter().map(|&i| {
        let i = i as usize;
        let share: f64 = (0..4)
            .filter(|&k| carried[m.bones[i][k] as usize])
            .map(|k| f64::from(m.weights[i][k]))
            .sum();
        let w = ((positions[i].y - (joints[neck].y - 0.015)) / 0.085).clamp(0.0, 1.0);
        w * w * (3.0 - 2.0 * w) * share
    });
    each.collect()
}

/// The eyes' joints move to where the eyes are.
fn seat_eyes(m: &Model, positions: &[DVec3], joints: &mut [DVec3]) {
    for side in ["left_eye", "right_eye"] {
        let mask = m.groups.mask(side) | m.groups.mask("eye_exteriors");
        let (mut sum, mut n) = (DVec3::ZERO, 0.0);
        for (p, b) in positions.iter().zip(&m.groups.bits) {
            if b & mask == mask {
                sum += *p;
                n += 1.0;
            }
        }
        if n > 0.0 {
            joints[m.joint(side)] = sum / n;
        }
    }
}

/// Gives the head what sets women's and men's faces apart. The body's modes
/// only shrink it and draw the mouth back.
pub(super) fn sex_face(m: &Model, h: &Human, positions: &mut [DVec3], joints: &mut [DVec3]) {
    let mut by = vec![DVec3::ZERO; m.head.len()];
    m.woman.add(0, h.sex, &mut by);
    let shows = above_neck(m, positions, joints);
    for ((&at, d), w) in m.head.iter().zip(by).zip(shows) {
        positions[at as usize] += d * w;
    }
    seat_eyes(m, positions, joints);
}

/// Lays `face` over the body's head: turned and barely scaled to fit it,
/// then faded into the neck. The eyes' joints move to its eyes. Answers how
/// a displacement of the face turns with it.
pub(super) fn lay_face(
    m: &Model,
    face: &[DVec3],
    positions: &mut [DVec3],
    joints: &mut [DVec3],
) -> Result<DMat3, String> {
    let own: Vec<DVec3> = m.head.iter().map(|&i| positions[i as usize]).collect();
    let skin = m.head_groups.mask("skin_exterior");
    let above = joints[m.joint("head")].y;
    let fit: Vec<usize> = (0..own.len())
        .filter(|&i| m.head_groups.bits[i] & skin != 0 && own[i].y > above)
        .collect();
    let mean = |p: &[DVec3]| fit.iter().map(|&i| p[i]).sum::<DVec3>() / fit.len() as f64;
    let (from, to) = (mean(face), mean(&own));
    let mut correlation = DMat3::ZERO;
    let mut spread = 0.0;
    for &i in &fit {
        let (a, b) = (face[i] - from, own[i] - to);
        correlation += DMat3::from_cols(b * a.x, b * a.y, b * a.z);
        spread += a.length_squared();
    }
    let turn = nearest_rotation(correlation).ok_or("the face has no shape to lay")?;
    let scaled = turn.transpose() * correlation;
    let scale = ((scaled.x_axis.x + scaled.y_axis.y + scaled.z_axis.z) / spread).clamp(0.93, 1.03);
    let turn = turn * scale;
    let shows = above_neck(m, positions, joints);
    for (((&at, own), f), w) in m.head.iter().zip(&own).zip(face).zip(shows) {
        positions[at as usize] = *own + (turn * (*f - from) + to - *own) * w;
    }
    seat_eyes(m, positions, joints);
    Ok(turn)
}

/// Gives the shoulders the flesh of their weight, outwards from the arm's bone:
/// none on top of the joint, most over the deltoid, none at the elbow.
pub(super) fn flesh_shoulders(m: &Model, weight: f64, positions: &mut [DVec3], joints: &[DVec3]) {
    let more = DELTOID.0 + DELTOID.1 * weight;
    for (side, out) in [("left", 1.0), ("right", -1.0)] {
        let at = |joint: &str| m.joint(&format!("{side}_{joint}"));
        let (top, shoulder, elbow) = (at("shoulder"), joints[at("arm")], joints[at("elbow")]);
        let length = shoulder.distance(elbow);
        let bone = (elbow - shoulder) / length;
        let carried: Vec<bool> = m.rig_controls.iter().map(|&c| m.under(c, top)).collect();
        for ((p, b), w) in positions.iter_mut().zip(&m.bones).zip(&m.weights) {
            let share: f64 = (0..4)
                .filter(|&k| carried[b[k] as usize])
                .map(|k| f64::from(w[k]))
                .sum();
            let along = (*p - shoulder).dot(bone);
            let away = (*p - shoulder - bone * along).normalize_or_zero();
            let outer = (away.x * out).clamp(0.0, 1.0);
            let over =
                ease((along + 0.05) / 0.13) * (1.0 - ease((along - 0.08) / (0.95 * length - 0.08)));
            *p += away * (more * share * over * outer * (2.0 - outer));
        }
    }
}

/// The scans stand with shoulders shrugged by their raised arms: each
/// collarbone turns down by this, and all it carries.
const SHRUG: f64 = 9.0;

pub(super) fn lower_shoulders(m: &Model, positions: &mut [DVec3], joints: &mut [DVec3]) {
    for (side, sign) in [("left_shoulder", -1.0), ("right_shoulder", 1.0)] {
        let top = m.joint(side);
        let (s, c) = sin_cos(og_core::math::double::to_radians(SHRUG) * sign);
        let turn = |p: DVec3| DVec3::new(c * p.x - s * p.y, s * p.x + c * p.y, p.z);
        let at = joints[top];
        let carried: Vec<bool> = m.rig_controls.iter().map(|&c| m.under(c, top)).collect();
        for ((p, b), w) in positions.iter_mut().zip(&m.bones).zip(&m.weights) {
            let share: f64 = (0..4)
                .filter(|&k| carried[b[k] as usize])
                .map(|k| f64::from(w[k]))
                .sum();
            *p += (turn(*p - at) + at - *p) * share;
        }
        for (i, p) in joints.iter_mut().enumerate() {
            if i != top && m.under(i, top) {
                *p = turn(*p - at) + at;
            }
        }
    }
}
