//! `og.procgen.pipes`: every run joins its ports with room for its bends,
//! clear of what it goes round and of the others, held often enough or
//! saying where not; and
//! what changes elsewhere leaves it be.

use og_api::wire::{self, PipeObstacle, PipePort, PipeRun, PipesDesc, PipesResult};
use og_core::glam::{DVec3, Quat, Vec3};
use og_generation::og_procgen_pipes;

fn lay(d: &PipesDesc) -> Result<PipesResult, String> {
    og_procgen_pipes(Some(&wire::encode_value(d)))
}

fn solid(position: [f32; 3], size: [f32; 3], clear: f64, holds: bool) -> PipeObstacle {
    PipeObstacle {
        position: position.into(),
        size: size.into(),
        clear,
        holds,
        ..PipeObstacle::default()
    }
}

fn port(at: [f32; 3], out: Vec3) -> PipePort {
    PipePort { at: at.into(), out }
}

fn run(from: PipePort, to: PipePort, radius: f64, bend: f64) -> PipeRun {
    PipeRun {
        from,
        to,
        radius,
        bend,
        clear: 0.05,
        spacing: 1.5,
        way: Vec::new(),
    }
}

/// A plant room 8 by 4 by 6 m: a floor, a ceiling and walls, two machines
/// and a turned cabinet between them, joined by five runs.
fn plant() -> PipesDesc {
    let mut turned = solid([4.0, 1.0, 1.4], [0.8, 2.0, 0.8], 0.3, false);
    turned.quaternion = Quat::from_xyzw(0.0, 0.295_52, 0.0, 0.955_336);
    let up = Vec3::Y;
    PipesDesc {
        min: Vec3::ZERO,
        max: Vec3::new(8.0, 4.0, 6.0),
        reach: 2.2,
        obstacles: vec![
            solid([4.0, -0.1, 3.0], [8.4, 0.2, 6.4], 0.0, true),
            solid([4.0, 4.1, 3.0], [8.4, 0.2, 6.4], 0.0, true),
            solid([-0.1, 2.0, 3.0], [0.2, 4.0, 6.0], 0.0, true),
            solid([8.1, 2.0, 3.0], [0.2, 4.0, 6.0], 0.0, true),
            // The machines, with room to walk round them.
            solid([1.6, 0.8, 3.0], [1.2, 1.6, 2.0], 0.6, false),
            solid([6.4, 0.6, 3.2], [1.4, 1.2, 2.0], 0.6, false),
            turned,
        ],
        runs: vec![
            run(
                port([1.4, 1.6, 2.5], up),
                port([6.0, 1.2, 2.5], up),
                0.08,
                0.24,
            ),
            run(
                port([1.8, 1.6, 3.5], up),
                port([6.8, 1.2, 3.9], up),
                0.05,
                0.15,
            ),
            run(
                port([2.2, 0.6, 3.0], Vec3::X),
                port([5.7, 0.4, 3.2], -Vec3::X),
                0.04,
                0.12,
            ),
            run(
                port([1.2, 1.6, 3.2], up),
                port([0.0, 2.6, 5.5], Vec3::X),
                0.02,
                0.1,
            ),
            run(
                port([6.4, 1.2, 3.1], up),
                port([8.0, 2.0, 0.6], -Vec3::X),
                0.1,
                0.4,
            ),
        ],
        ..PipesDesc::default()
    }
}

/// Points 2 cm apart along a run's middle, bent round its corners, and the
/// straight each is on.
fn middle(way: &[Vec3], bend: f64) -> Vec<(DVec3, usize)> {
    let p: Vec<DVec3> = way.iter().map(|p| p.as_dvec3()).collect();
    let mut out = Vec::new();
    for i in 1..p.len() {
        let along = (p[i] - p[i - 1]).normalize();
        let from = p[i - 1] + if i > 1 { along * bend } else { DVec3::ZERO };
        let to = p[i]
            - if i + 1 < p.len() {
                along * bend
            } else {
                DVec3::ZERO
            };
        assert!((to - from).dot(along) > -1e-5, "corners too near: {way:?}");
        let n = (from.distance(to) / 0.02).ceil().max(1.0);
        out.extend((0..=n as u32).map(|k| (from.lerp(to, f64::from(k) / n), i - 1)));
        if i + 1 < p.len() {
            let next = (p[i + 1] - p[i]).normalize();
            assert!(along.dot(next).abs() < 1e-5, "not square: {way:?}");
            let centre = to + next * bend;
            out.extend((1..12).map(|k| {
                let (s, c) = og_core::math::double::sin_cos(f64::from(k) * 0.131);
                (centre + (along * s - next * c) * bend, i)
            }));
        }
    }
    out
}

