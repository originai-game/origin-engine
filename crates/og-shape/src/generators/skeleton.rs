//! The weighted straight skeleton of a simple polygon (Aichholzer,
//! Aurenhammer, Alberts and Gärtner, *A Novel Type of Skeleton for
//! Polygons*, 1995; weighted edges after Eppstein and Erickson, *Raising
//! Roofs, Crashing Cycles, and Playing Pool*, 1999, as Kelly and Wonka use
//! them for roofs in *Interactive Architectural Modeling with Procedural
//! Extrusions*, 2011), traced by the wavefront's edge and split events
//! (Felkel and Obdržálek, *Straight Skeleton Implementation*, 1998).
//! Written here from the papers; no code is taken from an implementation.
//!
//! Each edge moves inwards along its normal at its own speed per unit of
//! time; a speed of 0 holds it still, so the face it sweeps is vertical
//! when time is read as height (a gable). When an edge shrinks to a point
//! its neighbours meet there (an edge event); when a reflex corner reaches
//! another edge the wavefront splits in two (a split event). Every event is
//! found again from the current wavefront after each one, which costs
//! O(n²) per event and suits footprints of up to a few hundred corners.
//!
//! The skeleton can stop at a time: what is left of the wavefront is
//! returned as polygons, so a roof can change its pitch there (a mansard).
//! f64 with basic arithmetic only, so every host gives the same bits.

use glam::DVec2;

/// What lies across one side of a face.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Across {
    /// The polygon's outside (the face's own edge).
    Outside,
    /// Another edge's face.
    Face(usize),
    /// The wavefront where the skeleton stopped.
    Stop,
}

/// The face an edge swept: its corners as (position, time), counter-
/// clockwise seen from above, from the edge's start; `across[k]` is what
/// lies across the side from corner `k` to corner `k + 1`.
#[derive(Clone, Debug, PartialEq)]
pub struct SkeletonFace {
    pub edge: usize,
    pub points: Vec<(DVec2, f64)>,
    pub across: Vec<Across>,
}

/// What is left of the wavefront where the skeleton stopped: a polygon,
/// counter-clockwise, and the edge of the input each of its edges is.
#[derive(Clone, Debug, PartialEq)]
pub struct Remnant {
    pub points: Vec<DVec2>,
    pub edges: Vec<usize>,
}

/// A skeleton: one face per edge of the input (an edge whose face is
/// empty has none), and the wavefront left where it stopped.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Skeleton {
    pub faces: Vec<SkeletonFace>,
    pub remnants: Vec<Remnant>,
}

/// A wavefront corner: where it was at `t0` and its velocity, the edges
/// before and after it, and the node it set out from.
#[derive(Clone, Copy, Debug)]
struct Vertex {
    p0: DVec2,
    t0: f64,
    v: DVec2,
    left: usize,
    right: usize,
    node: usize,
}

impl Vertex {
    fn at(&self, t: f64) -> DVec2 {
        self.p0 + self.v * (t - self.t0)
    }
}

/// An arc of the skeleton: two nodes, the faces either side.
#[derive(Clone, Copy, Debug)]
struct Arc {
    a: usize,
    b: usize,
    faces: [usize; 2],
}

struct Trace {
    /// Input edges: unit direction, inward normal, offset and speed.
    dir: Vec<DVec2>,
    normal: Vec<DVec2>,
    offset: Vec<f64>,
    speed: Vec<f64>,
    nodes: Vec<(DVec2, f64)>,
    arcs: Vec<Arc>,
    eps: f64,
}

impl Trace {
    /// The velocity of a corner between edges `l` and `r`: it stays on
    /// both moving lines. Antiparallel lines (two wavefronts that have just
    /// met) give none, and the corner is closed by the event at its time.
    fn velocity(&self, l: usize, r: usize) -> DVec2 {
        let (a, b) = (self.normal[l], self.normal[r]);
        let d = a.perp_dot(b);
        if d.abs() < 1e-12 {
            if a.dot(b) > 0.0 {
                // Collinear and the same way (only at equal speeds,
                // merged away beforehand): it moves with them.
                return a * self.speed[l];
            }
            return DVec2::ZERO;
        }
        let (sa, sb) = (self.speed[l], self.speed[r]);
        DVec2::new((sa * b.y - sb * a.y) / d, (a.x * sb - b.x * sa) / d)
    }

