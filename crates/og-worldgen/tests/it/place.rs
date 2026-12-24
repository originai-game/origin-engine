//! The place stages' contract: tiles evaluated through the stage graph,
//! which gives the place stage its reach as halo, decide every instance
//! exactly as one region over all of them does, and instances keep the
//! spacing their layers state.

use og_core::hash::StableHasher;
use og_core::noise::{Fbm, NoiseKind};
use og_render_data::instances::InstanceSet;
use og_worldgen::graph::{Context, Graph, Layer, MemoryStore, Stage};
use og_worldgen::place::{self, Band, Cluster, Exclusion, Placed};
use og_worldgen::sample::{self, Noise};
use og_worldgen::{Field, Lattice, Region};

fn noise(seed: u32, wavelength: f32, amplitude: f32, offset: f32) -> Noise {
    Noise {
        fbm: Fbm {
            seed,
            kind: NoiseKind::Perlin,
            octaves: 4,
            frequency: 1.0 / wavelength,
            lacunarity: 2.0,
            gain: 0.5,
            ..Fbm::default()
        },
        amplitude,
        offset,
    }
}

/// Trees first (priority, a wide footprint, variable radius, clusters, a
/// clearing) and rocks after them, kept off steep ground and the road.
fn layers() -> Vec<place::Layer> {
    vec![
        place::Layer {
            kind: 3,
            tags: 0xa,
            seed: 7,
            density: Some(0),
            radius: [3.0, 6.0],
            radius_field: Some(1),
            rounds: 4,
            priority: 2,
            footprint: 2.5,
            cluster: Some(Cluster {
                scale: 40.0,
                threshold: 0.45,
            }),
            exclude: vec![Exclusion::Circle {
                centre: [2_100_040.0, -1_699_970.0],
                radius: 18.0,
            }],
            align: 0.3,
            scale: [0.8, 1.3],
            scale_skew: 0.0,
            scale_field: None,
            jitter: 0.0,
            tilt: 0.0,
            sink: 0.0,
            girth: 0.0,
        },
        place::Layer {
            kind: 1,
            tags: 0,
            seed: 7,
            density: None,
            radius: [2.0, 2.0],
            radius_field: None,
            rounds: 3,
            priority: 0,
            footprint: 1.0,
            cluster: None,
            exclude: vec![
                Exclusion::Mask {
                    field: 2,
                    threshold: 0.5,
                },
                Exclusion::Path {
                    points: vec![[2_099_900.0, -1_700_100.0], [2_100_200.0, -1_699_850.0]],
                    width: 8.0,
                },
            ],
            align: 1.0,
            scale: [0.5, 0.7],
            scale_skew: 0.0,
            scale_field: None,
            jitter: 0.0,
            tilt: 0.0,
            sink: 0.0,
            girth: 0.0,
        },
    ]
}

/// Hand edits: a clearing, rocks kept to a strip, and two pinned copies,
/// one on the corner the four tiles share.
fn edits() -> Vec<place::Edit> {
    use og_worldgen::edit::Shape;
    vec![
        place::Edit::Exclude {
            area: Shape::Circle {
                centre: [2_100_100.0, -1_699_900.0],
                radius: 15.0,
            },
            kinds: Vec::new(),
        },
        place::Edit::Include {
            area: Shape::Polygon {
                points: vec![
                    [2_099_800.0, -1_700_200.0],
                    [2_100_050.0, -1_700_200.0],
                    [2_100_050.0, -1_699_700.0],
                    [2_099_800.0, -1_699_700.0],
                ],
            },
            kinds: vec![1],
        },
        place::Edit::Pin {
            pins: vec![
                place::Pin {
                    at: [2_099_994.0, 0.5, -1_699_956.0],
                    quaternion: [0.0, 0.6, 0.0, 0.8],
                    scale: 2.0,
                    kind: 3,
                    tags: 0x40,
                },
                place::Pin {
                    at: [2_099_900.5, 0.0, -1_700_050.25],
                    quaternion: [0.0, 0.0, 0.0, 1.0],
                    scale: 1.0,
                    kind: 1,
                    tags: 0,
                },
            ],
            area: None,
            clear: 6.0,
            kinds: Vec::new(),
        },
    ]
}