fn from_box(o: &PipeObstacle, p: DVec3) -> f64 {
    let q = o.quaternion.as_dquat().inverse() * (p - o.position.as_dvec3());
    let half = o.size.as_dvec3() / 2.0;
    q.distance(q.clamp(-half, half))
}

/// Everything a laid plant promises, measured from its corners.
fn check(d: &PipesDesc, r: &PipesResult) {
    let ways: Vec<_> = (r.runs.iter().zip(&d.runs))
        .map(|(w, run)| middle(&w.way, run.bend))
        .collect();
    for (i, run) in d.runs.iter().enumerate() {
        let (way, points) = (&r.runs[i].way, &ways[i]);
        let last = way.len() - 1;
        assert!(way[0].distance(run.from.at) < 1e-5 && way[last].distance(run.to.at) < 1e-5);
        assert!((way[1] - way[0]).normalize().dot(run.from.out) > 0.999);
        assert!((way[last - 1] - way[last]).normalize().dot(run.to.out) > 0.999);
        for (k, o) in d.obstacles.iter().enumerate() {
            let need = run.radius + run.clear.max(o.clear);
            for (p, straight) in points {
                let far = from_box(o, *p);
                // Within the room of what a run ends on: on the straight
                // from that end only, and out of the thing itself.
                let ends = [(run.from.at, 0), (run.to.at, last - 1)];
                let home =
                    (ends.iter()).any(|(e, n)| n == straight && from_box(o, e.as_dvec3()) < need);
                assert!(
                    far > need - 1e-4
                        || home
                            && (far > 1e-4
                                || p.distance(way[0].as_dvec3())
                                    .min(p.distance(way[last].as_dvec3()))
                                    < 1e-4),
                    "run {i} is {far:.3} m from obstacle {k} at {p}, not {need:.3}"
                );
            }
        }
        for j in 0..i {
            let o = &d.runs[j];
            let need = run.radius + o.radius + run.clear.max(o.clear);
            let near = (points.iter())
                .flat_map(|(p, _)| ways[j].iter().map(|(q, _)| p.distance(*q)))
                .fold(f64::MAX, f64::min);
            assert!(
                near > need - 1e-3,
                "runs {j} and {i} come within {near:.3} m"
            );
        }
        // Along the run, its ends and supports are no further apart.
        let along = |at: Vec3| {
            let near = |k: &usize| points[*k].0.distance(at.as_dvec3());
            let k = (0..points.len())
                .min_by(|a, b| near(a).total_cmp(&near(b)))
                .unwrap();
            assert!(near(&k) < 0.02, "a support off its run at {at}");
            (points.windows(2).take(k))
                .map(|w| w[0].0.distance(w[1].0))
                .sum::<f64>()
        };
        let mut at = vec![0.0];
        at.extend(r.runs[i].supports.iter().map(|s| along(s.at)));
        at.push(along(way[last]));
        assert!((at[at.len() - 1] - r.runs[i].length).abs() < 0.03);
        let mut unheld = r.runs[i].unheld.iter().peekable();
        for s in at.windows(2) {
            let gap = s[1] - s[0];
            assert!(gap > -1e-9, "{at:?}");
            let Some(u) = unheld.next_if(|u| (along(u.from) - s[0]).abs() < 0.03) else {
                assert!(gap < run.spacing + 0.04, "run {i} hangs over {gap} m");
                continue;
            };
            assert!((along(u.to) - s[1]).abs() < 0.03 && u.length > run.spacing);
            assert!((u.length - gap).abs() < 0.04);
        }
        assert!(
            unheld.next().is_none(),
            "run {i} has a span between no supports"
        );
        for s in &r.runs[i].supports {
            let stands =
                (d.obstacles.iter()).any(|o| o.holds && from_box(o, s.foot.as_dvec3()) < 1e-4);
            assert!(stands && f64::from(s.at.distance(s.foot)) < d.reach + 1e-4);
            let lean = og_core::math::acos((s.at - s.foot).normalize().dot(s.face).min(1.0));
            assert!(f64::from(lean.to_degrees()) < d.lean + 0.1, "{s:?}");
        }
    }
    // Rods go clear of the other runs and of each other.
    let rods: Vec<(usize, Vec<DVec3>)> = (r.runs.iter().enumerate())
        .flat_map(|(i, r)| r.supports.iter().map(move |s| (i, s)))
        .map(|(i, s)| {
            let (at, foot) = (s.at.as_dvec3(), s.foot.as_dvec3());
            (
                i,
                (0..=200)
                    .map(|k| at.lerp(foot, f64::from(k) / 200.0))
                    .collect(),
            )
        })
        .collect();
    let near = |a: &[DVec3], b: &mut dyn Iterator<Item = DVec3>| {
        b.flat_map(|q| a.iter().map(move |p| p.distance(q)))
            .fold(f64::MAX, f64::min)
    };
    for (k, (i, rod)) in rods.iter().enumerate() {
        for (j, o) in rods[..k].iter() {
            let far = near(rod, &mut o.iter().copied());
            assert!(
                far > d.strut - 1e-3,
                "supports of {i} and {j} {far:.3} m apart"
            );
        }
        for (j, way) in ways.iter().enumerate().filter(|(j, _)| j != i) {
            let far = near(rod, &mut way.iter().map(|(p, _)| *p));
            let need = d.runs[j].radius + d.strut / 2.0;
            assert!(
                far > need - 1e-3,
                "a support of {i} goes {far:.3} m from run {j}"
            );
        }
    }
}

