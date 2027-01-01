//! What a wall promises whoever stands before it: its openings are clear,
//! its stones and its collision agree, and nothing hangs in the air.

use super::*;
use glam::Vec3;

fn masonry() -> Masonry {
    Masonry {
        course: 0.32,
        length: 0.55,
        vary: 0.5,
        bed: 0.26,
        joint: 0.012,
        recess: 0.018,
        ease: 0.012,
        rough: 0.012,
        relief: 0.008,
        chip: 0.15,
        chip_size: 0.06,
        snap: 0.6,
        bite: 0.5,
        tone: 0.2,
        hue: 0.03,
        turn: 2.0,
        form: Form::LIFE,
    }
}

fn square(side: f64) -> Vec<DVec2> {
    [[0.0, 0.0], [side, 0.0], [side, side], [0.0, side]]
        .map(DVec2::from_array)
        .to_vec()
}

fn round(sides: usize, r: f64) -> Vec<DVec2> {
    (0..sides)
        .map(|i| {
            let (s, c) = double::sin_cos(std::f64::consts::TAU * i as f64 / sides as f64);
            DVec2::new(r * c, r * s)
        })
        .collect()
}

/// Lays `ring`, its first face with `cut` and `broken`.
fn wall(ring: &[DVec2], thick: f64, top: f64, cut: &[Cut], broken: &[DVec2], seed: u64) -> Laid {
    let mut faces: Vec<Face> = faces(ring, 0.7).into_iter().map(|f| f.1).collect();
    faces[0].cuts = cut.to_vec();
    // The break goes on round the corners it reaches.
    if let (Some(a), Some(b)) = (broken.first(), broken.last()) {
        let n = faces.len();
        faces[1].broken = vec![DVec2::new(0.0, b.y), DVec2::new(3.0, top + 1.0)];
        faces[n - 1].broken = vec![DVec2::new(3.0, top + 1.0), DVec2::new(6.0, a.y)];
        faces[0].broken = broken.to_vec();
    }
    let m = masonry();
    let levels = courses(&faces, [0.0, top], &m, seed).unwrap();
    let mut out = Laid::default();
    for (i, f) in faces.iter().enumerate() {
        out.append(&lay(f, thick, &levels, &m, seed ^ i as u64).unwrap());
    }
    out
}

/// Where a ray from `p` along `d` first meets `m`.
fn hit(m: &Mesh, p: Vec3, d: Vec3) -> Option<f32> {
    let mut best: Option<f32> = None;
    for t in m.indices.as_chunks::<3>().0 {
        let [a, b, c] = t.map(|i| Vec3::from_array(m.positions[i as usize]));
        let (e1, e2) = (b - a, c - a);
        let h = d.cross(e2);
        let det = e1.dot(h);
        if det.abs() < 1e-12 {
            continue;
        }
        let s = p - a;
        let u = s.dot(h) / det;
        let q = s.cross(e1);
        let v = d.dot(q) / det;
        if u < 0.0 || v < 0.0 || u + v > 1.0 {
            continue;
        }
        let t = e2.dot(q) / det;
        if t > 1e-5 && best.is_none_or(|b| t < b) {
            best = Some(t);
        }
    }
    best
}

/// The part of `m` that crosses height `y`.
fn band(m: &Mesh, y: f32) -> Mesh {
    let mut out = m.clone();
    out.indices = m
        .indices
        .as_chunks::<3>()
        .0
        .iter()
        .filter(|t| {
            let h = t.map(|i| m.positions[i as usize][1]);
            h.iter().any(|v| *v >= y) && h.iter().any(|v| *v <= y)
        })
        .flatten()
        .copied()
        .collect();
    out
}

const GATE: Cut = Cut {
    s: [2.1, 3.6],
    y: [0.0, 2.6],
    rise: 0.75,
    ring: 0.42,
};

/// Half the clear width of `c` at height `y`.
fn half(c: &Cut, y: f64) -> f64 {
    let w = (c.s[1] - c.s[0]) / 2.0;
    if c.rise == 0.0 || y <= c.y[1] - c.rise {
        return w;
    }
    let r = (w * w + c.rise * c.rise) / (2.0 * c.rise);
    let up = y - (c.y[1] - r);
    (r * r - up * up).max(0.0).sqrt()
}

