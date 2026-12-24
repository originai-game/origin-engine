//! The plot contract buildings fill: a footprint counter-clockwise seen
//! from above with its first edge the frontage on its road, a levelled
//! pad flat, and the same plots bit for bit from the same recipe.

use og_worldgen::corridor::{On, Part, Section, Under};
use og_worldgen::graph::NoStore;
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
            },
            loops: 0.0,
            simplify: 1.0,
        },
        ford_at: 0.0,
        deep_at: 0.0,
        sea: None,
        section: Section {
            parts: [("deck", 2.5), ("shoulder", 1.0)]
                .map(|(name, width)| Part {
                    name: name.into(),
                    width,
                    top: [0.0; 2],
                    layer: None,
                    on: On::All,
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