    fn node(&mut self, p: DVec2, t: f64) -> usize {
        self.nodes.push((p, t));
        self.nodes.len() - 1
    }

    fn arc(&mut self, a: usize, b: usize, l: usize, r: usize) {
        self.arcs.push(Arc {
            a,
            b,
            faces: [l, r],
        });
    }
}

/// An event found on the current wavefront.
#[derive(Clone, Copy, Debug)]
enum Event {
    /// The edge after corner `i` of loop `lav` shrinks to a point.
    Edge { lav: usize, i: usize },
    /// Corner `i` of loop `lav` reaches the edge after corner `j`.
    Split { lav: usize, i: usize, j: usize },
}

/// The straight skeleton of `poly` (a simple polygon, counter-clockwise,
/// no three consecutive corners on one line at the same speed), its edge
/// `i` (corner `i` to corner `i + 1`) moving at `speed[i]`, stopped at
/// `stop` when given.
pub fn skeleton(poly: &[DVec2], speed: &[f64], stop: Option<f64>) -> Result<Skeleton, String> {
    let n = poly.len();
    if n < 3 {
        return Err(format!(
            "a skeleton needs a polygon of 3 or more corners, not {n}"
        ));
    }
    if speed.len() != n {
        return Err(format!(
            "a skeleton needs one speed per edge: {} for {n} edges",
            speed.len()
        ));
    }
    if let Some(s) = speed.iter().find(|s| !(s.is_finite() && **s >= 0.0)) {
        return Err(format!("an edge's speed is 0 or more, not {s}"));
    }
    let area2: f64 = (0..n).map(|i| poly[i].perp_dot(poly[(i + 1) % n])).sum();
    if area2 <= 0.0 {
        return Err("a skeleton's polygon runs counter-clockwise".into());
    }
    let (lo, hi) = poly.iter().fold(
        (DVec2::splat(f64::INFINITY), DVec2::splat(f64::NEG_INFINITY)),
        |(a, b), p| (a.min(*p), b.max(*p)),
    );
    let scale = (hi - lo).max_element().max(1e-6);
    let mut tr = Trace {
        dir: Vec::with_capacity(n),
        normal: Vec::with_capacity(n),
        offset: Vec::with_capacity(n),
        speed: speed.to_vec(),
        nodes: Vec::new(),
        arcs: Vec::new(),
        eps: scale * 1e-9,
    };
    for i in 0..n {
        let d = poly[(i + 1) % n] - poly[i];
        let len = d.length();
        if len <= tr.eps {
            return Err(format!("a skeleton's edge {i} has no length"));
        }
        let d = d / len;
        let nrm = d.perp();
        tr.dir.push(d);
        tr.normal.push(nrm);
        tr.offset.push(nrm.dot(poly[i]));
    }
    let mut verts: Vec<Vertex> = Vec::new();
    let mut lav: Vec<usize> = Vec::with_capacity(n);
    for (i, &p) in poly.iter().enumerate() {
        let node = tr.node(p, 0.0);
        let l = (i + n - 1) % n;
        verts.push(Vertex {
            p0: p,
            t0: 0.0,
            v: tr.velocity(l, i),
            left: l,
            right: i,
            node,
        });
        lav.push(i);
    }
    let mut lavs: Vec<Vec<usize>> = vec![lav];
    let mut now = 0.0f64;
    let mut remnants = Vec::new();
    let mut guard = 0usize;
    loop {
        lavs.retain(|l| !l.is_empty());
        if lavs.is_empty() {
            break;
        }
        guard += 1;
        if guard > 16 * n * n + 64 {
            return Err("the skeleton's wavefront did not close".into());
        }
        // A loop the wavefront has flattened to a line (two fronts that met
        // along a ridge) closes at once.
        if let Some(k) = lavs
            .iter()
            .position(|l| l.len() >= 3 && flat(&verts, l, now, tr.eps * scale * 1e3))
        {
            let l = lavs.swap_remove(k);
            collapse(&mut tr, &verts, &l, now);
            continue;
        }
        // Loops of fewer than three corners close at once.
        if let Some(k) = lavs.iter().position(|l| l.len() < 3) {
            let l = lavs.swap_remove(k);
            if l.len() == 2 {
                let (a, b) = (verts[l[0]], verts[l[1]]);
                tr.arc(a.node, b.node, a.right, a.left);
            }
            continue;
        }
        let next = next_event(&tr, &verts, &lavs, now);
        let stop_here = match (next, stop) {
            (_, Some(s)) if next.is_none_or(|(t, _)| t > s + tr.eps) => Some(s),
            (None, None) => {
                return Err("the skeleton's wavefront stands still: an edge must move".into());
            }
            _ => None,
        };
        if let Some(s) = stop_here {
            for l in lavs.drain(..) {
                let mut points = Vec::with_capacity(l.len());
                let mut edges = Vec::with_capacity(l.len());
                let mut ends = Vec::with_capacity(l.len());
                for &vi in &l {
                    let v = verts[vi];
                    let p = v.at(s.max(v.t0));
                    let end = tr.node(p, s);
                    tr.arc(v.node, end, v.right, v.left);
                    points.push(p);
                    edges.push(v.right);
                    ends.push(end);
                }
                remnants.push((points, edges, ends));
            }
            break;
        }
        let (t, ev) = next.expect("an event");
        now = now.max(t);
        match ev {
            Event::Edge { lav, i } => {
                let l = &lavs[lav];
                let k = l.len();
                let (ai, bi) = (l[i], l[(i + 1) % k]);
                let (a, b) = (verts[ai], verts[bi]);
                let p = (a.at(now) + b.at(now)) / 2.0;
                let x = tr.node(p, now);
                if k == 3 {
                    for &vi in l {
                        let v = verts[vi];
                        tr.arc(v.node, x, v.right, v.left);
                    }
                    lavs.swap_remove(lav);
                    continue;
                }
                tr.arc(a.node, x, a.right, a.left);
                tr.arc(b.node, x, b.right, b.left);
                let c = Vertex {
                    p0: p,
                    t0: now,
                    v: tr.velocity(a.left, b.right),
                    left: a.left,
                    right: b.right,
                    node: x,
                };
                verts.push(c);
                let ci = verts.len() - 1;
                let l = &mut lavs[lav];
                if i + 1 < k {
                    l[i] = ci;
                    l.remove(i + 1);
                } else {
                    // The edge after the last corner ends at the first.
                    l[i] = ci;
                    l.remove(0);
                }
            }
            Event::Split { lav, i, j } => {
                let l = lavs[lav].clone();
                let k = l.len();
                let v = verts[l[i]];
                let e = verts[l[j]].right;
                let p = v.at(now);
                let x = tr.node(p, now);
                tr.arc(v.node, x, v.right, v.left);
                // V2 after the edge's start corner A, V1 before its end B.
                let v1 = Vertex {
                    p0: p,
                    t0: now,
                    v: tr.velocity(v.left, e),
                    left: v.left,
                    right: e,
                    node: x,
                };
                let v2 = Vertex {
                    p0: p,
                    t0: now,
                    v: tr.velocity(e, v.right),
                    left: e,
                    right: v.right,
                    node: x,
                };
                verts.push(v1);
                let i1 = verts.len() - 1;
                verts.push(v2);
                let i2 = verts.len() - 1;
                // Loop one: V2, the corners after V up to A.
                let mut one = vec![i2];
                let mut at = (i + 1) % k;
                loop {
                    one.push(l[at]);
                    if at == j {
                        break;
                    }
                    at = (at + 1) % k;
                }
                // Loop two: V1, B and the corners after it up to before V.
                let mut two = vec![i1];
                let mut at = (j + 1) % k;
                while at != i {
                    two.push(l[at]);
                    at = (at + 1) % k;
                }
                lavs[lav] = one;
                lavs.push(two);
            }
        }
    }
    let mut faces = Vec::new();
    for e in 0..n {
        if let Some(f) = face(&tr, e, n, &remnants)? {
            faces.push(f);
        }
    }
    Ok(Skeleton {
        faces,
        remnants: remnants
            .into_iter()
            .map(|(points, edges, _)| Remnant { points, edges })
            .collect(),
    })
}

