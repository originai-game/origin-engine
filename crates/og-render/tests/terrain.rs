use glam::{Vec2, Vec3, Vec3Swizzles};
use og_render::terrain_edit::{Brush, apply};
use og_render::{
    ControlPyramid, FieldTiles, RenderScene, Terrain, TerrainControl, TerrainData, TerrainHalo,
    TerrainView,
};

/// A point of `d`'s own space on its ground's grid.
fn on_grid(d: &TerrainData, p: Vec2) -> glam::DVec2 {
    let start = glam::DVec2::new(f64::from(d.start[0]), f64::from(d.start[1]));
    start + ((p + d.size * 0.5) / d.cell()).as_dvec2()
}

#[test]
fn an_offshore_view_keeps_a_ridge_the_next_ring_would_miss() {
    // The ridge at z=62 is exact at 2 m spacing, gone at 4 m. The 1 m
    // level ends offshore, so the first drawn level is already 2 m.
    let mut data = TerrainData::flat(Vec2::splat(128.0), 129, 129);
    let heights = std::sync::Arc::make_mut(&mut data.heights);
    for (row, h) in [(125, 1.0), (126, 2.0), (127, 1.0)] {
        heights[row * 129..(row + 1) * 129].fill(h);
    }
    let mut scene = RenderScene::new();
    let handle = scene.add_terrain(data);
    scene.world.terrains.push(Terrain::new(handle));
    let view = TerrainView {
        camera: Vec3::new(0.0, 4.0, 148.0),
        far: 500.0,
        pixel: 0.001,
        detail: 0.0,
    };
    let clip = scene.terrain_clipmap(0, &view).unwrap();
    let first = &clip.levels[0];
    assert_eq!(first.step, 2.0);
    assert!(first.morph && first.morph_start * 2.0 >= 86.0);
}

/// Ground of 1 m samples about (`c0`, `r0`) of one endless field.
fn ground(c0: i64, r0: i64, quads: u32, halo: u32) -> TerrainData {
    let field = |c: i64, r: i64| {
        let (x, z) = ((c0 + c) as f32, (r0 + r) as f32);
        6.0 * (x * 0.31).sin() + 4.0 * (z * 0.47 + x * 0.13).cos() + 0.02 * x * (z * 1.7).sin()
    };
    let n = quads + 1;
    let grid = |h: i64| {
        let range = -h..i64::from(n) + h;
        range
            .clone()
            .flat_map(|r| range.clone().map(move |c| field(c, r)))
            .collect()
    };
    TerrainData {
        heights: grid(0),
        halo: (halo > 0).then(|| TerrainHalo {
            samples: halo,
            heights: grid(halo.into()),
            holes: None,
        }),
        ..TerrainData::flat(Vec2::splat(quads as f32), n, n)
    }
}

/// The height and packed normal bits of every sample of `level`'s column or
/// row on one edge of `d`, in 16-quad tiles.
fn edge(d: &TerrainData, level: u32, along_z: bool, far: bool) -> Vec<(u32, u32)> {
    let layout = d.layout(16).unwrap();
    let pyramid = d.height_pyramid(&layout);
    let (tiles, _) = layout.tiles(level);
    let across = if far { tiles - 1 } else { 0 };
    let mut out = Vec::new();
    for t in 0..tiles {
        let (x, z) = if along_z { (across, t) } else { (t, across) };
        let tile = d.tile(&layout, layout.index(level, x, z), &pyramid, None, None);
        for i in 0..17 {
            let e = if far { 16 } else { 0 };
            let (c, r) = if along_z { (e, i) } else { (i, e) };
            out.push((
                tile.heights[(r + 1) * 19 + c + 1].to_bits(),
                tile.normals[r * 17 + c],
            ));
        }
    }
    out
}

#[test]
fn terrains_sharing_an_edge_draw_it_alike_as_far_as_their_halo_reaches() {
    // 64 quads in tiles of 16: three levels, whose coarsest needs 7 samples.
    let mut west = ground(0, 0, 64, 7);
    let mut east = ground(64, 0, 64, 7);
    let mut south = ground(0, 64, 64, 7);
    let alike = |west: &TerrainData, east: &TerrainData, south: &TerrainData| {
        for level in 0..3 {
            assert_eq!(
                edge(west, level, true, true),
                edge(east, level, true, false)
            );
            assert_eq!(
                edge(west, level, false, true),
                edge(south, level, false, false)
            );
        }
        for i in -32..=32 {
            let z = i as f32;
            let (a, b) = (Vec2::new(32.0, z), Vec2::new(-32.0, z));
            assert_eq!(west.normal(a), east.normal(b));
        }
    };
    alike(&west, &east, &south);
    // Without the halo the same edge is lit two ways.
    let bare = |c0| ground(c0, 0, 64, 0);
    assert_ne!(
        edge(&bare(0), 0, true, true),
        edge(&bare(64), 0, true, false)
    );

    // A brush beside the edge, over the west terrain alone or both, moves
    // what each knows of the other; the pyramid follows the halo's edits.
    let layout = west.layout(16).unwrap();
    let mut pyramid = east.height_pyramid(&layout);
    for (x, mode) in [(60.0, 0), (62.0, 3), (68.0, 1)] {
        for (d, at) in [
            (&mut west, Vec3::new(x - 32.0, 0.0, 28.0)),
            (&mut east, Vec3::new(x - 96.0, 0.0, 28.0)),
            (&mut south, Vec3::new(x - 32.0, 0.0, -36.0)),
        ] {
            apply(
                d,
                &Brush {
                    mode,
                    center: on_grid(d, at.xz()),
                    height: 0.0,
                    radius: 3.0,
                    falloff: 1.0,
                    strength: 0.75,
                    layer: 0,
                },
                1,
            );
        }
        let c = Vec2::new(x - 96.0, 28.0);
        let (lo, hi) = layout.samples_in(c - 3.0, c + 3.0);
        pyramid.update(&layout, |c, r| east.at(c, r), lo, hi);
        assert_eq!(pyramid, east.height_pyramid(&layout));
    }
    alike(&west, &east, &south);
}

