//! The plot contract buildings fill: a footprint counter-clockwise seen
//! from above with its first edge the frontage on its road, a levelled
//! pad flat, and the same plots bit for bit from the same recipe.

use og_core::math::double::hypot;
use og_worldgen::corridor::{On, Part, Section, Under};
use og_worldgen::graph::NoStore;
use og_worldgen::landmark::{Entrance, Landmark};
use og_worldgen::place::Band;
use og_worldgen::road::{Cost, Network, Roads};
use og_worldgen::settle::{Plots, Sites};
use og_worldgen::terrain::{Mask, NoiseSource, Recipe, Road, Source, Step};

fn hillside_roads() -> Roads {
    let band = |min, max, fade| Band { min, max, fade };
    Roads {
        points: vec![[-140.0, -140.0], [140.0, 130.0]],
        sites: Some(Sites {
            count: 2,
            spacing: 120.0,
            least: 0.1,
            slope: band(0.0, 8.0, 8.0),
            flatness: 30.0,
            height: band(-1e6, 1e6, 0.0),
            water: band(-1e10, 1e10, 0.0),
        }),
        paths: vec![],
        landmarks: vec![],
        network: Network {
            cost: Cost {
                step: 2,
                reach: 3,
                grade: 0.12,
                slope: 4.0,
                turn: 6.0,
                hairpin: 30.0,
                reuse: 0.3,
                ford: 3.0,
                bridge: 0.0,
                bridge_cost: 8.0,
                radius: 6.0,
            },
            loops: 0.0,
            simplify: 1.0,
        },
        ford_at: 0.0,
        deep_at: 0.0,
        sea: None,
        vary: Default::default(),
        surfaces: vec![],
        section: Section {
            parts: [("deck", 2.5), ("shoulder", 1.0)]
                .map(|(name, width)| Part {
                    name: name.into(),
                    width,
                    top: [0.0; 2],
                    layer: None,
                    on: On::All,
                    beside: Default::default(),
                })
                .to_vec(),
            clearance: 0.0,
            under: Under::Level,
            cut: 1.0,
            fill: 0.6,
            reach: 12.0,
            round: 1.5,
            lower: true,
            raise: true,
        },
        smooth: 20.0,
        camber: 0.0,
    }
}

#[test]
fn a_wide_bed_favours_a_straight_climb_over_a_tight_flat_bend() {
    use og_worldgen::{Field, Lattice, Region};
    let mut roads = hillside_roads();
    roads.points = vec![[0.0, 0.0], [8.0, 4.0]];
    roads.sites = None;
    roads.network.cost.reach = 2;
    roads.network.simplify = 0.0;
    roads.smooth = 0.0;
    let deviation = |roads: &Roads| {
        let mut field = Field {
            region: Region {
                start: [0, 0],
                size: [9, 5],
                halo: 0,
            },
            data: vec![3.0; 45],
        };
        // A flat detour through (2,0) and (6,2), or straight over the rise.
        for (x, z) in [(0, 0), (2, 0), (6, 2), (8, 4)] {
            field.data[z * 9 + x] = 0.0;
        }
        field.data[2 * 9 + 4] = 0.35;
        let done = roads
            .run(&Lattice { spacing: [1.0; 2] }, &mut field, None, None)
            .unwrap();
        done.roads[0]
            .line
            .stations
            .iter()
            .map(|s| (s.at[2] - s.at[0] * 0.5).abs())
            .fold(0.0, f64::max)
    };
    let narrow = deviation(&roads);
    roads.section.parts[0].width = 4.0;
    let wide = deviation(&roads);
    assert!(wide < 0.01 && narrow > 0.9, "wide {wide}, narrow {narrow}");
}

