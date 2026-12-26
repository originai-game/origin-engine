//! What touches in a face, for anyone's proportions: eyelids clear the eye
//! and close over it, the tongue lies inside the lower teeth, lips and cheeks
//! slide over teeth and gums, and the mouth's lining stays under the skin.
//!
//! The model shapes each surface on its own, so mixed proportions run them
//! through each other. Every rule measures the surfaces it parts, at rest and
//! in each expression, and moves only what is in the way.
use super::Model;
use super::raster::{Depth, draw};
use crate::generators::vertex_normals;
use glam::{DMat4, DVec2, DVec3, DVec4};
use og_core::math::double::atan2;
use std::f64::consts::FRAC_PI_2;

/// The head's vertices, at rest and as each expression displaces them.
pub(super) struct Face<'a> {
    pub model: &'a Model,
    pub at: Vec<DVec3>,
    /// The expressions' names, in their order.
    pub names: Vec<String>,
    pub expressions: Vec<Vec<DVec3>>,
}

fn smooth(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn interpolate(x: f64, xs: &[f64], ys: &[f64]) -> f64 {
    let i = xs.partition_point(|&a| a <= x).clamp(1, xs.len() - 1);
    let t = ((x - xs[i - 1]) / (xs[i] - xs[i - 1])).clamp(0.0, 1.0);
    ys[i - 1] + (ys[i] - ys[i - 1]) * t
}

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    match v.len() {
        0 => 0.0,
        n if n % 2 == 1 => v[n / 2],
        n => (v[n / 2 - 1] + v[n / 2]) / 2.0,
    }
}

/// The least-squares map from (point, 1) to `to`, as a function.
fn affine(from: &[DVec3], to: &[DVec3]) -> impl Fn(DVec3) -> DVec3 {
    let middle = from.iter().sum::<DVec3>() / from.len().max(1) as f64;
    let mut gram = DMat4::ZERO;
    let mut moment = [DVec4::ZERO; 3];
    for (p, q) in from.iter().zip(to) {
        let h = (*p - middle).extend(1.0);
        gram += DMat4::from_cols(h * h.x, h * h.y, h * h.z, h);
        for (m, q) in moment.iter_mut().zip(q.to_array()) {
            *m += h * q;
        }
    }
    let inverse = gram.inverse();
    let rows = moment.map(|m| inverse * m);
    move |p| {
        let h = (p - middle).extend(1.0);
        DVec3::from_array(rows.map(|r| r.dot(h)))
    }
}

/// The centre of the sphere nearest to `points`.
pub(super) fn sphere(points: &[DVec3]) -> DVec3 {
    let middle = points.iter().sum::<DVec3>() / points.len().max(1) as f64;
    let mut gram = DMat4::ZERO;
    let mut moment = DVec4::ZERO;
    for p in points {
        let q = *p - middle;
        let h = (2.0 * q).extend(1.0);
        gram += DMat4::from_cols(h * h.x, h * h.y, h * h.z, h);
        moment += h * q.length_squared();
    }
    middle + (gram.inverse() * moment).truncate()
}

/// An eyeball by direction from its centre, and the lid round it.
struct Eye {
    centre: DVec3,
    surface: Vec<(DVec3, f64)>,
    lid: Vec<usize>,
    /// Whether each of `lid` is outer skin, not the socket's lining.
    seen: Vec<bool>,
}

impl Eye {
    /// Outwards at `p`, and how far out it must go to clear the eye by
    /// `margin`; nothing at the back.
    fn clear(&self, p: DVec3, margin: f64) -> (DVec3, f64) {
        let o = p - self.centre;
        let r = o.length();
        let out = o / r;
        if out.z <= 0.2 {
            return (out, 0.0);
        }
        let mut near = [(f64::INFINITY, 0.0); 4];
        for (d, radius) in &self.surface {
            let far = d.distance_squared(out);
            if far < near[3].0 {
                let i = near.partition_point(|n| n.0 <= far);
                near.copy_within(i..3, i + 1);
                near[i] = (far, *radius);
            }
        }
        let (mut sum, mut all) = (0.0, 0.0);
        for (d, radius) in near {
            let w = 1.0 / (d.sqrt() + 1e-4);
            sum += radius * w;
            all += w;
        }
        (out, sum / all + margin - r)
    }