/// A world-space noise field as a stage.
struct Source(Noise);
impl Stage for Source {
    fn kind(&self) -> &'static str {
        "noise"
    }
    fn reads(&self) -> &'static [&'static str] {
        &[]
    }
    fn writes(&self) -> &'static [&'static str] {
        &["out"]
    }
    fn params(&self, h: &mut StableHasher) {
        h.write_u32(self.0.fbm.seed);
    }
    fn run(&self, cx: &Context, _: &[&Layer]) -> Result<Vec<Layer>, String> {
        Ok(vec![Layer::F32(sample::noise(
            cx.lattice, cx.region, &self.0,
        ))])
    }
}

/// The layers placed over `region` by the kernel: fields sampled in the world frame, the
/// density a band of one and the steep mask the other's.
fn kernel(lattice: &Lattice, region: Region) -> Vec<Placed> {
    let height = sample::noise(lattice, region, &noise(1, 300.0, 40.0, 10.0));
    let moisture = sample::noise(lattice, region, &noise(2, 120.0, 1.0, 0.0));
    let radius = sample::noise(lattice, region, &noise(3, 90.0, 1.0, 0.5));
    let full = place::density(
        region,
        &[(
            &moisture,
            Band {
                min: -0.1,
                max: 1.0,
                fade: 0.3,
            },
        )],
    )
    .unwrap();
    let steep = sample::noise(lattice, region, &noise(4, 60.0, 1.0, 0.3));
    let fields: Vec<&Field<f32>> = vec![&full, &radius, &steep];
    let ground = place::Ground {
        lattice: *lattice,
        region,
        height: Some(&height),
        fields: &fields,
    };
    place::edit(&ground, place::place(&ground, &layers()).unwrap(), &edits()).unwrap()
}

/// The layers placed over `region` through the stage graph: height,
/// moisture, radius and steepness noise, a density band of the moisture,
/// then the place stage, whose reach the graph turns into halo.
fn graph(lattice: &Lattice, region: Region) -> InstanceSet {
    let mut g = Graph::new();
    let height = g.add(Source(noise(1, 300.0, 40.0, 10.0)), &[]).unwrap();
    let moisture = g.add(Source(noise(2, 120.0, 1.0, 0.0)), &[]).unwrap();
    let radius = g.add(Source(noise(3, 90.0, 1.0, 0.5)), &[]).unwrap();
    let steep = g.add(Source(noise(4, 60.0, 1.0, 0.3)), &[]).unwrap();
    let out = |g: &Graph, n| g.port(n, "out").unwrap();
    let density = g
        .add(
            place::Density {
                bands: vec![Band {
                    min: -0.1,
                    max: 1.0,
                    fade: 0.3,
                }],
            },
            &[out(&g, moisture)],
        )
        .unwrap();
    let ports = [
        out(&g, height),
        g.port(density, "density").unwrap(),
        out(&g, radius),
        out(&g, steep),
    ];
    let stage = place::Place {
        spacing: lattice.spacing[0].min(lattice.spacing[1]),
        fields: 3,
        layers: layers(),
        edits: edits(),
    };
    let placed = g.add(stage, &ports).unwrap();
    let wanted = [g.port(placed, "instances").unwrap()];
    let mut store = MemoryStore::default();
    let mut done = g.eval(lattice, region, 0, &wanted, &mut store).unwrap();
    let Layer::Instances(set) = done.layers.remove(0) else {
        panic!("place writes instances")
    };
    (*set).clone()
}

fn key(p: &Placed) -> (u16, u64, u64) {
    (p.kind, p.at[2].to_bits(), p.at[0].to_bits())
}