#[test]
fn plots_front_their_road() {
    let roads = hillside_roads();
    let plots = Plots {
        seed: 2,
        radius: 80.0,
        width: [8.0, 12.0],
        depth: [10.0, 14.0],
        setback: 5.0,
        gap: 1.0,
        slope: 25.0,
        level: true,
        bank: 4.0,
    };
    let recipe = Recipe {
        columns: 161,
        rows: 161,
        size: [320.0, 320.0],
        seed: 9,
        sea: None,
        control: None,
        holes: None,
        source: Source::Noise(NoiseSource {
            height: [0.0, 30.0],
            octaves: 4,
            frequency: 2.0,
            lacunarity: 2.0,
            gain: 0.5,
            warp: 0.0,
            mask: Mask::None,
        }),
        steps: vec![Step::Roads(roads), Step::Plots { plots, layer: None }],
    };
    let a = recipe.run(&mut NoStore, &mut |_, _| {}).unwrap();
    let b = recipe.run(&mut NoStore, &mut |_, _| {}).unwrap();
    assert_eq!(a.plots, b.plots);
    assert_eq!(a.heights, b.heights);
    assert!(a.plots.len() >= 4, "{} plots", a.plots.len());
    let to_road = |p: [f32; 2], road: &Road| {
        road.stations
            .iter()
            .map(|s| {
                let (dx, dz) = (s[0] - p[0], s[2] - p[1]);
                (dx * dx + dz * dz).sqrt()
            })
            .fold(f32::MAX, f32::min)
    };
    for p in &a.plots {
        let q = p.footprint;
        let area: f32 = (0..4)
            .map(|i| q[i][0] * q[(i + 1) % 4][1] - q[(i + 1) % 4][0] * q[i][1])
            .sum();
        assert!(area > 0.0, "clockwise footprint {q:?}");
        let mid = |i: usize, j: usize| [(q[i][0] + q[j][0]) * 0.5, (q[i][1] + q[j][1]) * 0.5];
        let road = &a.roads[p.road as usize];
        assert!(
            to_road(mid(0, 1), road) < to_road(mid(2, 3), road),
            "frontage faces away {q:?}"
        );
        assert!(
            p.high - p.low < 1e-3 && p.slope < 0.1,
            "unlevelled pad {p:?}"
        );
    }
}

/// Metres from `p` to the outline `q`, 0 inside it (even-odd), told apart
/// from the generator's own test of it.
fn off(q: &[[f64; 2]], p: [f64; 2]) -> f64 {
    let mut within = false;
    let mut least = f64::MAX;
    for i in 0..q.len() {
        let (a, b) = (q[i], q[(i + 1) % q.len()]);
        if (a[1] > p[1]) != (b[1] > p[1])
            && p[0] < a[0] + (p[1] - a[1]) * (b[0] - a[0]) / (b[1] - a[1])
        {
            within = !within;
        }
        for k in 0..=200 {
            let t = f64::from(k) / 200.0;
            let (x, z) = (a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t);
            least = least.min(hypot(x - p[0], z - p[1]));
        }
    }
    if within { 0.0 } else { least }
}

