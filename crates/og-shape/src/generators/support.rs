//! What still stands of stones laid dry on one another, once some are gone:
//! one rule for a broken wall, an arch that lost its crown and a stack that
//! leans too far.
//!
//! A stone stands while its own centre, and the centre of all that stands
//! through it alone, lie over the beds it rests on. A bed steeper than
//! friction holds only against another one. So a whole arch stands on both
//! its springers, and half an arch keeps the wedges its springer still
//! balances. Mortar's pull and an arch's thrust on its abutments are not
//! counted.

use glam::{DVec2, DVec3};

/// A stone and all it may rest on.
#[derive(Clone, Debug, PartialEq)]
pub struct Stone {
    /// Its centre of mass, y up.
    pub centre: DVec3,
    pub weight: f64,
    pub beds: Vec<Bed>,
}

/// Where a stone touches what carries it. Two wedges of an arch each have
/// a bed on the other.
#[derive(Clone, Debug, PartialEq)]
pub struct Bed {
    /// The stone it lies on; none, the ground.
    pub on: Option<usize>,
    /// The contact's corners from above (x, z).
    pub corners: Vec<DVec2>,
    /// The tangent of its angle from level.
    pub slope: f64,
}

/// Which of `stones` stand once those `gone` are away; `friction` is the
/// steepest slope a stone keeps still on.
pub fn standing(stones: &[Stone], gone: &[bool], friction: f64) -> Vec<bool> {
    let mut up: Vec<bool> = (0..stones.len())
        .map(|i| !gone.get(i).copied().unwrap_or(false))
        .collect();
    loop {
        let tree = Tree::new(stones, &up);
        let mut fallen: Vec<usize> = Vec::new();
        for i in (0..stones.len()).filter(|&i| up[i]) {
            if !tree.reached(i) || !tree.holds(stones, &up, i, stones[i].centre, friction) {
                fallen.push(i);
            }
        }
        if fallen.is_empty() {
            // Each stone balances; now all that hangs on it, the topmost
            // overload first, loses its farthest stone.
            let loads = tree.loads(stones);
            let mut over = vec![false; stones.len()];
            for &i in tree.order.iter().rev() {
                let bad = !tree.holds(stones, &up, i, loads[i], friction);
                if bad && !over[i] {
                    let from = stones[i].centre;
                    let way = loads[i] - from;
                    let far = tree
                        .order
                        .iter()
                        .copied()
                        .filter(|&k| tree.on(k, i))
                        .max_by(|&a, &b| {
                            let out = |k: usize| {
                                let v = stones[k].centre - from;
                                v.x * way.x + v.z * way.z
                            };
                            out(a).total_cmp(&out(b))
                        });
                    fallen.extend(far);
                }
                if (bad || over[i])
                    && let Some(p) = tree.above[i]
                {
                    over[p] = true;
                }
            }
        }
        if fallen.is_empty() {
            return up;
        }
        for i in fallen {
            up[i] = false;
        }
    }
}

/// The dominator tree from the ground up: each stone under the last one
/// every way from the ground to it leads through.
struct Tree {
    /// The stones the ground reaches, each after its parent.
    order: Vec<usize>,
    rank: Vec<usize>,
    /// The one stone all that carries this one stands on; none, the ground.
    above: Vec<Option<usize>>,
}

const UNREACHED: usize = usize::MAX;

