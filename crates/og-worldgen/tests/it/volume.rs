//! A volume carved across a tile edge through the stage graph: both tiles
//! make the same vertices on the shared edge, normals included, and where
//! only one tile replaces its ground there, its vertices lie on the
//! heightfield edge the other tile draws.

use og_core::hash::StableHasher;
use og_core::noise::{Fbm, NoiseKind};
use og_worldgen::graph::{Context, Graph, Layer, MemoryStore, Mesh, Stage};
use og_worldgen::sample::{self, Noise};
use og_worldgen::volume::{Tunnel, Volume, Volumes};
use og_worldgen::{Field, Lattice, Region};

struct Source(Noise);

impl Stage for Source {
    fn kind(&self) -> &'static str {
        "noise"
    }
    fn reads(&self) -> &'static [&'static str] {
        &[]
    }
    fn writes(&self) -> &'static [&'static str] {
        &["height"]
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

#[test]
fn a_shallow_tunnel_keeps_the_intact_ground_above_its_roof() {
    use og_worldgen::volume::{Density, extract, tunnel};
    let region = Region {
        start: [0, 0],
        size: [9, 9],
        halo: 0,
    };
    let heights = Field::from_fn(region, |_, _| 0.0);
    let mut density = Density::new(
        Lattice { spacing: [1.0; 2] },
        &heights,
        region,
        2,
        0.5,
        [-4.0, 1.0],
    )
    .unwrap();
    let mut bore = Tunnel {
        points: vec![[2.0, -2.0, 4.0], [6.0, -2.0, 4.0]],
        radius: vec![1.0; 2],
        spline: false,
        blend: 0.0,
    };
    tunnel(&mut density, &bore);
    let covered = extract(&density, region);
    assert!(!covered.indices.is_empty());
    assert!(covered.positions.iter().all(|p| p[1] < -0.9));
    assert!(covered.holes.data.iter().all(|&h| h == 0));
    bore.points[1][1] = 0.5;
    tunnel(&mut density, &bore);
    let open = extract(&density, region);
    assert_eq!(open.holes.at(6, 4), 1);
    assert_eq!(open.holes.at(0, 0), 0);
}

#[test]
fn a_tunnel_across_a_tile_edge_meets_on_the_edge() {
    let lattice = Lattice {
        spacing: [1.5, 1.25],
    };
    let noise = Noise {
        fbm: Fbm {
            seed: 3,
            kind: NoiseKind::Perlin,
            octaves: 4,
            frequency: 1.0 / 60.0,
            lacunarity: 2.0,
            gain: 0.5,
            ..Fbm::default()
        },
        amplitude: 6.0,
        offset: 10.0,
    };
    let a = Region {
        start: [400, -200],
        size: [33, 33],
        halo: 0,
    };
    let b = a.neighbour([1, 0]);
    let edge = lattice.position([b.start[0], 0])[0];
    let z0 = lattice.position([0, a.start[1]])[1];
    // Into the hill from the west, under the edge, out on the east side.
    let tunnel = Volume::Tunnel(Tunnel {
        points: vec![
            [edge - 30.0, 9.0, z0 + 12.0],
            [edge - 4.0, 6.0, z0 + 20.0],
            [edge + 6.0, 6.5, z0 + 18.0],
            [edge + 30.0, 10.0, z0 + 24.0],
        ],
        radius: vec![3.0, 3.5, 3.5, 3.0],
        spline: true,
        blend: 1.0,
    });
    let mut g = Graph::new();
    let height = g.add(Source(noise), &[]).unwrap();
    let carve = g
        .add(
            Volumes {
                volumes: vec![tunnel],
                subdivide: 2,
                step: 0.5,
            },
            &[g.port(height, "height").unwrap()],
        )
        .unwrap();
    let wanted = [
        g.port(carve, "holes").unwrap(),
        g.port(carve, "mesh").unwrap(),
        g.port(height, "height").unwrap(),
    ];
    let tile = |region| {
        let mut out = g
            .eval(&lattice, region, 1, &wanted, &mut MemoryStore::default())
            .unwrap()
            .layers
            .into_iter();
        let (Some(Layer::U8(holes)), Some(Layer::Mesh(mesh)), Some(Layer::F32(heights))) =
            (out.next(), out.next(), out.next())
        else {
            panic!("the volume stage writes holes and a mesh");
        };
        (holes, mesh, heights)
    };
    let (ha, ma, heights_a): (Field<u8>, Mesh, Field<f32>) = tile(a);
    let (hb, mb, _) = tile(b);
    assert_eq!(ha.region.size, [32, 32], "the holes cover the tile's cells");
    assert!(ha.data.contains(&1) && hb.data.contains(&1));
    let on_edge = |m: &Mesh| -> Vec<([u64; 3], [u32; 3])> {
        let mut v: Vec<_> = m
            .positions
            .iter()
            .zip(&m.normals)
            .filter(|(p, _)| p[0] == edge)
            .map(|(p, n)| (p.map(f64::to_bits), n.map(f32::to_bits)))
            .collect();
        v.sort();
        v.dedup();
        v
    };
    // Each tile writes only its own interior.
    assert!(ma.positions.iter().all(|p| p[0] <= edge));
    assert!(mb.positions.iter().all(|p| p[0] >= edge));
    let (ea, eb) = (on_edge(&ma), on_edge(&mb));
    assert!(!ea.is_empty() && !eb.is_empty());
    // The heightfield's edge between the tiles: tile a's last column.
    let ground = |z: f64| {
        let t = (z - z0) / lattice.spacing[1];
        let r = (t.floor() as usize).min(31);
        let f = (t - r as f64) as f32;
        let (h0, h1) = (heights_a.at(32, r), heights_a.at(32, r + 1));
        f64::from(h0 * (1.0 - f) + h1 * f)
    };
    let mut shared = 0;
    for (mine, theirs) in [(&ea, &eb), (&eb, &ea)] {
        for (p, n) in mine {
            if theirs.binary_search(&(*p, *n)).is_ok() {
                shared += 1;
                continue;
            }
            let p = p.map(f64::from_bits);
            assert!(
                theirs.iter().all(|(q, _)| q.map(f64::from_bits) != p),
                "a vertex at {p:?} on the edge has a different normal in each tile"
            );
            assert!(
                (p[1] - ground(p[2])).abs() < 1e-3,
                "a vertex on the edge at {p:?} is neither the other tile's nor on the ground"
            );
        }
    }
    // The tunnel's own walls cross the edge in both tiles.
    assert!(shared > 0);
}