/// A landmark between two places: the roads go round it with their whole
/// section and come straight in at its door, on the ground there; its own
/// ground stays as it was, and no site or plot takes it. The same where it
/// is smaller than the samples' spacing.
#[test]
fn roads_go_round_a_landmark_and_in_at_its_door() {
    // An L about the middle with its door in the notch, facing away from
    // both places; and a hut that falls between the samples.
    let hall = vec![
        [-30.0, -30.0],
        [30.0, -30.0],
        [30.0, 0.0],
        [0.0, 0.0],
        [0.0, 30.0],
        [-30.0, 30.0],
    ];
    let hut = vec![[-5.0, -5.0], [5.0, -5.0], [5.0, 5.0], [-5.0, 5.0]];
    for (samples, size, outline, clearance, at, facing) in [
        (161u32, 320.0f32, hall, 0.3f32, [0.0, 15.0], [3.0f64, 0.0]),
        (61, 960.0, hut, 3.0, [0.0, 5.0], [0.0, 1.0]),
    ] {
        let far = f64::from(size) * 0.4;
        let mut roads = hillside_roads();
        roads.points = vec![[-far, -far], [far, far]];
        roads.network.cost.step = 1;
        roads.network.simplify = 4.0;
        let (half, keep) = (roads.section.half(), f64::from(clearance));
        roads.landmarks = vec![Landmark {
            footprint: outline.clone(),
            clearance,
            entrances: vec![Entrance { at, facing }],
        }];
        let plots = Plots {
            seed: 2,
            radius: 400.0,
            width: [8.0, 12.0],
            depth: [10.0, 14.0],
            setback: 5.0,
            gap: 1.0,
            slope: 40.0,
            level: true,
            bank: 8.0,
        };
        let recipe = |steps| Recipe {
            columns: samples,
            rows: samples,
            size: [size; 2],
            seed: 9,
            sea: None,
            control: None,
            holes: None,
            source: Source::Noise(NoiseSource {
                height: [0.0, 30.0],
                octaves: 4,
                frequency: 2.0,
                lacunarity: 2.0,
                gain: 0.5,
                warp: 0.0,
                mask: Mask::None,
            }),
            steps,
        };
        let run = |steps| recipe(steps).run(&mut NoStore, &mut |_, _| {}).unwrap();
        let bare = run(vec![]);
        let made = run(vec![Step::Roads(roads), Step::Plots { plots, layer: None }]);

        let mut doors = 0;
        for road in &made.roads {
            let ends = [road.stations[0], *road.stations.last().unwrap()];
            let door = ends
                .iter()
                .find(|s| (f64::from(s[0]) - at[0]).abs() + (f64::from(s[2]) - at[1]).abs() < 0.05);
            doors += usize::from(door.is_some());
            for s in &road.stations {
                let p = [f64::from(s[0]), f64::from(s[2])];
                let len = (facing[0] * facing[0] + facing[1] * facing[1]).sqrt();
                let (dx, dz) = (p[0] - at[0], p[1] - at[1]);
                let ahead = (dx * facing[0] + dz * facing[1]) / len;
                let aside = (dx * facing[1] - dz * facing[0]).abs() / len;
                // On its way in, straight before the door.
                if door.is_some() && ahead >= -0.05 && ahead < half + keep + 0.5 && aside < 0.3 {
                    continue;
                }
                assert!(
                    off(&outline, p) >= half,
                    "a road {:.2} m off the landmark at {p:?}, its section {half} m",
                    off(&outline, p)
                );
            }
            // A climb a walker meets: no steeper than asked, but for what
            // two beds easing into one add.
            for w in road.stations.windows(2) {
                let run = f64::from(w[1][3] - w[0][3]).max(1e-6);
                let rise = f64::from((w[1][1] - w[0][1]).abs());
                assert!(
                    rise / run < 0.24,
                    "a rise of {:.2} at {:?}",
                    rise / run,
                    w[0]
                );
            }
        }
        assert_eq!(doors, 1, "roads at the door");

        let cell = f64::from(size) / f64::from(samples - 1);
        for (i, (a, b)) in made.heights.iter().zip(&bare.heights).enumerate() {
            let (c, r) = (i as u32 % samples, i as u32 / samples);
            let p = [c, r].map(|v| f64::from(v) * cell - f64::from(size) * 0.5);
            if off(&outline, p) == 0.0 {
                assert_eq!(a, b, "the landmark's ground moved at {p:?}");
            }
        }
        for s in &made.sites {
            assert!(off(&outline, [s[0].into(), s[1].into()]) >= keep);
        }
        assert!(!made.plots.is_empty());
        for p in &made.plots {
            let q = p.footprint.map(|q| q.map(f64::from));
            for u in 0..=10 {
                for v in 0..=10 {
                    let (u, v) = (f64::from(u) / 10.0, f64::from(v) / 10.0);
                    let at = [0, 1].map(|k| {
                        (q[0][k] * (1.0 - u) + q[1][k] * u) * (1.0 - v)
                            + (q[3][k] * (1.0 - u) + q[2][k] * u) * v
                    });
                    assert!(
                        off(&outline, at) > keep - 0.1,
                        "a plot on the landmark's ground"
                    );
                }
            }
        }
    }
}