/// Whether loop `l` encloses no area at time `t`.
fn flat(verts: &[Vertex], l: &[usize], t: f64, tol: f64) -> bool {
    let k = l.len();
    let a2: f64 = (0..k)
        .map(|i| verts[l[i]].at(t).perp_dot(verts[l[(i + 1) % k]].at(t)))
        .sum();
    a2.abs() <= tol
}

/// Closes a flattened loop (a tree of ridges where fronts met): its
/// corners meet at one node per distinct place, and each stretch between
/// two nodes is an arc between the two edges that reached it from either
/// side.
fn collapse(tr: &mut Trace, verts: &[Vertex], l: &[usize], now: f64) {
    let k = l.len();
    let tol = tr.eps * 1e3;
    let pts: Vec<DVec2> = l.iter().map(|&i| verts[i].at(now)).collect();
    let mut stops: Vec<(DVec2, usize)> = Vec::new();
    let mut of = vec![0usize; k];
    for i in 0..k {
        let v = verts[l[i]];
        of[i] = match stops.iter().position(|s| s.0.distance(pts[i]) <= tol) {
            Some(s) => s,
            None => {
                let x = tr.node(pts[i], now);
                stops.push((pts[i], x));
                stops.len() - 1
            }
        };
        tr.arc(v.node, stops[of[i]].1, v.right, v.left);
    }
    // Each loop edge's stretches, by the nodes on it in order.
    let mut cover: std::collections::BTreeMap<(usize, usize), Vec<usize>> = Default::default();
    for i in 0..k {
        let (p, q) = (of[i], of[(i + 1) % k]);
        if p == q {
            continue;
        }
        let (a, b) = (stops[p].0, stops[q].0);
        let d = (b - a).normalize();
        let len = a.distance(b);
        let mut on: Vec<(f64, usize)> = stops
            .iter()
            .enumerate()
            .filter_map(|(s, &(x, _))| {
                let t = (x - a).dot(d);
                (t >= -tol && t <= len + tol && (x - a).perp_dot(d).abs() <= tol).then_some((t, s))
            })
            .collect();
        on.sort_by(|x, y| x.0.total_cmp(&y.0));
        let e = verts[l[i]].right;
        for w in on.windows(2) {
            let (s0, s1) = (w[0].1, w[1].1);
            cover.entry((s0.min(s1), s0.max(s1))).or_default().push(e);
        }
    }
    for ((s0, s1), edges) in cover {
        if let [f, r, ..] = edges[..]
            && f != r
        {
            tr.arc(stops[s0].1, stops[s1].1, f, r);
        }
    }
}