impl Tree {
    fn new(stones: &[Stone], up: &[bool]) -> Tree {
        let n = stones.len();
        let mut carries: Vec<Vec<usize>> = vec![Vec::new(); n + 1];
        for (i, s) in stones.iter().enumerate().filter(|(i, _)| up[*i]) {
            for b in &s.beds {
                match b.on {
                    None => carries[n].push(i),
                    Some(k) if up[k] => carries[k].push(i),
                    Some(_) => {}
                }
            }
        }
        // Reverse postorder from the ground, node `n`.
        let mut seen = vec![false; n + 1];
        let mut post = Vec::with_capacity(n + 1);
        let mut stack = vec![(n, 0)];
        seen[n] = true;
        while let Some((at, next)) = stack.pop() {
            if let Some(&k) = carries[at].get(next) {
                stack.push((at, next + 1));
                if !seen[k] {
                    seen[k] = true;
                    stack.push((k, 0));
                }
            } else {
                post.push(at);
            }
        }
        post.reverse();
        let mut rank = vec![UNREACHED; n + 1];
        for (r, &i) in post.iter().enumerate() {
            rank[i] = r;
        }
        // Cooper, Harvey and Kennedy's iteration.
        let mut idom = vec![UNREACHED; n + 1];
        idom[n] = n;
        let mut changed = true;
        while changed {
            changed = false;
            for &i in &post[1..] {
                let mut new = UNREACHED;
                for b in &stones[i].beds {
                    let k = b.on.unwrap_or(n);
                    if idom[k] == UNREACHED {
                        continue;
                    }
                    if new == UNREACHED {
                        new = k;
                        continue;
                    }
                    let mut a = k;
                    while a != new {
                        while rank[a] > rank[new] {
                            a = idom[a];
                        }
                        while rank[new] > rank[a] {
                            new = idom[new];
                        }
                    }
                }
                if idom[i] != new {
                    idom[i] = new;
                    changed = true;
                }
            }
        }
        Tree {
            order: post[1..].to_vec(),
            rank,
            above: idom[..n].iter().map(|&k| (k < n).then_some(k)).collect(),
        }
    }

    fn reached(&self, i: usize) -> bool {
        self.rank[i] != UNREACHED
    }

    /// Whether `k` is `i` or stands through it alone.
    fn on(&self, mut k: usize, i: usize) -> bool {
        loop {
            if k == i {
                return true;
            }
            match self.above[k] {
                Some(p) => k = p,
                None => return false,
            }
        }
    }

    /// The centre of each stone together with all that stands through it.
    fn loads(&self, stones: &[Stone]) -> Vec<DVec3> {
        let mut sum: Vec<(DVec3, f64)> = stones
            .iter()
            .map(|s| (s.centre * s.weight, s.weight))
            .collect();
        for &i in self.order.iter().rev() {
            if let Some(p) = self.above[i] {
                let s = sum[i];
                sum[p].0 += s.0;
                sum[p].1 += s.1;
            }
        }
        sum.into_iter().map(|(c, w)| c / w).collect()
    }

    /// Whether the beds under stone `i` hold a weight centred at `c`. What
    /// itself stands through `i` carries nothing of it.
    fn holds(&self, stones: &[Stone], up: &[bool], i: usize, c: DVec3, friction: f64) -> bool {
        let beds: Vec<&Bed> = stones[i]
            .beds
            .iter()
            .filter(|b| {
                b.on.is_none_or(|k| up[k] && self.reached(k) && !self.on(k, i))
            })
            .collect();
        let still = match beds[..] {
            [] => false,
            [b] => b.slope <= friction,
            _ => true,
        };
        still
            && within(
                beds.iter().flat_map(|b| &b.corners).copied(),
                DVec2::new(c.x, c.z),
            )
    }
}