/// Turned any way and off the samples, a landmark with no clearance keeps
/// the whole section off: neither the straight stretches a road is
/// simplified to nor the curve through them cut its corners.
#[test]
fn a_roads_curve_keeps_off_a_landmarks_corners() {
    use og_worldgen::{Field, Lattice, Region};
    for (seed, simplify) in [(142, 1.0), (112, 4.0), (47, 12.0), (132, 4.0)] {
        let mut h: u32 = seed;
        let mut unit = || {
            h = h.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            f64::from(h >> 8) / f64::from(1u32 << 24)
        };

        let mut roads = hillside_roads();
        roads.sites = None;
        roads.network.cost.step = 1;
        roads.network.simplify = simplify;
        roads.points = vec![[20.0, 20.0], [300.0, 290.0]];
        let half = roads.section.half();
        // A direction by its half-angle tangent: no platform sine.
        let t = unit() * 4.0 - 2.0;
        let (c, s) = ((1.0 - t * t) / (1.0 + t * t), 2.0 * t / (1.0 + t * t));
        let (w, d) = (10.0 + unit() * 50.0, 10.0 + unit() * 50.0);
        let mid = [130.0 + unit() * 60.0, 130.0 + unit() * 60.0];
        let to = |x: f64, z: f64| [mid[0] + x * c - z * s, mid[1] + x * s + z * c];
        let q = vec![to(-w, -d), to(w, -d), to(w, d), to(-w, d)];
        roads.landmarks = vec![Landmark {
            footprint: q.clone(),
            clearance: 0.0,
            entrances: vec![],
        }];
        let [a, b, e] = [unit(), unit(), unit()];
        let hill = |x: f64, z: f64| {
            let bump = |x: f64, z: f64| 900.0 / (90.0 + x * x / 20.0 + z * z / 20.0);
            bump(x - 320.0 * a, z - 320.0 * b) - bump(x - 320.0 * b, z - 320.0 * e)
        };
        let mut field = Field {
            region: Region {
                start: [0, 0],
                size: [161, 161],
                halo: 0,
            },
            data: (0..161 * 161)
                .map(|i| hill(f64::from(i % 161) * 2.0, f64::from(i / 161) * 2.0) as f32)
                .collect(),
        };
        let done = roads
            .run(&Lattice { spacing: [2.0; 2] }, &mut field, None, None)
            .unwrap();
        for s in done.roads.iter().flat_map(|r| &r.line.stations) {
            let gap = off(&q, [s.at[0], s.at[2]]);
            assert!(
                gap > half - 0.3,
                "seed {seed}, simplify {simplify}: {gap:.2} m off at {:?}",
                s.at
            );
        }
    }
}

/// A road through points unevenly apart runs on through each: a long
/// stretch before a short one never carries it past and back.
#[test]
fn a_road_never_doubles_back() {
    use og_worldgen::{Field, Lattice, Region};
    let mut roads = hillside_roads();
    roads.points = vec![];
    roads.sites = None;
    let path = vec![[10.0, 10.0], [120.0, 14.0], [123.0, 17.0], [128.0, 110.0]];
    roads.paths = vec![path.clone()];
    let mut field = Field {
        region: Region {
            start: [0, 0],
            size: [81, 81],
            halo: 0,
        },
        data: vec![0.0; 81 * 81],
    };
    let done = roads
        .run(&Lattice { spacing: [2.0; 2] }, &mut field, None, None)
        .unwrap();
    let line = &done.roads[0].line;
    let mut far = [0.0f64; 2];
    for s in &line.stations {
        far = [far[0].max(s.at[0]), far[1].max(s.at[2])];
        let back = (far[0] - s.at[0]).max(far[1] - s.at[2]);
        assert!(back < 0.2, "{back:.2} m back at {:?}", s.at);
    }
    for p in path {
        let near = |s: &og_worldgen::spline::Station| {
            (s.at[0] - p[0]).abs() < 1.5 && (s.at[2] - p[1]).abs() < 1.5
        };
        assert!(line.stations.iter().any(near), "misses {p:?}");
    }
}

/// An entrance whose approach clears the landmark right on a router node,
/// as one on whole metres does: two of the road's points are one place.
#[test]
fn an_approach_that_ends_on_a_node_is_laid() {
    use og_worldgen::{Field, Lattice, Region};
    let mut roads = hillside_roads();
    roads.points = vec![[20.0, 20.0]];
    roads.sites = None;
    roads.network.cost.step = 1;
    let half = roads.section.half();
    // 3.5 m of section and 0.5 m of clearance: 4 m out, two samples.
    assert_eq!(half, 3.5);
    roads.landmarks = vec![Landmark {
        footprint: vec![[90.0, 90.0], [120.0, 90.0], [120.0, 120.0], [90.0, 120.0]],
        clearance: 0.5,
        entrances: vec![Entrance {
            at: [100.0, 90.0],
            facing: [0.0, -1.0],
        }],
    }];
    let mut field = Field {
        region: Region {
            start: [0, 0],
            size: [81, 81],
            halo: 0,
        },
        data: vec![0.0; 81 * 81],
    };
    let done = roads
        .run(&Lattice { spacing: [2.0; 2] }, &mut field, None, None)
        .unwrap();
    let at = |s: &og_worldgen::spline::Station| {
        (s.at[0] - 100.0).abs() < 1e-3 && (s.at[2] - 90.0).abs() < 1e-3
    };
    let mut ends = done.roads.iter().flat_map(|r| {
        let s = &r.line.stations;
        [&s[0], &s[s.len() - 1]]
    });
    assert!(ends.any(at), "no road ends at the door");
}