#[test]
fn tiles_with_a_halo_place_and_edit_what_one_region_does_and_keep_their_spacing() {
    let lattice = Lattice {
        spacing: [1.5, 1.5],
    };
    let halo = (place::reach(&layers()) / 1.5).ceil() as u32;
    let tile = Region {
        start: [1_399_900, -1_133_400],
        size: [97, 97],
        halo,
    };
    let whole = Region {
        size: [193, 193],
        ..tile
    };
    let mut one = kernel(&lattice, whole);
    let mut tiles: Vec<Placed> = [[0, 0], [1, 0], [0, 1], [1, 1]]
        .into_iter()
        .flat_map(|s| kernel(&lattice, tile.neighbour(s)))
        .collect();
    one.sort_by_key(key);
    tiles.sort_by_key(key);
    assert!(one.len() > 1500, "{} placed", one.len());
    assert!(one.iter().any(|p| p.kind == 3) && one.iter().any(|p| p.kind == 1));
    // Every instance, its height, turn, scale and tags, bit for bit.
    assert_eq!(tiles, one);
    // The edits: the clearing is empty, rocks stay in their strip, and
    // each pin stands once (the shared corner's in one tile only).
    let near = |p: &Placed, x: f64, z: f64, r: f64| {
        let (dx, dz) = (p.at[0] - x, p.at[2] - z);
        dx * dx + dz * dz <= r * r
    };
    assert!(!one.iter().any(|p| near(p, 2_100_100.0, -1_699_900.0, 15.0)));
    assert!(
        one.iter()
            .filter(|p| p.kind == 1)
            .all(|p| p.at[0] <= 2_100_050.0)
    );
    for (x, z, tags) in [
        (2_099_994.0, -1_699_956.0, 0x40),
        (2_099_900.5, -1_700_050.25, 0),
    ] {
        let pinned: Vec<_> = one.iter().filter(|p| near(p, x, z, 6.0)).collect();
        assert_eq!(pinned.len(), 1, "{pinned:?}");
        assert_eq!(
            (pinned[0].at[0], pinned[0].at[2], pinned[0].tags),
            (x, z, tags)
        );
    }
    // The graph's stage, given its reach as halo, stores what the kernel
    // places over the tile.
    let east = tile.neighbour([1, 0]);
    let origin = lattice.position(east.start);
    assert_eq!(
        graph(&lattice, east.with_halo(0)),
        place::pack(&kernel(&lattice, east), [origin[0], 0.0, origin[1]])
    );

    // The spacing each layer states: its own by the larger radius (the
    // largest bounds it), across layers by the larger footprint.
    for (i, a) in one.iter().enumerate() {
        for b in &one[i + 1..] {
            let (dx, dz) = (a.at[0] - b.at[0], a.at[2] - b.at[2]);
            let d = (dx * dx + dz * dz).sqrt();
            let least = match (a.kind, b.kind) {
                (3, 3) => 3.0,
                (1, 1) => 2.0,
                _ => 2.5,
            };
            assert!(d >= least, "{a:?} and {b:?} are {d} m apart");
        }
    }
}

/// A stone's foot, a disc `girth` out from its middle and `sink` up its own
/// axis, lies in a slope all the way round, and no deeper than it needs.
#[test]
fn a_foot_lies_in_the_slope_all_round() {
    use og_core::glam::{Quat, Vec3};
    let region = Region {
        start: [0, 0],
        size: [33, 33],
        halo: 0,
    };
    let lattice = Lattice {
        spacing: [1.0, 1.0],
    };
    for (gx, gz) in [(0.0, 0.0), (0.5, 0.0), (-0.4, 0.9)] {
        let height = Field::from_fn(region, |x, z| gx * x as f32 + gz * z as f32);
        let ground = place::Ground {
            lattice,
            region,
            height: Some(&height),
            fields: &[],
        };
        for (align, tilt) in [(0.0, 0.0), (0.7, 0.0), (1.0, 0.0), (0.3, 0.5)] {
            let girth = 0.6;
            let layer = place::Layer {
                radius: [3.0, 3.0],
                rounds: 4,
                scale: [0.7, 2.4],
                align,
                tilt,
                girth,
                ..place::Layer::default()
            };
            let placed = place::place(&ground, &[layer]).unwrap();
            assert!(placed.len() > 20);
            for p in &placed {
                let turn = Quat::from_array(p.rotation);
                let over = (0..256)
                    .map(|k| {
                        let (sin, cos) =
                            og_core::math::sin_cos(k as f32 * std::f32::consts::TAU / 256.0);
                        let rim = turn * (Vec3::new(cos, 0.0, sin) * girth * p.scale[0]);
                        let [x, z] = [p.at[0] as f32 + rim.x, p.at[2] as f32 + rim.z];
                        p.at[1] as f32 + rim.y - (gx * x + gz * z)
                    })
                    .fold(f32::MIN, f32::max);
                assert!(
                    over.abs() < 5e-3,
                    "slope {gx} {gz}, align {align}, tilt {tilt}: its rim stands {over} m over the ground"
                );
            }
        }
    }
}