#[test]
fn runs_join_their_ports_clear_of_all_and_held() {
    let d = plant();
    check(&d, &lay(&d).unwrap());
    // Wide bends, and ports that face each other out of line.
    let mut d = plant();
    d.runs.truncate(1);
    d.obstacles.truncate(4);
    d.runs[0] = run(
        port([2.0, 2.0, 3.0], Vec3::X),
        port([5.0, 2.0, 3.3], -Vec3::X),
        0.1,
        0.6,
    );
    let r = lay(&d).unwrap();
    check(&d, &r);
    assert!(r.runs[0].way.len() > 4, "{:?}", r.runs[0].way);
    // A floor of two slabs, the run along where they meet.
    d.obstacles = vec![
        solid([4.0, -0.1, 1.4975], [8.4, 0.2, 2.995], 0.0, true),
        solid([4.0, -0.1, 4.4925], [8.4, 0.2, 2.995], 0.0, true),
    ];
    d.runs[0].to.at.z = 3.0;
    let r = lay(&d).unwrap();
    check(&d, &r);
    assert_eq!(r.runs[0].supports.len(), 1);
}

#[test]
fn a_run_is_laid_and_says_where_nothing_holds_it() {
    let mut d = plant();
    d.reach = 1.2;
    // A floor with a gap from 3 m to 6 m.
    d.obstacles = vec![
        solid([1.5, -0.1, 3.0], [3.0, 0.2, 6.0], 0.0, true),
        solid([7.0, -0.1, 3.0], [2.0, 0.2, 6.0], 0.0, true),
    ];
    d.runs = vec![run(
        port([0.2, 1.0, 3.0], Vec3::X),
        port([7.8, 1.0, 3.0], -Vec3::X),
        0.05,
        0.15,
    )];
    let r = lay(&d).unwrap();
    check(&d, &r);
    let [u] = &r.runs[0].unheld[..] else {
        panic!("{:?}", r.runs[0].unheld)
    };
    assert!(u.from.x > 2.9 && u.from.x <= 3.0 && u.to.x >= 6.0 && u.to.x < 6.1);
    // From halfway, down and along to the floor's edge.
    let half = f64::from(u.to.x - u.from.x) / 2.0;
    let want = (1.0 + half * half).sqrt();
    assert!((u.nearest.unwrap() - want).abs() < 0.05, "{:?}", u.nearest);
    // A support as long as it takes, but not where the floor is not.
    d.runs[0].spacing = 3.2;
    let r = lay(&d).unwrap();
    check(&d, &r);
    assert!(r.runs[0].unheld.is_empty());
    // Nothing holds at all.
    d.obstacles.iter_mut().for_each(|o| o.holds = false);
    let r = lay(&d).unwrap();
    let w = &r.runs[0];
    assert!(w.supports.is_empty() && w.parts.len() == 1 && w.unheld.len() == 1);
    assert_eq!((w.unheld[0].from, w.unheld[0].to), (w.way[0], w.way[1]));
    assert!(w.unheld[0].nearest.is_none());
}