/// Whether `p` lies in the convex hull of `points`.
fn within(points: impl Iterator<Item = DVec2>, p: DVec2) -> bool {
    let mut q: Vec<DVec2> = points.collect();
    q.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    let half = |it: &mut dyn Iterator<Item = &DVec2>| {
        let mut h: Vec<DVec2> = Vec::new();
        for &v in it {
            while h.len() > 1
                && (h[h.len() - 1] - h[h.len() - 2]).perp_dot(v - h[h.len() - 1]) <= 0.0
            {
                h.pop();
            }
            h.push(v);
        }
        h.pop();
        h
    };
    let mut hull = half(&mut q.iter());
    hull.extend(half(&mut q.iter().rev()));
    hull.len() >= 3
        && (0..hull.len()).all(|i| {
            let (a, b) = (hull[i], hull[(i + 1) % hull.len()]);
            (b - a).perp_dot(p - a) >= -1e-9
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use og_core::math::double;

    fn bed(on: Option<usize>, x: [f64; 2], slope: f64) -> Bed {
        let (a, b) = (x[0].min(x[1]), x[0].max(x[1]));
        Bed {
            on,
            corners: [[a, 0.0], [b, 0.0], [b, 1.0], [a, 1.0]]
                .map(DVec2::from_array)
                .to_vec(),
            slope,
        }
    }

    /// Stones one metre long in a stack, each starting at its `x`.
    fn stack(x: &[f64]) -> Vec<bool> {
        let stones: Vec<Stone> = x
            .iter()
            .enumerate()
            .map(|(i, &a)| {
                let under = i.checked_sub(1);
                let b = under.map_or(a, |k| x[k]);
                Stone {
                    centre: DVec3::new(a + 0.5, i as f64 + 0.5, 0.5),
                    weight: 1.0,
                    beds: vec![bed(under, [a.max(b), a.min(b) + 1.0], 0.0)],
                }
            })
            .collect();
        standing(&stones, &[], 0.7)
    }

    #[test]
    fn a_stone_stands_while_its_centre_does() {
        assert_eq!(stack(&[0.0, 0.48]), [true, true]);
        assert_eq!(stack(&[0.0, 0.52]), [true, false]);
        // Each on the next holds, but the upper two together do not.
        assert_eq!(stack(&[0.0, 0.4, 0.8]), [true, true, false]);
        assert_eq!(stack(&[0.0, 0.2, 0.4]), [true, true, true]);
        // What stood on a fallen stone falls too.
        assert_eq!(stack(&[0.0, 0.6, 0.6]), [true, false, false]);
    }

    /// A half circle of nine wedges, 0.75 m to 1.17 m from its middle.
    fn arch(gone: &[usize], friction: f64) -> Vec<bool> {
        let (r, o) = (0.75f64, 1.17f64);
        let step = double::to_radians(20.0);
        // An annular sector's centre.
        let mid = 2.0 / 3.0 * (o * o * o - r * r * r) / (o * o - r * r) * double::sin(step / 2.0)
            / (step / 2.0);
        let joint = |on, k: usize| {
            let t = step * k as f64;
            let c = double::cos(t);
            bed(on, [r * c, o * c], double::tan(t).abs())
        };
        let stones: Vec<Stone> = (0..9usize)
            .map(|i| {
                let t = step * (i as f64 + 0.5);
                Stone {
                    centre: DVec3::new(mid * double::cos(t), mid * double::sin(t), 0.5),
                    weight: 1.0,
                    beds: vec![
                        joint(i.checked_sub(1), i),
                        joint((i < 8).then_some(i + 1), i + 1),
                    ],
                }
            })
            .collect();
        let gone: Vec<bool> = (0..9).map(|i| gone.contains(&i)).collect();
        standing(&stones, &gone, friction)
    }

    #[test]
    fn an_arch_stands_whole_and_keeps_what_its_springers_balance() {
        assert_eq!(arch(&[], 0.7), [true; 9]);
        // The centre of wedges up to an angle `a` lies at 0.975 sin(a) / a,
        // over the springer (0.75 m and out) up to 70 degrees: three.
        let (y, n) = (true, false);
        assert_eq!(arch(&[4], 1.0), [y, y, y, n, n, n, y, y, y]);
        // The third's bed lies at 40 degrees, steeper than 0.7.
        assert_eq!(arch(&[4], 0.7), [y, y, n, n, n, n, n, y, y]);
        // Without a springer its side falls up to where the other balances.
        assert_eq!(arch(&[0], 1.0), [n, n, n, n, n, n, y, y, y]);
    }
}