#[test]
fn nothing_stands_in_an_opening_s_clear_outline() {
    let low = Cut { rise: 0.3, ..GATE };
    let flat = Cut { rise: 0.0, ..GATE };
    for (cut, seed) in [(GATE, 1), (low, 2), (flat, 3), (GATE, 4)] {
        for thick in [0.4, 1.1] {
            let l = wall(&square(6.0), thick, 5.0, &[cut], &[], seed);
            for (name, m) in [
                ("stones", &l.stones),
                ("breaks", &l.breaks),
                ("core", &l.core),
                ("collision", &l.collision),
            ] {
                // Lines through the gate from in front to behind it.
                for j in 1..40 {
                    let y = cut.y[1] * f64::from(j) / 40.0;
                    let w = half(&cut, y) - 0.004;
                    for k in -4..=4 {
                        let x = (cut.s[0] + cut.s[1]) / 2.0 + w * f64::from(k) / 4.0;
                        let from = Vec3::new(x as f32, y as f32, 1.0);
                        let t = hit(m, from, Vec3::NEG_Z).unwrap_or(f32::INFINITY);
                        assert!(
                            f64::from(t) > 1.0 + thick + 0.01,
                            "seed {seed}, {thick} m: {name} in the gate at {x:.3}, {y:.3} ({t})"
                        );
                    }
                }
            }
        }
    }
}

/// Whether the collision lies no farther under `p` than a loose stone
/// stands over it.
fn below(c: &Mesh, p: Vec3, m: &Masonry) -> bool {
    hit(c, p, Vec3::NEG_Y).is_some_and(|t| f64::from(t) <= RUBBLE * m.course + 0.001)
}

#[test]
fn a_body_meets_the_wall_where_it_is_drawn() {
    let m = masonry();
    let broken =
        [[0.0, 4.6], [2.0, 4.2], [4.0, 3.4], [5.0, 1.6], [6.0, 2.2]].map(DVec2::from_array);
    // A face stands in by its roughness, a joint by its mortar's recess.
    let slack = (m.rough + m.relief + m.recess + 0.001) as f32;
    for (thick, breaks) in [(0.4, &[][..]), (1.1, &[][..]), (1.1, &broken[..])] {
        let l = wall(&square(6.0), thick, 5.0, &[GATE], breaks, 9);
        let (mut worst, mut seen, mut apart) = (0.0f32, 0, 0);
        // From before the wall, and from inside the ring at its back.
        for j in 0..100 {
            let y = 0.017 + 4.97 * j as f32 / 100.0;
            let shown = [&l.stones, &l.breaks, &l.core].map(|m| band(m, y));
            let body = band(&l.collision, y);
            for (k, inside) in (0..120).flat_map(|k| [(k, false), (k, true)]) {
                let side = if inside { thick as f32 + 0.02 } else { 0.0 };
                let from = Vec3::new(
                    side + 0.013 + (5.97 - 2.0 * side) * k as f32 / 120.0,
                    y,
                    if inside { -1.0 - thick as f32 } else { 1.0 },
                );
                let way = if inside { Vec3::Z } else { Vec3::NEG_Z };
                let drawn = shown
                    .iter()
                    .filter_map(|m| hit(m, from, way))
                    .min_by(f32::total_cmp);
                let solid = hit(&body, from, way);
                seen += 1;
                let gap = match (drawn, solid) {
                    (Some(a), Some(b)) if a > 2.5 && b > 2.5 => 0.0,
                    (Some(a), Some(b)) => (a - b).abs(),
                    (None, None) => 0.0,
                    _ => f32::INFINITY,
                };
                if gap <= slack {
                    worst = worst.max(gap);
                    continue;
                }
                // Over a break a body meets the loose stones' mean height:
                // a stone stands over it, a gap between two lies under it.
                let at = |t: f32| from + way * (t + 0.01);
                let loose = drawn.is_some_and(|a| below(&l.collision, at(a), &m))
                    || solid.is_some_and(|b| {
                        [&l.stones, &l.breaks, &l.core]
                            .into_iter()
                            .any(|d| below(d, at(b), &m))
                    });
                apart += usize::from(breaks.is_empty() || !loose);
            }
        }
        // What is left are the outlines of chips, of the arch's facets and
        // of a break's own edge.
        assert!(
            apart * 100 < seen,
            "{thick} m: {apart} of {seen} lines disagree (worst {worst} m)"
        );
    }
}