    /// Where the lid goes in an expression that displaces it by `by`: full
    /// clearance where it travels, a hair where it rests.
    fn pushed(&self, at: &[DVec3], by: &[DVec3]) -> Vec<DVec3> {
        self.lid
            .iter()
            .zip(&self.seen)
            .map(|(&i, &seen)| {
                let go = (by[i].length() / 0.002).clamp(0.0, 1.0);
                let full = if seen { 0.0011 } else { 0.0005 };
                let (out, need) = self.clear(at[i] + by[i], full * go + 0.0002 * (1.0 - go));
                if seen || go > 0.1 {
                    out * need.clamp(0.0, 0.008)
                } else {
                    DVec3::ZERO
                }
            })
            .collect()
    }
}

impl Face<'_> {
    fn is(&self, i: usize, mask: u64) -> bool {
        self.model.head_groups.bits[i] & mask != 0
    }

    fn mask(&self, names: &[&str]) -> u64 {
        names
            .iter()
            .fold(0, |m, n| m | self.model.head_groups.mask(n))
    }

    fn every(&self, test: impl Fn(usize) -> bool) -> Vec<usize> {
        (0..self.at.len()).filter(|&i| test(i)).collect()
    }

    fn faces(&self, test: impl Fn(usize) -> bool) -> Vec<[u32; 3]> {
        self.model
            .head_triangles
            .iter()
            .filter(|t| t.iter().all(|&i| test(i as usize)))
            .copied()
            .collect()
    }

    /// Each edge of `faces` from both its ends, once for every face on it,
    /// and how many leave each vertex.
    fn web(&self, faces: &[[u32; 3]]) -> (Vec<(usize, usize)>, Vec<f64>) {
        let mut links = Vec::with_capacity(faces.len() * 6);
        let mut share = vec![0.0; self.at.len()];
        for &[a, b, c] in faces {
            for (a, b) in [(a, b), (b, c), (c, a)] {
                links.extend([(a as usize, b as usize), (b as usize, a as usize)]);
                share[a as usize] += 1.0;
                share[b as usize] += 1.0;
            }
        }
        (links, share)
    }

    /// Several expressions at once, each by its weight.
    fn mixed(&self, parts: &[(usize, f64)]) -> Vec<DVec3> {
        let mut sum = vec![DVec3::ZERO; self.at.len()];
        for &(e, k) in parts {
            for (s, d) in sum.iter_mut().zip(&self.expressions[e]) {
                *s += *d * k;
            }
        }
        sum
    }

    fn expression(&self, name: &str) -> Option<usize> {
        self.names.iter().position(|n| n == name)
    }

    fn posed(&self, by: &[DVec3]) -> Vec<DVec3> {
        self.at.iter().zip(by).map(|(p, d)| *p + *d).collect()
    }

    pub(super) fn part(&mut self) {
        self.lids("left_eye", "eyes_closed_l");
        self.lids("right_eye", "eyes_closed_r");
        self.tongue();
        self.seal();
        self.apart();
        self.lips();
        self.tuck();
    }

    fn lids(&mut self, side: &str, closing: &str) {
        let (side, ball) = (self.mask(&[side]), self.mask(&["eye_exteriors"]));
        let skin = self.mask(&["skin_exterior"]);
        let around = self.mask(&["skin_exterior", "eye_sockets"]);
        let not = self.mask(&["eye_exteriors", "irises"]);
        let ours = |f: &Self, i: usize| f.is(i, side) && f.is(i, ball);
        let eye: Vec<DVec3> = self
            .every(|i| ours(self, i))
            .iter()
            .map(|&i| self.at[i])
            .collect();
        if eye.len() < 4 {
            return;
        }
        let centre = sphere(&eye);
        let radius = median(eye.iter().map(|p| p.distance(centre)).collect());
        let mut eye = Eye {
            surface: eye
                .iter()
                .map(|p| ((*p - centre).normalize(), p.distance(centre)))
                .collect(),
            centre,
            lid: self.every(|i| {
                self.is(i, around) && !self.is(i, not) && self.at[i].distance(centre) < 2.0 * radius
            }),
            seen: Vec::new(),
        };
        // Lining that rests well inside the eyeball is hidden there and stays.
        let lid = core::mem::take(&mut eye.lid);
        eye.lid = lid
            .into_iter()
            .filter(|&i| self.is(i, skin) || eye.clear(self.at[i], 0.0).1 < 0.0015)
            .collect();
        eye.seen = eye.lid.iter().map(|&i| self.is(i, skin)).collect();
        for (&i, &seen) in eye.lid.iter().zip(&eye.seen) {
            if seen {
                let (out, need) = eye.clear(self.at[i], 0.0002);
                self.at[i] += out * need.clamp(0.0, 0.008);
            }
        }
        // A wider eye needs a longer blink: the closing expression stretches
        // until a camera in front sees no eye.
        if let Some(close) = self.expression(closing) {
            let any_skin = self.mask(&["skin"]);
            let mut drawn = self.faces(|i| self.is(i, any_skin));
            drawn.retain(|t| {
                let middle = t.iter().map(|&i| self.at[i as usize]).sum::<DVec3>() / 3.0;
                middle.distance(centre) < 0.04
            });
            let covers = drawn.len() as u32;
            drawn.extend(self.faces(|i| ours(self, i)));
            let own = self.expressions[close].clone();
            for step in 0..11 {
                let k = 1.0 + 0.06 * f64::from(step);
                let by: Vec<DVec3> = own.iter().map(|d| *d * k).collect();
                let mut q = self.posed(&by);
                for (&i, push) in eye.lid.iter().zip(eye.pushed(&self.at, &by)) {
                    q[i] += push;
                }
                self.expressions[close] = by;
                let seen = draw(&drawn, 240, 240, |i| {
                    let o = q[i as usize] - centre;
                    DVec3::new((o.x + 0.03) * 4000.0, (o.y + 0.03) * 4000.0, -o.z)
                });
                if seen.face.iter().all(|&f| f == u32::MAX || f < covers) {
                    break;
                }
            }
        }
        for by in &mut self.expressions {
            for (&i, push) in eye.lid.iter().zip(eye.pushed(&self.at, by)) {
                by[i] += push;
            }
        }
    }

    /// The tongue lies in the lower arch and rides the jaw: the scans leave
    /// it wider than the arch, over the molars' tops and lagging when the jaw
    /// drops. It is a thick muscle too, not a leaf, so its edge rolls down
    /// all round and its belly hangs to the floor of the mouth.
    fn tongue(&mut self) {
        let (lower, teeth) = (self.mask(&["lower_teeth_and_gums"]), self.mask(&["teeth"]));
        let muscle = self.mask(&["tongue"]);
        let arch = self.every(|i| self.is(i, lower) && self.is(i, teeth));
        let tongue = self.every(|i| self.is(i, muscle));
        if arch.is_empty() || tongue.is_empty() {
            return;
        }
        let tooth: Vec<DVec3> = arch.iter().map(|&i| self.at[i]).collect();
        let was: Vec<DVec3> = tongue.iter().map(|&i| self.at[i]).collect();
        let middle = DVec2::new(
            tooth.iter().map(|p| p.x).sum::<f64>() / tooth.len() as f64,
            tooth.iter().map(|p| p.z).fold(f64::INFINITY, f64::min) + 0.004,
        );
        let polar = |p: &DVec3| {
            let o = DVec2::new(p.x, p.z) - middle;
            (atan2(o.x, o.y), o.length())
        };
        let round: Vec<(f64, f64)> = tooth.iter().map(polar).collect();
        let own: Vec<(f64, f64)> = was.iter().map(polar).collect();
        let angles: Vec<f64> = (0..25)
            .map(|i| (f64::from(i) * 7.5 - 90.0).to_radians())
            .collect();
        let near = |of: &[(f64, f64)], a: f64| -> Vec<usize> {
            (0..of.len())
                .filter(|&i| (of[i].0 - a).abs() < 0.1)
                .collect()
        };
        let mut inner = Vec::new();
        let mut outer = Vec::new();
        let mut tops = Vec::new();
        for &a in &angles {
            let t = near(&round, a);
            inner.push(t.iter().map(|&i| round[i].1).fold(f64::INFINITY, f64::min) - 0.0022);
            let widest = near(&own, a).iter().map(|&i| own[i].1).fold(0.0, f64::max);
            outer.push(widest.max(1e-4));
            tops.extend(
                t.iter()
                    .map(|&i| tooth[i])
                    .max_by(|p, q| p.y.total_cmp(&q.y)),
            );
        }
        let narrow: Vec<f64> = (0..angles.len())
            .map(|i| {
                (i.saturating_sub(2)..(i + 3).min(angles.len()))
                    .map(|k| inner[k] / outer[k])
                    .fold(1.0, f64::min)
            })
            .collect();
        // The plane over the teeth's tops, level from side to side.
        let n = tops.len().max(1) as f64;
        let (mz, my) = (
            tops.iter().map(|p| p.z).sum::<f64>() / n,
            tops.iter().map(|p| p.y).sum::<f64>() / n,
        );
        let (mut zz, mut zy) = (1e-12, 0.0);
        for p in &tops {
            zz += (p.z - mz) * (p.z - mz);
            zy += (p.z - mz) * (p.y - my);
        }
        let bite = |z: f64| my + (z - mz) * (zy / zz);
        let ride: Vec<f64> = was
            .iter()
            .map(|q| smooth((q.z - (middle.y - 0.022)) / 0.018))
            .collect();
        let mut now: Vec<DVec3> = was
            .iter()
            .zip(&own)
            .map(|(q, (a, _))| {
                let s = interpolate(a.clamp(-FRAC_PI_2, FRAC_PI_2), &angles, &narrow);
                let o = middle + (DVec2::new(q.x, q.z) - middle) * s;
                DVec3::new(o.x, q.y, o.y)
            })
            .collect();
        const LOW: f64 = -0.007;
        const TOP: f64 = -0.001;
        let high = now
            .iter()
            .zip(&ride)
            .filter(|(_, r)| **r > 0.5)
            .map(|(p, _)| p.y - bite(p.z))
            .fold(f64::NEG_INFINITY, f64::max);
        if high > TOP {
            let press = 1.0 - (TOP - LOW) / (high - LOW).max(1e-4);
            for p in &mut now {
                p.y -= (p.y - bite(p.z) - LOW).max(0.0) * press;
            }
        }
        let lean = vertex_normals(&self.at, self.faces(|i| self.is(i, muscle)).as_flattened());
        for (k, p) in now.iter_mut().enumerate() {
            let (a, r) = own[k];
            let across = if a.abs() < FRAC_PI_2 {
                r
            } else {
                (was[k].x - middle.x).abs()
            };
            let edge = interpolate(a.clamp(-FRAC_PI_2, FRAC_PI_2), &angles, &outer);
            let q = (across / edge).clamp(0.0, 1.0);
            let q = q * q;
            let under = (-lean[tongue[k]].y).clamp(0.0, 1.0);
            p.y -= 0.0042 * q * q + 0.0032 * under * (1.0 - q);
            *p = was[k] + (*p - was[k]) * ride[k];
            self.at[tongue[k]] = *p;
        }
        let drop = self.expression("jaw_drop");
        for (index, by) in self.expressions.iter_mut().enumerate() {
            let jaw: Vec<DVec3> = arch.iter().map(|&i| by[i]).collect();
            if jaw.iter().all(|d| d.length() < 1e-4) {
                continue;
            }
            let carry = affine(&tooth, &jaw);
            // The jaw fit extrapolates past its hinge at the back of the
            // tongue. Let the floor of the mouth descend with the incisors
            // there too, without constraining independent tongue gestures.
            let floor = (Some(index) == drop).then(|| jaw.iter().map(|d| d.y).fold(0.0, f64::min));
            for ((&i, p), r) in tongue.iter().zip(&now).zip(&ride) {
                let pull = (carry(*p) - by[i]) * *r;
                by[i] += pull;
                if let Some(dy) = floor {
                    by[i].y = by[i].y.min(dy);
                }
            }
        }
    }

    /// Lips that touch in the model touch in everyone: mixed proportions
    /// part them by up to a millimetre or two, and teeth show at rest. Each
    /// lip comes half the way, and the skin round it follows.
    fn seal(&mut self) {
        const TOUCHING: f64 = 0.001;
        const FOLLOWS: f64 = 0.92;
        let whole = |i: usize| self.model.template[self.model.head[i] as usize];
        let lips = ["upper_lip", "lower_lip"].map(|name| {
            let lip = self.mask(&[name]);
            self.every(|i| self.is(i, lip))
        });
        let mut pairs = Vec::new();
        for (own, other) in [(&lips[0], &lips[1]), (&lips[1], &lips[0])] {
            for &i in own {
                let far = |j: usize| whole(i).distance_squared(whole(j));
                let near = other
                    .iter()
                    .copied()
                    .min_by(|&a, &b| far(a).total_cmp(&far(b)));
                if let Some(j) = near.filter(|&j| far(j) < TOUCHING * TOUCHING) {
                    // Upwards to the other lip, beyond what the model has.
                    let has = whole(j).y - whole(i).y;
                    pairs.push((i, j, has));
                }
            }
        }
        let soft = self.mask(&["skin_exterior", "mouth_sock"]);
        let (links, share) = self.web(&self.faces(|i| self.is(i, soft)));
        let upper = self.mask(&["upper_lip"]);
        for _ in 0..2 {
            let need: Vec<(usize, f64)> = pairs
                .iter()
                .map(|&(i, j, has)| {
                    let beyond = self.at[j].y - self.at[i].y - has;
                    let parted = if self.is(i, upper) { -beyond } else { beyond };
                    (i, if parted > 0.0 { beyond / 2.0 } else { 0.0 })
                })
                .collect();
            let mut rise = vec![0.0f64; self.at.len()];
            for _ in 0..24 {
                for &(i, n) in &need {
                    rise[i] = n;
                }
                let mut sum = vec![0.0; rise.len()];
                for &(a, b) in &links {
                    sum[a] += rise[b];
                }
                for ((r, sum), share) in rise.iter_mut().zip(sum).zip(&share) {
                    *r = FOLLOWS * sum / share.max(1.0);
                }
            }
            for &(i, n) in &need {
                rise[i] = n;
            }
            for (p, r) in self.at.iter_mut().zip(rise) {
                p.y += r;
            }
        }
    }

    /// Adds `lips_part`: the lips move as when the jaw drops, and the jaw
    /// stays. The model's smile is one of closed lips, so a jaw dropped to
    /// show its teeth shows the hollow under them too.
    fn apart(&mut self) {
        const APART: f64 = 0.006;
        const REACH: f64 = 0.022;
        let (skin, red) = (self.mask(&["skin"]), self.mask(&["upper_lip", "lower_lip"]));
        let lips: Vec<DVec3> = self
            .every(|i| self.is(i, red))
            .iter()
            .map(|&i| self.at[i])
            .collect();
        let mut by = vec![DVec3::ZERO; self.at.len()];
        if let Some(jaw) = self.expression("jaw_drop") {
            let jaw = &self.expressions[jaw];
            let lowest = self
                .every(|i| self.is(i, red))
                .iter()
                .map(|&i| -jaw[i].y)
                .fold(APART, f64::max);
            for i in self.every(|i| self.is(i, skin)) {
                let off = lips
                    .iter()
                    .map(|p| p.distance_squared(self.at[i]))
                    .fold(f64::INFINITY, f64::min)
                    .sqrt();
                by[i] = jaw[i] * (APART / lowest * smooth(1.0 - off / REACH));
            }
        }
        // Keep the original eight slots, including the generated one, when
        // the pack supplies more expressions after jaw_drop.
        let at = self
            .expression("jaw_drop")
            .map_or(self.names.len(), |i| i + 1);
        self.names.insert(at, "lips_part".into());
        self.expressions.insert(at, by);
    }

    /// The view the mouth's rules share; none without teeth.
    fn arch(&self) -> Option<Arch> {
        let teeth = self.mask(&["teeth"]);
        let level = |name: &str| {
            let m = self.mask(&[name]);
            let y: Vec<f64> = self
                .every(|i| self.is(i, m))
                .iter()
                .map(|&i| self.at[i].y)
                .collect();
            y.iter().sum::<f64>() / y.len().max(1) as f64
        };
        let lip = (level("upper_lip") + level("lower_lip")) / 2.0;
        let depth: Vec<f64> = self
            .every(|i| self.is(i, teeth))
            .iter()
            .map(|&i| self.at[i].z)
            .collect();
        if depth.is_empty() {
            return None;
        }
        let (back, front) = depth
            .iter()
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), &z| {
                (a.min(z), b.max(z))
            });
        Some(Arch {
            middle: DVec3::new(0.0, lip, back + 0.3 * (front - back)),
        })
    }

    /// Lips slide over the teeth: seen from the middle of the dental arch,
    /// skin stays outside gums and teeth and the lining inside the skin.
    fn lips(&mut self) {
        let skin = self.mask(&["skin_exterior"]);
        let Some(view) = self.arch() else { return };
        let outside = self.faces(|i| self.is(i, skin));
        let jaws = self.mask(&["upper_teeth_and_gums", "lower_teeth_and_gums"]);
        let hard = self.faces(|i| self.is(i, jaws));
        let zone: Vec<bool> = (0..self.at.len())
            .map(|i| self.is(i, skin) && view.near(self.at[i]))
            .collect();
        let (links, share) = self.web(&outside);
        let slide = |q: &[DVec3]| -> Vec<DVec3> {
            let front = view.outermost(q, &hard);
            let cover = view.outermost(q, &outside);
            let need: Vec<f64> = (0..q.len())
                .map(|i| {
                    if !zone[i] {
                        return 0.0;
                    }
                    view.radius_at(&front, q[i])
                        .map(|(m, r)| {
                            // What a lip rolls in goes with the skin over it,
                            // or it comes out through that.
                            let over = view.radius_at(&cover, q[i]).map_or(r, |(o, _)| o.max(r));
                            m + 0.0016 - over
                        })
                        .filter(|n| (0.0..=0.02).contains(n))
                        .unwrap_or(0.0)
                })
                .collect();
            // What is pushed takes the skin round it along, and falls off no
            // faster than half the way it crosses, or the skin folds.
            let mut push = need.clone();
            for _ in 0..10 {
                let mut sum = vec![0.0; push.len()];
                let mut least = need.clone();
                for &(a, b) in &links {
                    sum[a] += push[b];
                    if push[b] > 0.0 {
                        least[a] = least[a].max(push[b] - 0.5 * q[a].distance(q[b]));
                    }
                }
                for i in 0..push.len() {
                    push[i] = if zone[i] {
                        least[i].max(0.92 * sum[i] / share[i].max(1.0))
                    } else {
                        0.0
                    };
                }
            }
            // The most of two rings round, then the mean of as many: never
            // less than a place needs, and no peak where a tooth pushes most.
            for _ in 0..2 {
                let mut most = push.clone();
                for &(a, b) in &links {
                    most[a] = most[a].max(push[b]);
                }
                push = most;
            }
            for _ in 0..2 {
                let mut sum = push.clone();
                for &(a, b) in &links {
                    sum[a] += push[b];
                }
                for i in 0..push.len() {
                    push[i] = if zone[i] {
                        sum[i] / (1.0 + share[i])
                    } else {
                        0.0
                    };
                }
            }
            q.iter()
                .zip(push)
                .map(|(p, f)| view.outwards(*p) * f)
                .collect()
        };
        let add = |to: &mut [DVec3], by: &[DVec3], k: f64| {
            to.iter_mut().zip(by).for_each(|(p, d)| *p += *d * k);
        };
        let rest = slide(&self.at);
        add(&mut self.at, &rest, 1.0);
        for k in 0..self.expressions.len() {
            for _ in 0..2 {
                let push = slide(&self.posed(&self.expressions[k]));
                add(&mut self.expressions[k], &push, 1.0);
            }
        }
        let named = |f: &Self, parts: &[(&str, f64)]| {
            let parts: Vec<(usize, f64)> = parts
                .iter()
                .filter_map(|&(n, k)| Some((f.expression(n)?, k)))
                .collect();
            f.mixed(&parts)
        };
        let smile = |f: &Self, k: f64, jaw: f64, apart: f64| {
            named(
                f,
                &[
                    ("lip_corner_puller_l", k),
                    ("lip_corner_puller_r", k),
                    ("cheek_raiser_l", 0.6 * k),
                    ("cheek_raiser_r", 0.6 * k),
                    ("jaw_drop", jaw),
                    ("lips_part", apart),
                ],
            )
        };
        for (jaw, apart) in [(0.0, 0.0), (0.35, 0.0), (0.0, 1.0)].repeat(2) {
            let push = slide(&self.posed(&smile(self, 1.0, jaw, apart)));
            for name in ["lip_corner_puller_l", "lip_corner_puller_r"] {
                if let Some(e) = self.expression(name) {
                    add(&mut self.expressions[e], &push, 0.5);
                }
            }
        }
        let inside = self.mask(&["mouth_sock", "tongue"]);
        let lining = self.every(|i| self.is(i, inside));
        let mut back = vec![0.0f64; lining.len()];
        let mut poses = vec![
            smile(self, 0.0, 0.0, 0.0),
            smile(self, 0.4, 0.0, 0.0),
            smile(self, 1.0, 0.0, 0.0),
            smile(self, 1.0, 0.35, 0.0),
            smile(self, 0.0, 0.5, 0.0),
            smile(self, 1.0, 0.0, 1.0),
        ];
        // A protruding tongue is intentional. It must not push the tongue
        // backwards at rest, or change the fit of the other expressions.
        poses.extend(
            self.names
                .iter()
                .zip(&self.expressions)
                .filter(|(name, _)| !name.starts_with("tongue_"))
                .map(|(_, by)| by.clone()),
        );
        for by in &poses {
            let q = self.posed(by);
            let front = view.outermost(&q, &outside);
            for (b, &i) in back.iter_mut().zip(&lining) {
                if let Some((m, r)) = view.radius_at(&front, q[i]) {
                    let n = r - m + 0.001;
                    if n <= 0.015 {
                        *b = b.max(n);
                    }
                }
            }
        }
        for (b, &i) in back.iter().zip(&lining) {
            let in_by = view.outwards(self.at[i]) * *b;
            self.at[i] -= in_by;
        }
    }

    /// What a lip hides stays behind the skin that shows: an expression made
    /// on fuller lips brings a thin lip's inside round in front of it.
    fn tuck(&mut self) {
        const BEHIND: f64 = 0.0006;
        let Some(view) = self.arch() else { return };
        let (skin, sock) = (self.mask(&["skin_exterior"]), self.mask(&["mouth_sock"]));
        let red = self.mask(&["upper_lip", "lower_lip"]);
        let lips = self.every(|i| self.is(i, red));
        let by_lips = |p: DVec3| {
            lips.iter()
                .any(|&i| self.at[i].distance_squared(p) < 0.006 * 0.006)
        };
        let whole = self.faces(|i| self.is(i, skin | sock));
        let lean = vertex_normals(&self.at, whole.as_flattened());
        let hidden: Vec<bool> = (0..self.at.len())
            .map(|i| {
                let p = self.at[i];
                view.near(p)
                    && (self.is(i, sock)
                        || self.is(i, skin) && lean[i].dot(view.outwards(p)) < 0.2 && by_lips(p))
            })
            .collect();
        let shown = self.faces(|i| self.is(i, skin) && !hidden[i]);
        let find = |names: &[(&str, f64)]| -> Vec<(usize, f64)> {
            names
                .iter()
                .filter_map(|&(n, k)| Some((self.expression(n)?, k)))
                .collect()
        };
        // Each pose, and how many of its expressions, from the first, answer
        // for what it brings forward.
        let mut poses: Vec<_> = (0..self.expressions.len())
            .map(|e| (vec![(e, 1.0)], 1))
            .collect();
        let smile = [
            ("lip_corner_puller_l", 1.0),
            ("lip_corner_puller_r", 1.0),
            ("cheek_raiser_l", 0.6),
            ("cheek_raiser_r", 0.6),
        ];
        poses.push((find(&[("jaw_drop", 0.5)]), 1));
        poses.push((find(&smile), 2));
        for open in [("jaw_drop", 0.35), ("lips_part", 1.0)] {
            poses.push((find(&[&smile[..], &[open]].concat()), 2));
        }
        for _ in 0..2 {
            for (pose, answer) in &poses {
                let q = self.posed(&self.mixed(pose));
                let front = view.outermost(&q, &shown);
                let answer = &pose[..*answer];
                let all: f64 = answer.iter().map(|(_, k)| k).sum();
                for i in (0..q.len()).filter(|&i| hidden[i]) {
                    let Some((m, r)) = view.radius_at(&front, q[i]) else {
                        continue;
                    };
                    let ahead = r - (m - BEHIND);
                    if ahead > 0.0 && ahead < 0.02 {
                        for &(e, _) in answer {
                            self.expressions[e][i] -= view.outwards(q[i]) * (ahead / all);
                        }
                    }
                }
            }
        }
    }
}