/// Points given twice are one, and a bridge stays between the points it was
/// given: also where two differ by less than the curve's own numbers do.
#[test]
fn a_bridge_keeps_its_place_past_points_given_twice() {
    use og_timeline::PathKind;
    use og_worldgen::corridor::Grader;
    use og_worldgen::spline::Profile;
    use og_worldgen::{Field, Lattice, Region};
    let region = Region {
        start: [0, 0],
        size: [81, 81],
        halo: 0,
    };
    let mut field = Field {
        region,
        data: vec![0.0; 81 * 81],
    };
    let lattice = Lattice { spacing: [2.0; 2] };
    let road = og_worldgen::road::Road {
        points: [10.0, 40.0, 40.0, 60.0, 60.000_000_1, 90.0, 120.0]
            .map(|x| [x, 0.0, 50.0])
            .to_vec(),
        bridges: vec![[4, 5]],
        fords: vec![[1, 3], [5, 6]],
        ends: [0, 1],
    };
    let laid = Grader::new(&lattice, region, &[])
        .lay(
            &mut field,
            &road,
            PathKind::CatmullRom,
            &Profile::default(),
            &hillside_roads().section,
            &Default::default(),
        )
        .unwrap()
        .unwrap();
    // Metres from the road's start, at x = 10.
    let near = |got: &[[f64; 2]], want: &[[f64; 2]]| {
        assert_eq!(got.len(), want.len(), "{got:?}");
        for (g, w) in got.iter().flatten().zip(want.iter().flatten()) {
            assert!((g - w).abs() < 0.05, "{got:?}, not {want:?}");
        }
    };
    near(&laid.bridges, &[[50.0, 80.0]]);
    near(&laid.fords, &[[30.0, 50.0], [80.0, 110.0]]);
}

/// A road given in `paths` fords and bridges the water it meets: the bridge
/// from rim to rim of a gorge whose river is narrower than it, and deep water
/// no bridge spans refused.
#[test]
fn a_given_road_fords_and_bridges_the_water_it_meets() {
    use og_worldgen::road::{DEEP, DRY, FORD};
    use og_worldgen::{Field, Lattice, Region};
    let region = Region {
        start: [0, 0],
        size: [301, 101],
        halo: 0,
    };
    let lattice = Lattice { spacing: [1.0; 2] };
    // A shallow river 8 m wide about x = 80, 1.3 m under its banks; a gorge 10 m deep about x = 200,
    // its river 12 m wide, its banks climbing to the rims 26 m from the middle.
    let ground = Field::from_fn(region, |c, _| {
        let off = (c as f32 - 200.0).abs();
        let bed = 1.3 * (1.0 - ((c as f32 - 80.0).abs() - 4.0).clamp(0.0, 1.0));
        50.0 - bed - 10.0 * (1.0 - ((off - 6.0) / 20.0).clamp(0.0, 1.0))
    });
    let standing = Field::from_fn(region, |c, _| match c {
        76..=84 => FORD,
        194..=206 => DEEP,
        _ => DRY,
    });
    let mut roads = Roads {
        points: vec![],
        sites: None,
        paths: vec![vec![
            [10.0, 50.0],
            [140.0, 50.0],
            [198.0, 50.0],
            [290.0, 50.0],
        ]],
        smooth: 26.0,
        ..hillside_roads()
    };
    roads.network.cost.bridge = 70.0;
    let run = |roads: &Roads| roads.run(&lattice, &mut ground.clone(), None, Some(&standing));
    let done = run(&roads).unwrap();
    let [road] = &done.roads[..] else {
        panic!("{} roads", done.roads.len())
    };
    // Metres along the road, from x = 10.
    let near = |got: &[[f64; 2]], [a, b]: [f64; 2], within: f64| {
        assert_eq!(got.len(), 1, "{got:?}");
        assert!((got[0][0] - a).abs() <= within, "{got:?}, not {a} to {b}");
        assert!((got[0][1] - b).abs() <= within, "{got:?}, not {a} to {b}");
    };
    near(&road.fords, [66.0, 74.0], 2.0);
    near(&road.bridges, [164.0, 216.0], 6.0);
    // Its deck is level with the rims; it fords on the river's bed, however
    // wide the window that smooths it, and is level again past the approach.
    let at = |x: f64| road.line.stations.iter().find(|s| s.at[0] >= x).unwrap().at[1];
    assert!((at(200.0) - 50.0).abs() < 1.0, "deck at {}", at(200.0));
    assert!((at(80.0) - 48.7).abs() < 0.05, "ford at {}", at(80.0));
    assert!((at(40.0) - 50.0).abs() < 0.05, "road at {}", at(40.0));
    roads.network.cost.bridge = 10.0;
    assert!(run(&roads).err().unwrap().contains("cost.bridge"));
}