#[test]
fn terrains_cut_from_one_field_blend_its_layers_as_the_whole_does() {
    let painted = |c0: i64, r0: i64, quads: u32| {
        let mut d = ground(c0, r0, quads, 7);
        let side = quads + 1 + 14;
        let rgba = (0..side * side).flat_map(|i| {
            let (x, z) = (c0 + i64::from(i % side) - 7, r0 + i64::from(i / side) - 7);
            let v = (x * 37 + z * 101 + x * z * 5).rem_euclid(256) as u8;
            [255 - v, v, v / 2, 0]
        });
        d.control = Some(TerrainControl {
            width: side,
            height: side,
            rgba: rgba.collect(),
        });
        d
    };
    let mut whole = painted(0, 0, 128);
    let mut parts = [(0, 0), (64, 0), (0, 64), (64, 64)].map(|(c, r)| (c, r, painted(c, r, 64)));
    let layout = whole.layout(16).unwrap();
    let mut pyramid = ControlPyramid::new(&layout, whole.control.as_ref().unwrap()).unwrap();
    let alike = |whole: &ControlPyramid, parts: &[(i64, i64, TerrainData)]| {
        for (c, r, part) in parts {
            let own = part.layout(16).unwrap();
            let p = ControlPyramid::new(&own, part.control.as_ref().unwrap()).unwrap();
            for level in 0..own.levels {
                let (tx, tz) = own.tiles(level);
                let (x0, z0) = ((*c as u32 / 16) >> level, (*r as u32 / 16) >> level);
                for (x, z) in (0..tz).flat_map(|z| (0..tx).map(move |x| (x, z))) {
                    let there = layout.index(level, x0 + x, z0 + z);
                    // Every texel, those drawn past the edge included.
                    assert_eq!(
                        p.tile(&own, own.index(level, x, z)),
                        whole.tile(&layout, there)
                    );
                }
            }
        }
    };
    alike(&pyramid, &parts);
    // A brush over the corner all four share.
    let paint = |d: &mut TerrainData, x: f32, z: f32| {
        let brush = Brush {
            mode: 4,
            center: on_grid(d, Vec2::new(x, z)),
            height: 0.0,
            radius: 5.0,
            falloff: 1.0,
            strength: 0.75,
            layer: 1,
        };
        apply(d, &brush, 1)
    };
    paint(&mut whole, 1.0, -2.0);
    for (c, r, part) in &mut parts {
        // Field sample (65, 62), from the part's own centre.
        paint(part, 65.0 - (*c as f32 + 32.0), 62.0 - (*r as f32 + 32.0));
    }
    let c = Vec2::new(1.0, -2.0);
    pyramid.update(&layout, whole.control.as_ref().unwrap(), c - 5.0, c + 5.0);
    let anew = ControlPyramid::new(&layout, whole.control.as_ref().unwrap());
    assert_eq!(Some(&pyramid), anew.as_ref());
    alike(&pyramid, &parts);
}

#[test]
fn an_edited_fields_tiles_are_those_of_the_field_it_became() {
    let mut d = ground(0, 0, 64, 7);
    d.control = Some(TerrainControl {
        width: 65,
        height: 65,
        rgba: (0..65 * 65 * 4).map(|i| (i * 31 % 251) as u8).collect(),
    });
    d.holes = Some((0..64 * 64).map(|i| u8::from(i % 97 == 0)).collect());
    let layout = d.layout(16).unwrap();
    let all = |f: &FieldTiles| -> Vec<_> { (0..layout.tile_count()).map(|i| f.tile(i)).collect() };
    let mut tiles = FieldTiles::new(d.clone(), layout);
    let before = all(&tiles);
    let old = tiles.clone();
    // Raised, painted and cut, away from the middle and unalike in x and z.
    for (mode, x, z) in [(0, 9.0, -21.0), (4, -17.0, 6.0), (5, 20.0, 11.0)] {
        let brush = Brush {
            mode,
            center: on_grid(&d, Vec2::new(x, z)),
            height: 0.0,
            radius: 4.0,
            falloff: 1.0,
            strength: 1.0,
            layer: 1,
        };
        apply(&mut d, &brush, 1);
        let c = Vec2::new(x, z);
        tiles.edit(d.clone(), c - 4.0, c + 4.0);
    }
    let after = all(&tiles);
    assert_eq!(after, all(&FieldTiles::new(d.clone(), layout)));
    assert_eq!(tiles.errors(), FieldTiles::new(d, layout).errors());
    assert_ne!(before, after);
    // A clone a thread still works from keeps its own field.
    assert_eq!(all(&old), before);
}