/// The mouth unrolled from the middle of the dental arch: angle across,
/// height up, the farthest surface in front.
struct Arch {
    middle: DVec3,
}

impl Arch {
    const SCALE: f64 = 2000.0;
    const HALF: f64 = 0.055;
    const SIDE: usize = 220;

    /// Whether `p` is of the mouth and what moves with it.
    fn near(&self, p: DVec3) -> bool {
        let o = p - self.middle;
        o.y.abs() < 0.045 && o.z > -0.01 && DVec2::new(o.x, o.z).length() < 0.075
    }

    fn unrolled(&self, p: DVec3) -> DVec3 {
        let o = p - self.middle;
        DVec3::new(
            (atan2(o.x, o.z) * 0.03 + Self::HALF) * Self::SCALE,
            (o.y + Self::HALF) * Self::SCALE,
            -DVec2::new(o.x, o.z).length(),
        )
    }

    fn outwards(&self, p: DVec3) -> DVec3 {
        let o = p - self.middle;
        DVec3::new(o.x, 0.0, o.z).normalize_or_zero()
    }

    fn outermost(&self, at: &[DVec3], faces: &[[u32; 3]]) -> Depth {
        let flat: Vec<DVec3> = at.iter().map(|p| self.unrolled(*p)).collect();
        let half = Self::SIDE as f64 / 2.0;
        let whole: Vec<[u32; 3]> = faces
            .iter()
            .filter(|t| {
                let p = t.map(|i| flat[i as usize]);
                let wide = p[0].x.max(p[1].x).max(p[2].x) - p[0].x.min(p[1].x).min(p[2].x);
                // A face across the back's cut would cover the whole mouth.
                wide < half / 2.0
                    && p.iter()
                        .all(|p| (p.x - half).abs() < half && (p.y - half).abs() < half)
            })
            .copied()
            .collect();
        draw(&whole, Self::SIDE, Self::SIDE, |i| flat[i as usize])
    }

    /// The drawn surface's radius where `p` is, and `p`'s own.
    fn radius_at(&self, front: &Depth, p: DVec3) -> Option<(f64, f64)> {
        let q = self.unrolled(p);
        let pixel = |x: f64| (x.max(0.0) as usize).min(Self::SIDE - 1);
        let i = pixel(q.y) * Self::SIDE + pixel(q.x);
        (front.face[i] != u32::MAX).then(|| (-front.depth[i], -q.z))
    }
}
