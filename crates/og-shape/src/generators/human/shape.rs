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

/// The mode weights of `h`. Height moves the skeleton along the proportions
/// that go with it. Sex and weight set the build, and girths pull it, each
/// mode paying for how far it goes.
pub(super) fn coefficients(m: &Model, h: &Human) -> Vec<f64> {
    let mut c = vec![0.0; SKELETON];
    let mut build = vec![0.0; BODY];
    build[0] = 1.6 * h.weight - 0.25 * h.sex;
    build[1] = 1.5 * h.sex;
    c.extend_from_slice(&build);
    // A named face takes them itself, before it is laid.
    if h.face.is_none() {
        c.extend_from_slice(&features(h));
    }
    stretch(m, h.height, &mut c);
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
        let g = measure::girths(m, &m.positions(&c), &m.joints(&c));
        let mut r = want - DVec4::new(g.bust, g.waist, g.hip, g.thigh);
        for i in 0..BODY {
            r += slope(i) * (c[SKELETON + i] - build[i]);
        }
        let pull = inverse * (r * w);
        for i in 0..BODY {
            c[SKELETON + i] = (build[i] + (slope(i) * w).dot(pull)).clamp(-REACH, REACH);
        }
        stretch(m, h.height, &mut c);
    }
    c
}

/// Grows the skeleton until the body stands `height` tall: its flesh has a
/// share in that too.
fn stretch(m: &Model, height: f64, c: &mut [f64]) {
    let (low, top) = m
        .positions(c)
        .iter()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), p| {
            (a.min(p.y), b.max(p.y))
        });
    for (c, t) in c.iter_mut().zip(&m.tall) {
        *c += t * (height - (top - low));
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
