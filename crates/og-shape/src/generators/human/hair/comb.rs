//! The way each hair goes over the head.
use super::head::Head;
use super::{Hair, Tie};
use crate::mesh::tree::Tree;
use glam::DVec3;
use og_core::math::double::sin_cos;
use og_core::rng::Rng;

/// How far a curve goes before it looks where the head is again, in metres.
const STEP: f64 = 0.004;

pub(super) struct Comb<'a> {
    head: &'a Head,
    tree: Tree<'a>,
    style: &'a Hair,
    /// The whorl the hair turns out from.
    crown: DVec3,
    /// Half the scalp's width.
    half: f64,
    pub tie: Option<DVec3>,
    /// The way a tail leaves the tie.
    pub axis: DVec3,
}

fn smooth(from: f64, to: f64, x: f64) -> f64 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl<'a> Comb<'a> {
    pub fn new(head: &'a Head, style: &'a Hair) -> Self {
        let middle = DVec3::new(0.0, head.eyes.y + 0.03, (head.low.z + head.high.z) / 2.0);
        let mut out = Self {
            head,
            tree: head.tree(),
            style,
            crown: DVec3::ZERO,
            half: (head.high.x - head.low.x) / 2.0,
            tie: None,
            axis: DVec3::NEG_Z,
        };
        out.crown = out.outside(middle, 58.0).0;
        out.tie = style.tie.map(|Tie { height, .. }| {
            let (at, normal) = out.outside(middle, -32.0 + 100.0 * height);
            out.axis = (normal + DVec3::Y * 0.12).normalize();
            at + normal * 0.012
        });
        out
    }

    /// The skin seen from `middle` at an angle above straight back, and its
    /// normal.
    fn outside(&self, middle: DVec3, above: f64) -> (DVec3, DVec3) {
        let (s, c) = sin_cos(above.to_radians());
        let way = DVec3::new(0.0, s, -c);
        // From outside inwards, so nothing within the head is met first.
        let mut at = middle + way * 0.3;
        for _ in 0..400 {
            let near = self.head.near(&self.tree, at);
            if near.off < 0.0003 {
                break;
            }
            at -= way * (near.off * 0.8).max(0.0002);
        }
        let normal = self.head.near(&self.tree, at).normal;
        (at, DVec3::new(0.0, normal.y, normal.z).normalize_or(way))
    }

    /// `p`, no nearer to the skin than `least`.
    pub fn clear(&self, p: DVec3, least: f64) -> DVec3 {
        let near = self.head.near(&self.tree, p);
        p + near.normal * (least - near.off).max(0.0)
    }

    /// How far to the left of the part a point is.
    pub fn beside(&self, p: DVec3) -> f64 {
        let at = self.style.part.unwrap_or(0.0) * 0.55 * self.half;
        // It runs into the crown and down the middle from there.
        p.x - at * smooth(self.crown.z, self.crown.z + 0.06, p.z)
    }

    /// Neighbours turn together.
    pub fn phase(&self, p: DVec3) -> f64 {
        let (a, _) = sin_cos(p.x * 90.0 + p.z * 40.0);
        let (b, _) = sin_cos(p.y * 70.0 - p.z * 60.0 + 1.7);
        2.4 * (a + b)
    }

    /// How long the hair rooted at `p` is.
    fn length(&self, p: DVec3) -> f64 {
        let (h, head) = (self.style, self.head);
        let top = smooth(head.eyes.y + 0.045, head.eyes.y + 0.085, p.y);
        let front = smooth(head.high.z - 0.035, head.high.z - 0.01, p.z) * top;
        let cut = h.sides + (1.0 - h.sides) * top;
        let cut = cut * (1.0 - front) + h.fringe * front;
        // Hair long enough to end below the head ends level without layers.
        let long = smooth(0.12, 0.3, h.length);
        let way = p.distance(self.crown) * 1.12;
        (h.length - way * (1.0 - h.layers) * long).max(0.3 * h.length) * cut
    }

    /// A hair's course from its root at `p`: every curve of a coat takes the
    /// same draws.
    pub fn path(&self, p: DVec3, normal: DVec3, grown: f64, rng: &mut Rng) -> Vec<DVec3> {
        let draws = [0; 4].map(|_| rng.next_f64());
        match self.tie {
            Some(to) => self.gathered(p, normal, grown, to, draws),
            None => self.falling(p, normal, grown, draws),
        }
    }

    /// The way hair lies at `q` for a root on `side` of the part.
    fn lay(&self, q: DVec3, normal: DVec3, near: f64, root: DVec3, side: f64) -> DVec3 {
        let h = self.style;
        let out = q - self.crown;
        let out = DVec3::new(out.x, 0.0, out.z).normalize_or(DVec3::Z);
        // Round the whorl, and straight further out.
        let round = 0.9 * smooth(0.06, 0.0, q.distance(self.crown));
        let out = (out + DVec3::new(out.z, 0.0, -out.x) * round).normalize();
        let ahead = smooth(self.crown.z - 0.01, self.crown.z + 0.05, root.z);
        let swept = DVec3::new(out.x * 0.35, 0.0, -h.sweep.signum());
        let mut over = out.lerp(swept, h.sweep.abs() * ahead);
        if h.part.is_some() {
            let aside = DVec3::new(side, 0.0, -0.3 - 0.6 * h.sweep);
            over = over.lerp(aside, ahead * 0.9);
        }
        // An ear and a shoulder face up too, but hair falls past them.
        let top = smooth(self.head.ear.y, self.head.ear.y + 0.04, q.y);
        let flat = near * top * smooth(0.15, 0.85, normal.y);
        let mut way = over.normalize_or(DVec3::Z) * flat + DVec3::NEG_Y * (1.0 - 0.9 * flat);
        // A fringe that no part divides goes to one side.
        if h.part.is_none() {
            let front = smooth(self.head.high.z - 0.06, self.head.high.z - 0.015, root.z);
            way.x += 0.55 * front;
        }
        // Hair long enough to reach the face goes behind it.
        let face = smooth(self.head.ear.z - 0.01, self.head.ear.z + 0.05, q.z)
            * smooth(0.1, 0.2, h.length)
            * smooth(self.head.high.y - 0.02, self.head.eyes.y + 0.03, q.y);
        way += DVec3::new(side * 0.5, 0.0, -1.1) * face;
        // Past the jaw it makes for the front of the shoulder or for the back,
        // so that it does not lie along the top of it.
        let under = smooth(self.head.low.y + 0.01, self.head.low.y - 0.07, q.y);
        let before = if root.z > self.head.ear.z - 0.02 {
            0.9
        } else {
            -0.15
        };
        way + DVec3::new(-side * 0.15, 0.0, before) * under
    }

    fn falling(&self, p: DVec3, normal: DVec3, grown: f64, draws: [f64; 4]) -> Vec<DVec3> {
        let (h, head) = (self.style, self.head);
        let side = if self.beside(p) >= 0.0 { 1.0 } else { -1.0 };
        let thin = smooth(0.75, 0.2, grown);
        let own = self.length(p);
        // Short hair is cut lock by lock.
        let uneven = 0.12 + 0.18 * smooth(0.15, 0.05, h.length);
        let length = own * (1.04 - uneven * draws[0]) * (1.0 - 0.45 * thin * draws[1]);
        // Hair from higher up lies over what grows below it.
        let high = ((p.y - head.low.y) / (head.high.y - head.low.y)).clamp(0.0, 1.0);
        // What is cut shorter lies closer.
        let thick = smooth(0.0, 0.15, own);
        let cut = own / h.length;
        let lift = 0.0015
            + thick * (0.002 + 0.005 * high * high)
            + h.volume * cut * (0.004 + 0.015 * thick) * (0.35 + 0.65 * high) * (1.0 - 0.6 * thin)
            + (0.001 + 0.003 * thick) * draws[2];
        // Short hair stands on top and lies flat where the head turns down.
        let short = smooth(0.2, 0.08, h.length);
        // Long hair rises evenly from the whorl and the part, which would be a
        // furrow in it.
        let lift_at = |q: DVec3, up: f64| {
            let ahead = smooth(self.crown.z - 0.02, self.crown.z + 0.03, q.z);
            let whorl = q.distance(self.crown);
            let from = match h.part {
                Some(_) => whorl.min(whorl + (self.beside(q).abs() - whorl) * ahead),
                None => whorl,
            };
            let furrow = (1.0 - short) * smooth(0.08, 0.0, from);
            lift * (1.0 + short * (1.05 * smooth(0.3, 0.97, up) - 0.65)) * (1.0 - 0.7 * furrow)
        };
        let steps = (length / STEP).ceil().max(4.0) as usize;
        let step = length / steps as f64;
        let mut path = vec![p];
        let mut q = p;
        let first = self.lay(p, normal, 1.0, p, side);
        let first = (first - normal * first.dot(normal)).normalize_or(DVec3::NEG_Y);
        let mut way =
            (normal * (0.45 + 1.3 * h.volume * (1.0 - 0.5 * thin)) * lift_at(p, normal.y) / lift
                + first)
                .normalize();
        for k in 0..steps {
            let n = head.near(&self.tree, q);
            let lift = lift_at(q, n.normal.y);
            let near = smooth(0.045, 0.012, n.off);
            let mut want = self.lay(q, n.normal, near, p, side).normalize_or(way);
            // Along the skin, not into it, and back to where it should lie.
            want -= n.normal * (want.dot(n.normal).min(0.0) * near);
            // Only the head holds it; the shoulders just stop it. Where the head
            // turns in below its widest, long hair hangs clear of it.
            let under = short.max(smooth(-0.3, 0.0, n.normal.y));
            let held = smooth(head.low.y - 0.03, head.low.y, q.y) * under;
            let off = ((n.off - lift) / 0.012).clamp(-1.0, held);
            let near = smooth(0.08, 0.03, n.off);
            want -= n.normal * (off * 0.8 * near);
            let gone = (k as f64 + 0.5) * step;
            let turn = 0.16 + 0.22 * smooth(0.0, 0.03, gone);
            way = way.lerp(want.normalize_or(way), turn).normalize_or(want);
            q += way * step;
            let least = lift.min(0.012) * smooth(0.0, 0.02, gone + step);
            let n = head.near(&self.tree, q);
            if n.off < least {
                q += n.normal * (least - n.off);
                way = (q - path[path.len() - 1]).normalize_or(way);
                q = path[path.len() - 1] + way * step;
            }
            path.push(q);
        }
        self.drape(&mut path);
        path
    }

    /// Bends what lies past the jaw down into the shoulders. The solver lays it
    /// on them where they are, so its ends rest there and do not stand out over
    /// them as the head turns.
    fn drape(&self, path: &mut [DVec3]) {
        let low = self.head.low.y;
        let straight = path.to_vec();
        for k in 1..path.len() {
            let step = straight[k] - straight[k - 1];
            let free = 0.6 * smooth(low + 0.01, low - 0.05, path[k - 1].y);
            let way = step.normalize_or_zero().lerp(DVec3::NEG_Y, free);
            path[k] = path[k - 1] + way.normalize_or(DVec3::NEG_Y) * step.length();
        }
    }

    fn gathered(
        &self,
        p: DVec3,
        normal: DVec3,
        grown: f64,
        to: DVec3,
        draws: [f64; 4],
    ) -> Vec<DVec3> {
        const PACE: f64 = 0.004;
        let head = self.head;
        let loose = 1.0 - self.style.tie.map_or(1.0, |t| t.tight);
        let far = p.distance(to);
        let lift = (0.0025 + (0.0065 + 0.02 * loose + 0.012 * self.style.volume) * (far / 0.2))
            * (0.45 + 1.1 * draws[0]);
        let end = to + DVec3::new(draws[1] - 0.5, draws[2] - 0.5, 0.0) * 0.018;
        let mut path = vec![p, p + normal * 0.001];
        let mut q = path[1];
        for k in 0..150 {
            let left = end - q;
            if left.length() < PACE * 1.2 {
                break;
            }
            let n = head.near(&self.tree, q);
            let mut way = left.normalize();
            // Back over the ear before it closes on the tie.
            if q.z > head.ear.z - 0.02 && q.y < head.ear.y + 0.012 {
                way += DVec3::Y * 0.6 * smooth(head.ear.z - 0.02, head.ear.z + 0.01, q.z);
            }
            let near = (left.length() / 0.03).min(1.0);
            way -= n.normal * (way.dot(n.normal) * near);
            q += way.normalize_or(left) * PACE;
            let n = head.near(&self.tree, q);
            let want = lift * smooth(0.0, 0.014, k as f64 * PACE) + 0.006 * (1.0 - near);
            q += n.normal * ((want - n.off) * near);
            path.push(q);
        }
        path.push(end);
        for _ in 0..6 {
            let was = path.clone();
            for k in 1..path.len() - 1 {
                path[k] = was[k] * 0.5 + (was[k - 1] + was[k + 1]) * 0.25;
            }
        }
        // Some at the hairline are too short to reach.
        if grown < 0.6 && draws[3] < 0.35 {
            let keep = (path.len() as f64 * (0.12 + 0.5 * draws[3])) as usize;
            path.truncate(keep.max(5));
        }
        path
    }
}