/// The tightest bend within `reach` metres of `at` in the way from one road
/// through it to another, over steps of a metre: the radius of the circle
/// through three.
fn bend_through(at: [f64; 2], reach: f64, a: &Road, b: &Road) -> f64 {
    let from = |road: &Road| {
        let mut s: Vec<[f64; 2]> = (road.stations.iter())
            .map(|s| [f64::from(s[0]), f64::from(s[2])])
            .collect();
        let far = |p: &[f64; 2]| hypot(p[0] - at[0], p[1] - at[1]);
        if far(&s[0]) > far(&s[s.len() - 1]) {
            s.reverse();
        }
        assert!(far(&s[0]) < 2.0, "ends {:?} off {at:?}", s[0]);
        let (mut out, mut gone, mut next) = (vec![s[0]], 0.0, 1.0);
        for w in s.windows(2) {
            let len = hypot(w[1][0] - w[0][0], w[1][1] - w[0][1]);
            while next <= gone + len && next <= reach {
                let t = (next - gone) / len;
                out.push([0, 1].map(|k| w[0][k] + (w[1][k] - w[0][k]) * t));
                next += 1.0;
            }
            gone += len;
        }
        out
    };
    let line: Vec<[f64; 2]> = (from(a).into_iter().rev())
        .chain(from(b).into_iter().skip(1))
        .collect();
    (line.windows(3))
        .map(|w| {
            let side = |i: usize, j: usize| hypot(w[j][0] - w[i][0], w[j][1] - w[i][1]);
            let twice = (w[1][0] - w[0][0]) * (w[2][1] - w[0][1])
                - (w[1][1] - w[0][1]) * (w[2][0] - w[0][0]);
            side(0, 1) * side(1, 2) * side(0, 2) / (2.0 * twice.abs()).max(1e-9)
        })
        .fold(f64::INFINITY, f64::min)
}

/// Three places over low hills, joined by a road under 13 %: the way to the
/// middle one and the way on from it both lie to its west.
fn lane() -> (Roads, NoiseSource) {
    let mut roads = hillside_roads();
    roads.points = vec![[-215.0, -190.0], [40.0, 10.0], [215.0, 180.0]];
    roads.sites = None;
    roads.network.cost.step = 1;
    roads.network.cost.reach = 4;
    roads.network.cost.grade = 0.13;
    roads.network.simplify = 1.5;
    roads.section.parts[0].width = 1.1;
    roads.section.parts[1].width = 0.5;
    let hills = NoiseSource {
        height: [0.0, 42.0],
        octaves: 5,
        frequency: 2.0,
        lacunarity: 2.0,
        gain: 0.42,
        warp: 0.0,
        mask: Mask::None,
    };
    (roads, hills)
}