#[test]
fn a_break_leaves_no_stone_without_support() {
    // Broken far below the arch's crown: its middle cannot stand.
    let broken =
        [[0.0, 4.8], [1.6, 4.4], [2.6, 1.9], [4.4, 2.4], [6.0, 4.0]].map(DVec2::from_array);
    for seed in 0..6 {
        let l = wall(&square(6.0), 1.0, 5.0, &[GATE], &broken, seed);
        // Straight up over the gate's middle nothing is left.
        let up = hit(&l.collision, Vec3::new(2.85, 0.5, -0.5), Vec3::Y);
        assert_eq!(up, None, "seed {seed}: something hangs over the gate");
        // Under any point of the collision's underside stands more of it.
        let c = &l.collision;
        for t in c.indices.as_chunks::<3>().0 {
            let [a, b, d] = t.map(|i| Vec3::from_array(c.positions[i as usize]));
            let n = (b - a).cross(d - a);
            let mid = (a + b + d) / 3.0;
            // What its springers balance of the arch hangs over the gate.
            let arch = (GATE.s[0]..GATE.s[1]).contains(&f64::from(mid.x))
                && f64::from(mid.y) >= GATE.y[1] - GATE.rise;
            if n.y >= -0.9 * n.length() || mid.y < 0.05 || arch {
                continue;
            }
            let under = hit(c, mid + Vec3::Y * 0.01, Vec3::NEG_Y);
            assert!(under.is_some(), "seed {seed}: {mid} hangs");
        }
    }
}

#[test]
fn no_stone_hangs_far_past_what_carries_it() {
    // The arch's crown is gone, the wall beside it stands high.
    let broken =
        [[0.0, 4.8], [2.6, 4.6], [2.75, 2.0], [2.95, 2.0], [3.1, 4.6]].map(DVec2::from_array);
    let m = masonry();
    let mid = (GATE.s[0] + GATE.s[1]) / 2.0;
    // Each springer balances two wedges, up to 40 degrees: their back ends
    // there, and the longest stone on it hangs a third of its length on.
    let back = (GATE.rise + GATE.ring) * double::cos(double::to_radians(40.0));
    let least = back - m.length * (1.0 + 0.5 * m.vary) / 3.0;
    for seed in 0..12 {
        let l = wall(&square(6.0), 1.0, 5.0, &[GATE], &broken, seed);
        // The course over the arch, from its middle to both sides.
        for y in [3.06, 3.18, 3.3] {
            for way in [-1.0f32, 1.0] {
                let from = Vec3::new(mid as f32, y, -0.3);
                let t = hit(&l.collision, from, Vec3::X * way).unwrap();
                assert!(
                    f64::from(t) > least,
                    "seed {seed}: a stone {t} m from the middle at {y}, not {least}"
                );
            }
        }
    }
}

#[test]
fn a_round_wall_closes_and_every_stone_faces_out() {
    for (ring, cuts) in [
        (round(16, 4.0), vec![GATE]),
        (round(16, 4.0), vec![]),
        (square(6.0), vec![GATE]),
    ] {
        let l = wall(&ring, 1.0, 4.0, &cuts, &[], 5);
        for m in [&l.core, &l.collision] {
            assert!(m.volume() > 0.0);
        }
        // From outside, every line at the wall's middle is stopped.
        let mid = ring.iter().copied().sum::<DVec2>() / ring.len() as f64;
        for k in 0..360 {
            let (s, c) = double::sin_cos(f64::from(k) * std::f64::consts::TAU / 360.0);
            let from = Vec3::new((mid.x + 20.0 * c) as f32, 3.7, -(mid.y + 20.0 * s) as f32);
            let to = Vec3::new(-c as f32, 0.0, s as f32);
            let t = hit(&l.collision, from, to).expect("the wall closes");
            assert!(t < 19.0, "{k} degrees: a gap in the wall ({t})");
        }
        // A triangle's normals lie on its front, but for folds a
        // millimetre wide where a bevel meets a bend.
        for (name, m) in [
            ("stones", &l.stones),
            ("breaks", &l.breaks),
            ("core", &l.core),
        ] {
            for t in m.indices.as_chunks::<3>().0 {
                let [a, b, c] = t.map(|i| Vec3::from_array(m.positions[i as usize]));
                let n = (b - a).cross(c - a);
                let long = (b - a).length().max((c - b).length()).max((a - c).length());
                if n.length() < 1e-3 * long {
                    continue;
                }
                let s: Vec3 = t
                    .iter()
                    .map(|i| Vec3::from_array(m.normals[*i as usize]))
                    .sum();
                assert!(n.dot(s) > 0.0, "{name} face in at {a} {b} {c}: {n} {s}");
            }
        }
    }
}

