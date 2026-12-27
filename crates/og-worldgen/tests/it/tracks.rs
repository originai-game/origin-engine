//! Wheel tracks' contract: read between samples, they place a rut where the
//! road has it, though the rut is narrower than the samples lie apart, and
//! nowhere else.

use og_worldgen::corridor::{Part, Section};
use og_worldgen::pavement::{Pavement, Road};
use og_worldgen::tracks::beside_ruts;
use og_worldgen::vary::Vary;
use og_worldgen::{Lattice, Region};

const RUT: [f64; 2] = [0.5, 1.1];

/// A road from `a` to `b` with a rut either side.
fn road(a: [f64; 2], b: [f64; 2]) -> Road {
    let part = |name: &str, width, top: f32| Part {
        name: name.into(),
        width,
        top: [top; 2],
        layer: None,
        on: Default::default(),
        beside: Default::default(),
    };
    let section = Section {
        parts: vec![
            part("strip", 0.5, 0.05),
            part("rut", 0.6, -0.05),
            part("edge", 1.4, 0.0),
        ],
        ..Section::default()
    };
    let [dx, dz] = [b[0] - a[0], b[1] - a[1]];
    let length = (dx * dx + dz * dz).sqrt();
    let stations: Vec<_> = (0..=length as usize)
        .map(|k| k as f64 / length.floor())
        .map(|t| {
            let at = |i: usize| a[i] + (b[i] - a[i]) * t;
            [at(0), 0.0, at(1), length * t]
        })
        .collect();
    Road::new(&stations, vec![], section, &Default::default(), &[]).unwrap()
}

/// How strongly the texels round `(x, z)`, a metre apart from sample 0, read
/// as a rut's bed there: the drawing's own reading of them.
fn bed(texels: &[[u8; 4]], side: usize, [x, z]: [f64; 2]) -> f64 {
    let (c, r) = (x.floor(), z.floor());
    let (u, v) = (x - c, z - r);
    let texel = |i: usize, j: usize, k: usize| {
        f64::from(texels[(r as usize + j) * side + c as usize + i][k]) / 255.0
    };
    let read = |k| {
        (texel(0, 0, k) * (1.0 - u) + texel(1, 0, k) * u) * (1.0 - v)
            + (texel(0, 1, k) * (1.0 - u) + texel(1, 1, k) * u) * v
    };
    let place = (read(0) * 2.0 - 1.0).abs();
    if place > read(1) && place < read(2) {
        read(3)
    } else {
        0.0
    }
}

#[test]
fn a_rut_narrower_than_the_samples_is_read_where_it_lies() {
    let lines = [[[4.0, 9.0], [58.0, 41.0]], [[30.0, 60.0], [38.0, 3.0]]];
    let pavement = Pavement::new(lines.map(|[a, b]| road(a, b)).into());
    let lattice = Lattice { spacing: [1.0; 2] };
    let region = |start, halo| Region {
        start,
        size: [65, 65],
        halo,
    };
    let texels = pavement.tracks(&lattice, region([0, 0], 0)).unwrap();
    // Metres from the nearer rut's middle, and between the roads' lines.
    let place = |[a, b]: [[f64; 2]; 2], p: [f64; 2]| {
        let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
        let len = (dx * dx + dz * dz).sqrt();
        let along = ((p[0] - a[0]) * dx + (p[1] - a[1]) * dz) / len;
        let off = ((p[0] - a[0]) * dz - (p[1] - a[1]) * dx).abs() / len;
        (off, along > 2.0 && along < len - 2.0)
    };
    let mut found = 0;
    for i in 0..640 * 640 {
        let p = [f64::from(i % 640) * 0.1, f64::from(i / 640) * 0.1];
        let near = lines.map(|l| place(l, p));
        let inside = |by: f64| (near.iter()).any(|&(d, _)| d > RUT[0] - by && d < RUT[1] + by);
        let read = bed(&texels, 65, p);
        assert!(read == 0.0 || inside(0.12), "a rut at {p:?}, {near:?}");
        // Whole well inside a rut, off the crossing and the roads' ends.
        for k in 0..2 {
            let ((d, whole), (other, _)) = (near[k], near[1 - k]);
            if whole && other > 9.0 && d > RUT[0] + 0.12 && d < RUT[1] - 0.12 {
                assert!(read > 0.45, "no rut at {p:?}, {near:?}: {read}");
                found += 1;
            }
        }
    }
    assert!(found > 1000);

    // The neighbour's own samples, and those of its halo, are the same.
    let beside = pavement.tracks(&lattice, region([20, 0], 3)).unwrap();
    for r in 0..65 {
        for c in 20..65 {
            assert_eq!(beside[(r + 3) * 71 + c - 20 + 3], texels[r * 65 + c]);
        }
    }
}

#[test]
fn a_ruts_edges_lie_where_its_tracks_are_drawn() {
    // A winding road, its section varied and holed, with a bridge.
    let plain = road([0.0, 0.0], [1.0, 0.0]).section;
    let at = |k: usize| {
        let x = k as f64 * 0.5;
        [
            x + 4.0,
            0.0,
            20.0 + 9.0 * og_core::math::double::sin(x / 11.0),
            0.0,
        ]
    };
    let mut stations: Vec<[f64; 4]> = (0..=140).map(at).collect();
    for k in 1..stations.len() {
        let ([x, _, z, d], [u, _, w, _]) = (stations[k - 1], stations[k]);
        stations[k][3] = d + ((u - x) * (u - x) + (w - z) * (w - z)).sqrt();
    }
    let vary = Vary {
        seed: 3,
        holes: 0.4,
        ..Vary::default()
    };
    let lies = vec![[0.6, 0.0, 0.0, 0.0]; stations.len()];
    let bridge = [30.3, 38.7];
    let road = Road::new(&stations, vec![bridge], plain, &vary, &lies).unwrap();
    let line = road.line.clone();
    let pavement = Pavement::new(vec![road]);
    let lattice = Lattice { spacing: [0.25; 2] };
    let region = Region {
        start: [0, 0],
        size: [321, 161],
        halo: 0,
    };
    let texels = pavement.tracks(&lattice, region).unwrap();
    let off = beside_ruts(&pavement.ruts(), &lattice, region);
    let (mut inside, mut outside) = (0, 0);
    for (texel, (i, off)) in texels.iter().zip(off.data.iter().enumerate()) {
        let [place, inner, outer, lies] = texel.map(|v| f64::from(v) / 255.0);
        let place = (place * 2.0 - 1.0).abs();
        // A texel's steps, and a station's turn, either way.
        let margin = 0.03;
        let p = [(i % 321) as f64 * 0.25, (i / 321) as f64 * 0.25];
        let end = [0.0, line.length()].into_iter().chain(bridge).any(|d| {
            let s = line.at(d).at;
            (s[0] - p[0]).abs().max((s[2] - p[1]).abs()) < 2.5
        });
        if end {
            continue;
        }
        if lies > 0.0 && place > inner + margin && place < outer - margin {
            assert!(*off == 0.0, "{off} m off a drawn rut at {p:?}");
            inside += 1;
        } else if lies == 0.0 || place < inner - margin || place > outer + margin {
            assert!(*off > 0.0, "in a rut none is drawn at {p:?}");
            outside += 1;
        }
    }
    assert!(inside > 500 && outside > 20_000, "{inside}, {outside}");
}