#[test]
fn a_support_stands_on_a_wall_that_goes_another_way() {
    let mut d = plant();
    // A wall turned 30 degrees from x, its face through (4, 2, 3).
    let turn = Quat::from_xyzw(0.0, 0.258_819, 0.0, 0.965_926);
    let out = turn * Vec3::Z;
    let mut wall = solid([0.0; 3], [12.0, 4.0, 0.2], 0.0, true);
    wall.position = Vec3::new(4.0, 2.0, 3.0) - out * 0.1;
    wall.quaternion = turn;
    d.obstacles = vec![wall];
    // Up beside it, a support goes the shortest way there, square to it.
    let foot = Vec3::new(4.0, 0.0, 3.0) + out * 0.5;
    d.runs = vec![run(
        port([foot.x, 0.2, foot.z], Vec3::Y),
        port([foot.x, 3.8, foot.z], -Vec3::Y),
        0.05,
        0.15,
    )];
    d.lean = 0.0;
    let r = lay(&d).unwrap();
    check(&d, &r);
    assert!(r.runs[0].unheld.is_empty() && !r.runs[0].supports.is_empty());
    for s in &r.runs[0].supports {
        assert!((s.at.distance(s.foot) - 0.5).abs() < 1e-4 && s.face.distance(out) < 1e-4);
    }
    // Along x it stays square to the run and leans the wall's 30 degrees.
    d.runs[0] = run(
        port([3.0, 2.0, 4.0], Vec3::X),
        port([5.0, 2.0, 4.0], -Vec3::X),
        0.05,
        0.15,
    );
    d.lean = 29.0;
    let r = lay(&d).unwrap();
    assert!(r.runs[0].supports.is_empty() && r.runs[0].unheld.len() == 1);
    d.lean = 31.0;
    let r = lay(&d).unwrap();
    check(&d, &r);
    assert!(r.runs[0].unheld.is_empty() && !r.runs[0].supports.is_empty());
    for s in &r.runs[0].supports {
        assert!((s.at - s.foot).normalize().distance(Vec3::Z) < 1e-4);
        assert!(s.face.distance(out) < 1e-4);
    }
}

#[test]
fn a_run_goes_straight_from_a_port_outside_to_where_runs_may_go() {
    let mut d = plant();
    d.obstacles.clear();
    d.min.y = 2.0;
    d.runs = vec![run(
        port([1.0, 0.8, 3.0], Vec3::Y),
        port([7.0, 1.4, 4.0], Vec3::Y),
        0.05,
        0.15,
    )];
    d.runs[0].spacing = 20.0;
    let r = lay(&d).unwrap();
    check(&d, &r);
    let way = &r.runs[0].way;
    let last = way.len() - 1;
    assert!(way[1..last].iter().all(|p| p.y >= 2.0), "{way:?}");
    // It is kept, but not once runs may go no lower than above it.
    d.runs[0].way = way.clone();
    assert!(lay(&d).unwrap().runs[0].kept);
    d.min.y = 2.5;
    let r = lay(&d).unwrap();
    assert!(!r.runs[0].kept && r.runs[0].way[1].y >= 2.5);
    // Beside where runs may go, straight up leads nowhere.
    d.min.x = 1.5;
    assert!(lay(&d).unwrap_err().contains("run 0 finds no way"));
}