#[test]
fn a_foot_on_a_break_stands_where_it_is_drawn() {
    let m = masonry();
    let broken =
        [[0.0, 4.6], [2.0, 4.2], [4.0, 3.4], [5.0, 1.6], [6.0, 2.2]].map(DVec2::from_array);
    let l = wall(&square(6.0), 1.1, 5.0, &[GATE], &broken, 9);
    let (mut high, mut low) = (0.0f32, 0);
    let worn = (m.recess + m.relief + m.chip_size) as f32;
    let (mut sum, mut seen) = (0.0, 0);
    for j in 0..40 {
        for k in 0..200 {
            let from = Vec3::new(
                0.313 + 5.4 * k as f32 / 200.0,
                8.0,
                -0.031 - 1.03 * j as f32 / 40.0,
            );
            let drawn = [&l.stones, &l.breaks, &l.core]
                .into_iter()
                .filter_map(|m| hit(m, from, Vec3::NEG_Y))
                .min_by(f32::total_cmp);
            // A line down the seam of two triangles may slip between them.
            let solid = [[0.0, 0.0], [0.003, 0.002], [-0.003, -0.002]]
                .into_iter()
                .filter_map(|[x, z]| hit(&l.collision, from + Vec3::new(x, 0.0, z), Vec3::NEG_Y))
                .min_by(f32::total_cmp);
            let (Some(drawn), Some(solid)) = (drawn, solid) else {
                continue;
            };
            high = high.max(solid - drawn);
            if (solid - drawn).abs() < 0.1 {
                sum += f64::from(solid - drawn);
                seen += 1;
            }
            // Down a joint or past a worn corner is no foothold.
            if drawn - solid < 0.1 {
                low += i32::from(drawn - solid > worn);
            }
        }
    }
    // Loose stones over their mean height; the gaps between them, joints
    // and mortar under it. On the whole a foot stands where it is drawn.
    let mean = sum / f64::from(seen);
    assert!(mean.abs() < 0.015, "{mean} m off on the mean");
    assert!(high <= (RUBBLE * m.course) as f32, "{high} m over");
    // A corner at the break may have lost more than a chip.
    assert!(low * 100 < seen, "{low} of {seen} footholds under {worn} m");
}

#[test]
fn a_heap_holds_what_the_wall_lost_and_leaves_the_gate_open() {
    let ring = round(16, 4.0);
    let mut f = faces(&ring, 0.7).remove(0).1;
    f.cuts = vec![GATE];
    f.broken = [[0.0, 3.6], [6.0, 3.8], [12.0, 1.4], [18.0, 2.6]]
        .map(DVec2::from_array)
        .to_vec();
    let (m, thick) = (masonry(), 1.0);
    let levels = courses(std::slice::from_ref(&f), [0.0, 4.0], &m, 3).unwrap();
    let l = lay(&f, thick, &levels, &m, 3).unwrap();
    // The ground falls away to one side.
    let ground = |p: DVec2| 0.1 * p.x;
    let whole = heap(&[(&f, &l.lost)], thick, 1.0, &ground, &m, 3).unwrap();
    let part = heap(&[(&f, &l.lost)], thick, 0.3, &ground, &m, 3).unwrap();
    let lost: f64 = l.lost.iter().map(|l| l.size.iter().product::<f64>()).sum();
    for (h, left) in [(&whole, 1.0), (&part, 0.3)] {
        // The earth's volume over the ground, column by column.
        let mut earth = 0.0;
        for t in h.core.indices.as_chunks::<3>().0 {
            let [a, b, c] = t.map(|i| Vec3::from_array(h.core.positions[i as usize]).as_dvec3());
            let n = (b - a).cross(c - a);
            assert!(n.y > 0.0, "the bank faces up");
            let over: f64 = [a, b, c]
                .iter()
                .map(|p| p.y - ground(DVec2::new(p.x, -p.z)))
                .sum();
            earth += n.y / 2.0 * over / 3.0;
        }
        let stones = h.stones.volume() + h.breaks.volume();
        let all = earth + stones;
        assert!(
            (all / (left * lost) - 1.0).abs() < 0.15,
            "{all} m3 lie there of {}",
            left * lost
        );
        // Through the gate along its middle, over the ground.
        let at = |s: f64, d: f64| {
            let p = Path::new(&f, [None, None]).unwrap().at(s, d);
            Vec3::new(p.x as f32, 0.0, -p.y as f32)
        };
        let mid = (GATE.s[0] + GATE.s[1]) / 2.0;
        let (a, b) = (at(mid, 1.5), at(mid, -2.0));
        for k in 0..60 {
            let p = a + (b - a) * (k as f32 / 60.0);
            let floor = ground(DVec2::new(f64::from(p.x), f64::from(-p.z))) as f32;
            let t = hit(&h.collision, p + Vec3::Y * 3.0, Vec3::NEG_Y);
            assert!(
                t.is_none_or(|t| 3.0 - t < floor + 0.01),
                "in the way at {p}"
            );
        }
    }
}