/// Two roads that end at a place run on into one another there, by no
/// tighter a bend than `cost.radius`, whichever way each comes to it; where
/// that leaves no room they are laid all the same, and the place and the bend
/// it has are told. Roads already in line stay so.
#[test]
fn roads_run_on_through_the_places_they_join() {
    let run = |(roads, noise): (Roads, NoiseSource)| {
        let recipe = Recipe {
            columns: 241,
            rows: 241,
            size: [480.0, 480.0],
            seed: 11,
            sea: None,
            control: None,
            holes: None,
            source: Source::Noise(noise),
            steps: vec![Step::Roads(roads)],
        };
        recipe
            .run(&mut NoStore, &mut |_, _| {})
            .map(|out| out.roads)
    };
    let roads = run(lane()).unwrap();
    assert_eq!(roads.len(), 2);
    let bend = bend_through([40.0, 10.0], 20.0, &roads[0], &roads[1]);
    assert!(bend > 5.8, "a bend of {bend:.2} m");

    let (mut wide, hills) = lane();
    wide.network.cost.radius = 300.0;
    let roads = run((wide, hills)).unwrap();
    assert_eq!(roads.len(), 2);
    let tight: Vec<_> = roads.iter().flat_map(|r| &r.tight).collect();
    let there = |t: &&&[f32; 3]| hypot(f64::from(t[0]) - 40.0, f64::from(t[1]) - 10.0) < 2.5;
    let at = tight.iter().find(there);
    assert!(
        at.is_some_and(|t| (0.0..291.0).contains(&t[2])),
        "{tight:?}"
    );

    let (mut straight, mut flat) = lane();
    straight.points = vec![[-200.0, 20.0], [0.0, 20.0], [200.0, 20.0]];
    flat.height = [0.0, 0.0];
    let roads = run((straight, flat)).unwrap();
    assert_eq!(roads.len(), 2);
    for s in roads.iter().flat_map(|r| &r.stations) {
        assert!((s[2] - 20.0).abs() < 1e-3, "{s:?} off the line");
    }
}

/// A routed road bends no tighter than `cost.radius` anywhere along it, a
/// place other roads join it at too; where there is no room for that it is
/// laid all the same, and says where and how wide.
#[test]
fn roads_bend_no_tighter_than_asked_anywhere() {
    let run = |seed: u32, points: &[[f64; 2]], radius: f32| {
        let (mut roads, hills) = lane();
        roads.points = points.to_vec();
        roads.network.cost.bridge = 40.0;
        roads.network.cost.radius = radius;
        let recipe = Recipe {
            columns: 121,
            rows: 121,
            size: [480.0, 480.0],
            seed,
            sea: None,
            control: None,
            holes: None,
            source: Source::Noise(hills),
            steps: vec![Step::Roads(roads)],
        };
        recipe.run(&mut NoStore, &mut |_, _| {}).unwrap().roads
    };
    // Its tightest bend over steps of a metre, clear of its ends.
    let tightest = |road: &Road| {
        let mut line: Vec<[f64; 2]> = Vec::new();
        for w in road.stations.windows(2) {
            while (line.len() as f32) < w[1][3] {
                let t = f64::from((line.len() as f32 - w[0][3]) / (w[1][3] - w[0][3]));
                let at = |k: usize| f64::from(w[0][k]) + f64::from(w[1][k] - w[0][k]) * t;
                line.push([at(0), at(2)]);
            }
        }
        (line.windows(3))
            .map(|w| {
                let side = |i: usize, j: usize| hypot(w[j][0] - w[i][0], w[j][1] - w[i][1]);
                let twice = (w[1][0] - w[0][0]) * (w[2][1] - w[0][1])
                    - (w[1][1] - w[0][1]) * (w[2][0] - w[0][0]);
                side(0, 1) * side(1, 2) * side(0, 2) / (2.0 * twice.abs()).max(1e-9)
            })
            .fold(f64::INFINITY, f64::min)
    };
    // One that turned back midway, one where another road joins it.
    let networks: [(u32, &[[f64; 2]]); 2] = [
        (
            14,
            &[
                [-42.0, 127.0],
                [37.0, 193.0],
                [24.0, 184.0],
                [209.0, -125.0],
                [149.0, 209.0],
            ],
        ),
        (
            47,
            &[
                [3.0, 199.0],
                [183.0, -127.0],
                [-36.0, 164.0],
                [186.0, 105.0],
                [-74.0, 79.0],
            ],
        ),
    ];
    for (seed, points) in networks {
        for (k, road) in run(seed, points, 6.0).iter().enumerate() {
            let bend = tightest(road);
            assert!(bend > 5.0, "seed {seed}, road {k}: a bend of {bend:.2} m");
            assert!(road.tight.is_empty(), "seed {seed}, road {k}");
        }
    }

    let roads = run(14, &[[100.0, -100.0], [100.0, -20.0]], 60.0);
    let tight: Vec<_> = roads.iter().flat_map(|r| &r.tight).collect();
    assert!(!tight.is_empty());
    for [x, z, radius] in tight {
        assert!(
            *radius > 0.0 && *radius < 0.97 * 60.0,
            "{radius} m at ({x}, {z})"
        );
    }
}