/// The earliest event on the wavefront at or after `now`.
fn next_event(tr: &Trace, verts: &[Vertex], lavs: &[Vec<usize>], now: f64) -> Option<(f64, Event)> {
    let mut best: Option<(f64, Event)> = None;
    let offer = |best: &mut Option<(f64, Event)>, t: f64, ev: Event| {
        if best.is_none_or(|(b, _)| t < b - tr.eps) {
            *best = Some((t, ev));
        }
    };
    for (li, l) in lavs.iter().enumerate() {
        let k = l.len();
        for i in 0..k {
            let (a, b) = (verts[l[i]], verts[l[(i + 1) % k]]);
            let d = tr.dir[a.right];
            // The edge's length along its direction, linear in time.
            let len = (b.at(now) - a.at(now)).dot(d);
            let rate = (b.v - a.v).dot(d);
            if len <= tr.eps {
                offer(&mut best, now, Event::Edge { lav: li, i });
            } else if rate < -1e-12 {
                offer(&mut best, now - len / rate, Event::Edge { lav: li, i });
            }
        }
        for i in 0..k {
            let v = verts[l[i]];
            if tr.dir[v.left].perp_dot(tr.dir[v.right]) >= -1e-12 {
                continue;
            }
            let p = v.at(now);
            for j in 0..k {
                let (a, b) = (verts[l[j]], verts[l[(j + 1) % k]]);
                let e = a.right;
                if e == v.left || e == v.right {
                    continue;
                }
                let nrm = tr.normal[e];
                // Distance from the moving line, and how fast it closes.
                let dist = nrm.dot(p) - tr.offset[e] - tr.speed[e] * now;
                let rate = nrm.dot(v.v) - tr.speed[e];
                if dist < -tr.eps || rate >= -1e-12 {
                    continue;
                }
                let t = now + (dist.max(0.0) / -rate);
                if best.is_some_and(|(bt, _)| t >= bt - tr.eps) {
                    continue;
                }
                let x = v.at(t);
                let d = tr.dir[e];
                let (pa, pb) = (a.at(t), b.at(t));
                let tol = tr.eps * 1e3;
                if (x - pa).dot(d) >= -tol && (pb - x).dot(d) >= -tol {
                    offer(&mut best, t, Event::Split { lav: li, i, j });
                }
            }
        }
    }
    best
}