/// How deep `p` of the plan lies in the wall of the convex `ring`.
fn buried(ring: &[DVec2], thick: f64, p: DVec2) -> f64 {
    let n = ring.len();
    let inside = (0..n)
        .map(|i| {
            let e = (ring[(i + 1) % n] - ring[i]).normalize();
            e.perp_dot(p - ring[i])
        })
        .fold(f64::INFINITY, f64::min);
    inside.min(thick - inside)
}

#[test]
fn a_heap_lies_beside_its_walls_not_in_them() {
    let m = masonry();
    for (name, ring, thick) in [
        ("small round", round(16, 1.5), 1.0),
        ("round", round(16, 4.0), 1.0),
        ("small square", square(3.0), 1.0),
        ("square", square(6.0), 1.0),
    ] {
        let mut all: Vec<Face> = faces(&ring, 0.7).into_iter().map(|f| f.1).collect();
        for f in &mut all {
            f.broken = vec![DVec2::new(0.0, 2.0), DVec2::new(1.5, 1.6)];
        }
        let levels = courses(&all, [0.0, 4.0], &m, 3).unwrap();
        let laid: Vec<Laid> = (all.iter().enumerate())
            .map(|(i, f)| lay(f, thick, &levels, &m, 3 ^ i as u64).unwrap())
            .collect();
        let walls: Vec<(&Face, &[Lost])> = (all.iter().zip(&laid))
            .map(|(f, l)| (f, &l.lost[..]))
            .collect();
        let h = heap(&walls, thick, 0.5, &|_| 0.0, &m, 3).unwrap();
        for (part, mesh) in [
            ("stones", &h.stones),
            ("breaks", &h.breaks),
            ("earth", &h.core),
        ] {
            let deep = mesh
                .positions
                .iter()
                .map(|p| buried(&ring, thick, DVec2::new(p[0].into(), (-p[2]).into())))
                .fold(0.0, f64::max);
            assert!(deep < 0.09, "{name}: {part} {deep} m in the wall");
        }
        // The bank goes on round every corner it stands at.
        let earth = |p: DVec2| {
            hit(
                &h.core,
                Vec3::new(p.x as f32, 9.0, -p.y as f32),
                Vec3::NEG_Y,
            )
            .map_or(0.0, |t| 9.0 - t)
        };
        for (i, f) in all.iter().enumerate().filter(|(_, f)| !f.closed) {
            let c = f.points[0];
            let mid = ring.iter().sum::<DVec2>() / ring.len() as f64;
            let high = earth(c + (c - mid).normalize() * 0.1);
            assert!(high > 0.1, "{name}: {high} m of earth at corner {i}");
        }
        // Every stone lies on a whole face, its corners and its middle.
        let first = h.core.positions.len();
        for p in h.collision.positions[first..].as_chunks::<24>().0 {
            let over = |v: Vec3| v.y - earth(DVec2::new(v.x.into(), (-v.z).into())).max(0.0);
            let gap = (p.as_chunks::<4>().0.iter())
                .map(|face| {
                    let c = face.map(Vec3::from_array);
                    let middle = c.iter().sum::<Vec3>() / 4.0;
                    c.into_iter().map(over).fold(over(middle), f32::max)
                })
                .fold(f32::INFINITY, f32::min);
            assert!(gap < 0.002, "{name}: a stone {gap} m up at {:?}", p[0]);
        }
    }
}