#[test]
fn a_run_goes_by_the_lane_where_that_is_cheaper() {
    let mut d = plant();
    d.obstacles.truncate(4);
    d.runs = vec![run(
        port([1.0, 0.0, 1.0], Vec3::Y),
        port([7.0, 0.0, 1.0], Vec3::Y),
        0.05,
        0.15,
    )];
    let high = |d: &PipesDesc| {
        let r = lay(d).unwrap();
        check(d, &r);
        r.runs[0].way.iter().map(|p| p.y).fold(0.0, f32::max)
    };
    assert!(high(&d) < 0.4);
    d.lanes = vec![wire::PipeLane {
        min: Vec3::new(0.0, 3.2, 0.8),
        max: Vec3::new(8.0, 3.6, 1.2),
        cost: 0.1,
    }];
    // 6.4 m up and down for 6 m at a tenth: not worth it; at half that
    // height it is.
    assert!(high(&d) < 0.4);
    (d.lanes[0].min.y, d.lanes[0].max.y) = (1.6, 2.0);
    let y = high(&d);
    assert!((1.6..=2.0).contains(&y), "{y}");
}

#[test]
fn only_what_a_change_touches_is_laid_anew() {
    let mut d = plant();
    let first = lay(&d).unwrap();
    assert!(first.runs.iter().all(|r| !r.kept));
    for (run, r) in d.runs.iter_mut().zip(&first.runs) {
        run.way.clone_from(&r.way);
    }
    let again = lay(&d).unwrap();
    assert!(again.runs.iter().all(|r| r.kept));
    // A crate across the way of the run to the left wall.
    let way = &first.runs[3].way;
    let at = way[way.len() - 2].lerp(way[way.len() - 3], 0.5);
    d.obstacles
        .push(solid(at.into(), [0.2, 0.2, 0.2], 0.0, false));
    let moved = lay(&d).unwrap();
    check(&d, &moved);
    let kept: Vec<bool> = moved.runs.iter().map(|r| r.kept).collect();
    assert_eq!(kept, [true, true, true, false, true]);
    for i in [0, 1, 2, 4] {
        assert_eq!(moved.runs[i].way, first.runs[i].way);
    }
    assert_ne!(moved.runs[3].way, first.runs[3].way);
    // A port that moved takes its own run along, and no other.
    d.obstacles.pop();
    d.runs[1].to.at.x += 0.1;
    let kept: Vec<bool> = lay(&d).unwrap().runs.iter().map(|r| r.kept).collect();
    assert_eq!(kept, [true, false, true, true, true]);
}

#[test]
fn what_cannot_be_laid_is_refused_by_name() {
    type Break = fn(&mut PipesDesc);
    let cases: [(&str, Break); 5] = [
        ("run 1's start leaves along x, y or z", |d| {
            d.runs[1].from.out = Vec3::new(1.0, 1.0, 0.0)
        }),
        ("runs 0 and 2 end 0.100 m apart", |d| {
            d.runs[2].from = port([1.4, 1.6, 2.6], Vec3::Y)
        }),
        ("run 0 finds no way", |d| {
            // Boxed in, though not at the port.
            d.obstacles
                .push(solid([1.4, 3.0, 2.5], [2.0, 0.2, 2.0], 0.0, false));
            for (x, z) in [(0.5, 2.5), (2.3, 2.5), (1.4, 1.6), (1.4, 3.4)] {
                d.obstacles
                    .push(solid([x, 2.4, z], [1.6, 1.4, 1.6], 0.0, false));
            }
            d.obstacles.truncate(12);
        }),
        ("run 3's bend is at least", |d| d.runs[3].bend = 0.01),
        ("million times in the region", |d| d.cell = 0.02),
    ];
    for (want, spoil) in cases {
        let mut d = plant();
        spoil(&mut d);
        let got = lay(&d).err().unwrap_or_default();
        assert!(got.contains(want), "{want:?}, not {got:?}");
    }
}