/// Edge `e`'s face: its edge, then the arcs on its side from its end back
/// to its start (and the stopped wavefront between them).
fn face(
    tr: &Trace,
    e: usize,
    n: usize,
    remnants: &[(Vec<DVec2>, Vec<usize>, Vec<usize>)],
) -> Result<Option<SkeletonFace>, String> {
    // Edges of the face's boundary other than its own: (from, to, across).
    let mut links: Vec<(usize, usize, Across)> = Vec::new();
    for arc in &tr.arcs {
        if arc.a == arc.b {
            continue;
        }
        let [l, r] = arc.faces;
        if l == e && r != e {
            links.push((arc.a, arc.b, Across::Face(r)));
        } else if r == e && l != e {
            links.push((arc.a, arc.b, Across::Face(l)));
        }
    }
    for (_, edges, ends) in remnants {
        let k = edges.len();
        for i in 0..k {
            if edges[i] == e {
                links.push((ends[i], ends[(i + 1) % k], Across::Stop));
            }
        }
    }
    let (start, end) = (e, (e + 1) % n);
    let mut points = vec![(tr.nodes[start].0, 0.0), (tr.nodes[end].0, 0.0)];
    let mut across = vec![Across::Outside];
    let mut used = vec![false; links.len()];
    let mut at = end;
    let mut guard = 0;
    while at != start {
        guard += 1;
        if guard > links.len() + 1 {
            return Err(format!("the skeleton's face of edge {e} does not close"));
        }
        let Some((k, next, what)) = links.iter().enumerate().find_map(|(k, &(a, b, w))| {
            if used[k] {
                None
            } else if a == at {
                Some((k, b, w))
            } else if b == at {
                Some((k, a, w))
            } else {
                None
            }
        }) else {
            // A face pinched to nothing (an edge the wavefront ate at once).
            return Ok(None);
        };
        used[k] = true;
        across.push(what);
        if next != start {
            points.push(tr.nodes[next]);
        }
        at = next;
    }
    // Drop corners a degenerate arc left on top of each other.
    let mut pts: Vec<(DVec2, f64)> = Vec::with_capacity(points.len());
    let mut acr: Vec<Across> = Vec::with_capacity(points.len());
    for (k, p) in points.iter().enumerate() {
        if let Some(q) = pts.last()
            && q.0.distance(p.0) <= tr.eps
            && (q.1 - p.1).abs() <= tr.eps
        {
            // The side leaving the dropped corner leaves the kept one.
            *acr.last_mut().expect("a kept corner") = across[k];
            continue;
        }
        pts.push(*p);
        acr.push(across[k]);
    }
    while pts.len() > 1 {
        let (f, l) = (pts[0], pts[pts.len() - 1]);
        if f.0.distance(l.0) <= tr.eps && (f.1 - l.1).abs() <= tr.eps {
            pts.pop();
            acr.pop();
        } else {
            break;
        }
    }
    if pts.len() < 3 {
        return Ok(None);
    }
    Ok(Some(SkeletonFace {
        edge: e,
        points: pts,
        across: acr,
    }))
}