#[test]
fn a_snapped_stone_leaves_what_it_did_not_lose() {
    let m = masonry();
    let mut f = Face {
        points: vec![DVec2::ZERO, DVec2::new(12.0, 0.0)],
        closed: false,
        corners: [None; 2],
        cuts: Vec::new(),
        broken: Vec::new(),
    };
    // One stone deep: nothing loose lies on its break.
    let thick = 0.12;
    let volume = |f: &Face, snap: f64| {
        let m = Masonry {
            snap,
            bed: 0.06,
            recess: 0.01,
            joint: 0.01,
            chip_size: 0.02,
            bite: 0.0,
            ..m
        };
        let levels = courses(std::slice::from_ref(f), [0.0, 5.0], &m, 2).unwrap();
        let l = lay(f, thick, &levels, &m, 2).unwrap();
        let lost: f64 = l.lost.iter().map(|l| l.size.iter().product::<f64>()).sum();
        // Its courses end upright, a snapped stone leans.
        let c = &l.collision;
        let leaning = c.indices.as_chunks::<3>().0.iter().filter(|t| {
            let [a, b, d] = t.map(|i| Vec3::from_array(c.positions[i as usize]));
            let n = (b - a).cross(d - a).normalize();
            n.x.abs() > 0.1 && n.y.abs() > 0.1
        });
        (l.collision.volume(), lost, leaning.count() / 2)
    };
    let (all, _, _) = volume(&f, 0.0);
    f.broken = [[0.0, 4.8], [5.0, 1.0], [12.0, 4.0]]
        .map(DVec2::from_array)
        .to_vec();
    let counts = [0.0, 1.0].map(|snap| {
        let (stands, lost, n) = volume(&f, snap);
        assert!(
            ((stands + lost) / all - 1.0).abs() < 0.01,
            "snap {snap}: {stands} m3 stand and {lost} fell of {all}"
        );
        n
    });
    assert_eq!(counts[0], 0);
    // Ten courses and more are crossed on each slope.
    assert!(counts[1] >= 8, "{} snapped", counts[1]);
}

#[test]
fn a_stone_s_beds_lie_level_on_every_upright_face_but_for_its_own_lean() {
    // How far each upright triangle's lines of equal v lean off level.
    let leans = |turn: f64| -> Vec<f64> {
        let m = Masonry {
            relief: 0.0,
            turn,
            ..masonry()
        };
        let mut faces: Vec<Face> = faces(&square(6.0), 0.7).into_iter().map(|f| f.1).collect();
        faces[0].cuts = vec![Cut { rise: 0.0, ..GATE }];
        let levels = courses(&faces, [0.0, 3.6], &m, 5).unwrap();
        let mut out = Vec::new();
        for f in &faces {
            let l = lay(f, 0.6, &levels, &m, 5).unwrap().stones;
            for t in l.indices.as_chunks::<3>().0 {
                let [a, b, c] = t.map(|i| Vec3::from_array(l.positions[i as usize]).as_dvec3());
                let [ta, tb, tc] = t.map(|i| f64::from(l.uvs[i as usize][1]));
                let n = (b - a).cross(c - a);
                if n.length() < 1e-4 || n.normalize().y.abs() > 0.02 {
                    continue;
                }
                let along = DVec3::Y.cross(n).normalize();
                // v over the face: g.x along it, g.y up it.
                let e = [b - a, c - a].map(|e| DVec2::new(e.dot(along), e.y));
                let (db, dc) = (tb - ta, tc - ta);
                let det = e[0].perp_dot(e[1]);
                let g = DVec2::new(db * e[1].y - dc * e[0].y, dc * e[0].x - db * e[1].x) / det;
                out.push(double::atan2(g.x, -g.y).to_degrees());
            }
        }
        out
    };
    let level = leans(0.0);
    assert!(level.len() > 500);
    // A float's rounding on the smallest facets.
    assert!(level.iter().all(|d| d.abs() < 0.5));
    let own = leans(12.0);
    assert!(own.iter().all(|d| d.abs() < 12.5));
    assert!(own.iter().any(|d| *d > 9.0) && own.iter().any(|d| *d < -9.0));
}
