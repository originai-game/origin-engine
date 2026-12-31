use glam::{Vec2, Vec3, Vec3Swizzles};
use og_render::terrain_edit::{Brush, apply};
use og_render::{
    ControlPyramid, Dug, FieldTiles, RenderScene, Terrain, TerrainControl, TerrainData,
    TerrainHalo, TerrainView,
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
            tracks: false,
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
        tracks: false,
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

#[test]
fn a_dug_fields_tiles_made_again_are_those_of_the_field_it_became() {
    let quads = 128;
    // Where four tiles meet and at the terrain's edge, dug and heaped, each
    // beside another place in the same frame.
    for at in [Vec2::ZERO, Vec2::new(-64.0, 19.0)] {
        for by in [-4.0, 25.0] {
            let mut d = ground(0, 0, quads, 7);
            let side = quads + 1;
            d.control = Some(TerrainControl {
                width: side,
                height: side,
                rgba: (0..side * side * 4).map(|i| (i * 31 % 251) as u8).collect(),
                tracks: false,
            });
            let layout = d.layout(32).unwrap();
            let mut tiles = FieldTiles::new(d.clone(), layout);
            let before: Vec<_> = (0..layout.tile_count()).map(|i| tiles.tile(i)).collect();
            let dug =
                [(at, 5.0, by), (Vec2::new(37.0, -22.0), 2.0, -by)].map(|(at, radius, by)| {
                    let dug = Dug::new(&d, &layout, at - radius, at + radius);
                    let heights = std::sync::Arc::make_mut(&mut d.heights);
                    for (i, h) in heights.iter_mut().enumerate() {
                        let n = quads as usize + 1;
                        let p = Vec2::new((i % n) as f32, (i / n) as f32) - quads as f32 * 0.5;
                        if p.distance(at) <= radius {
                            *h += by;
                        }
                    }
                    tiles.edit(d.clone(), dug.lo, dug.hi);
                    dug
                });
            let anew = FieldTiles::new(d.clone(), layout);
            let mut seen = 0;
            for (i, was) in (0..).zip(&before) {
                let now = anew.tile(i);
                assert_eq!(tiles.tile_again(i, was, &dug), now, "tile {i}");
                let moved = tiles.horizon_again(i, &was.horizon, &dug);
                assert_eq!(moved.is_some(), was.horizon != now.horizon);
                seen += usize::from(was.heights == now.heights && moved.is_some());
            }
            assert!(seen > 0, "no tile further off sees it");
            // Painted in the same frame, before it was dug or after.
            let at = Vec2::new(-20.0, 9.0);
            let painted = Dug::new(&d, &layout, at - 4.0, at + 4.0);
            let brush = Brush {
                mode: 4,
                center: on_grid(&d, at),
                height: 0.0,
                radius: 4.0,
                falloff: 1.0,
                strength: 1.0,
                layer: 1,
            };
            apply(&mut d, &brush, 1);
            tiles.edit(d.clone(), painted.lo, painted.hi);
            let after = Dug::new(&d, &layout, at, at);
            let [first, second] = dug;
            let anew = FieldTiles::new(d, layout);
            for dug in [
                vec![first.clone(), second.clone(), painted.clone()],
                vec![first.and(second).and(painted).and(after)],
            ] {
                for (i, was) in (0..).zip(&before) {
                    assert_eq!(tiles.tile_again(i, was, &dug), anew.tile(i), "tile {i}");
                }
            }
        }
    }
}

/// A `quads`-wide square of one world of 1 m samples, its first sample at
/// (`c`, `r`), and where it stands: gentle ground with steep hills on it.
fn part(c: i64, r: i64, quads: u32) -> (FieldTiles, glam::Mat4, (f32, f32)) {
    let data = part_data(c, r, quads);
    let half = quads as f32 * 0.5;
    let at = Vec3::new(c as f32 + half, 0.0, r as f32 + half);
    let range = data.range();
    let layout = data.layout(32).unwrap();
    let field = FieldTiles::new(data, layout);
    (field, glam::Mat4::from_translation(at), range)
}

fn part_data(c: i64, r: i64, quads: u32) -> TerrainData {
    let n = quads + 1;
    let height = |c: i64, r: i64| {
        let (x, z) = (c as f32, r as f32);
        let hill = |hx: f32, hz: f32, h: f32, w: f32| {
            let d = Vec2::new(x - hx, z - hz) / w;
            h * (-d.length_squared()).exp()
        };
        1.5 * (x * 0.11).sin() * (z * 0.07).cos()
            + hill(41.0, 70.0, 26.0, 9.0)
            + hill(139.0, 121.0, 45.0, 17.0)
            + hill(230.0, 33.0, 60.0, 21.0)
    };
    TerrainData {
        heights: (0..i64::from(n))
            .flat_map(|j| (0..i64::from(n)).map(move |i| (i, j)))
            .map(|(i, j)| height(c + i, r + j))
            .collect(),
        ..TerrainData::flat(Vec2::splat(quads as f32), n, n)
    }
}

fn angles(words: &[u32]) -> Vec<i32> {
    let two = |w: &u32| [(w & 4095) as i32, (w >> 12) as i32];
    words.iter().flat_map(two).collect()
}

/// The angles (degrees) texel by texel of the horizons of `d`'s four finest
/// tiles, marched as `HeightPyramid::horizon` does but in f64 throughout.
fn exact_horizons(d: &TerrainData) -> Vec<f64> {
    const D: f64 = std::f64::consts::FRAC_1_SQRT_2;
    const DIRS: [(f64, f64); 8] = [
        (1.0, 0.0),
        (D, D),
        (0.0, 1.0),
        (-D, D),
        (-1.0, 0.0),
        (-D, -D),
        (0.0, -1.0),
        (D, -D),
    ];
    let h = |x: i64, z: i64| f64::from(d.at(x.clamp(0, 256), z.clamp(0, 256)));
    let ground = |x: f64, z: f64| {
        let (i, j) = (x.floor(), z.floor());
        let (f, g) = (x - i, z - j);
        let (i, j) = (i as i64, j as i64);
        let a = h(i, j) * (1.0 - f) + h(i + 1, j) * f;
        let b = h(i, j + 1) * (1.0 - f) + h(i + 1, j + 1) * f;
        a * (1.0 - g) + b * g
    };
    let highest = |lo: (i64, i64), hi: (i64, i64)| {
        (lo.1..=hi.1)
            .flat_map(|z| (lo.0..=hi.0).map(move |x| (x, z)))
            .map(|(x, z)| h(x, z))
            .fold(f64::NEG_INFINITY, f64::max)
    };
    let mut out = Vec::new();
    for i in 0..4 * 33 * 33 {
        let (tile, j, i) = (i / 1089, i / 33 % 33, i % 33);
        let x = f64::from(tile % 2 * 128 + i * 4);
        let z = f64::from(tile / 2 * 128 + j * 4);
        for (dx, dz) in DIRS {
            let (mut best, mut s) = (f64::NEG_INFINITY, 1.0);
            while s <= 256.0 * 2f64.sqrt() {
                let (u, v) = (x + dx * s, z + dz * s);
                if u < 0.0 || v < 0.0 || u > 256.0 || v > 256.0 {
                    break;
                }
                let (c, r) = (u.floor() as i64, v.floor() as i64);
                let (top, near) = if s <= 32.0 {
                    (ground(u, v), s)
                } else if s <= 64.0 {
                    (highest((c, r), (c + 1, r + 1)), s - 2.0)
                } else {
                    // Every second sample's maximum over those beside it.
                    let (c, r) = (c.div_euclid(2) * 2, r.div_euclid(2) * 2);
                    (highest((c - 1, r - 1), (c + 3, r + 3)), s - 4.0)
                };
                best = best.max((top - ground(x, z)) / near);
                s = (s * (1.0 + 1.0 / 32.0)).max(s + 1.0);
            }
            out.push(best.atan().to_degrees());
        }
    }
    out
}

#[test]
fn a_lone_terrain_is_shaded_as_exact_directions_shade_it() {
    for relief in [1.0, 4.0] {
        let mut d = part_data(0, 0, 256);
        d.heights = d.heights.iter().map(|h| h * relief).collect();
        let layout = d.layout(128).unwrap();
        let exact = exact_horizons(&d);
        let field = FieldTiles::new(d, layout);
        let made: Vec<f64> = (0..4)
            .flat_map(|t| angles(&field.tile(layout.index(0, t % 2, t / 2)).horizon))
            .map(|a| f64::from(a) / 4095.0 * 180.0 - 90.0)
            .collect();
        assert_eq!(made.len(), exact.len());
        for sun in [5.0, 9.0, 15.0] {
            let other = |(a, b): &(&f64, &f64)| (**a > sun) != (**b > sun);
            let wrong = made.iter().zip(&exact).filter(other).count();
            let share = wrong as f64 / made.len() as f64;
            assert!(share < 0.001, "relief {relief}, sun {sun}: {share}");
        }
    }
}

/// What `others` add to tile `index` of `own`.
fn beside(
    own: &(FieldTiles, glam::Mat4, (f32, f32)),
    index: u32,
    others: &[&(FieldTiles, glam::Mat4, (f32, f32))],
) -> Vec<u32> {
    let mut build = own.0.begin_beside(index, None, &[]);
    for o in others {
        if let Some(at) = lies(own, o) {
            own.0.add_beside(&mut build, &o.0, &at, false);
        }
    }
    own.0.finish_beside(build)
}

fn lies(
    a: &(FieldTiles, glam::Mat4, (f32, f32)),
    b: &(FieldTiles, glam::Mat4, (f32, f32)),
) -> Option<og_render::Beside> {
    og_render::Beside::new((a.0.layout(), a.1, a.2), (b.0.layout(), b.1, b.2))
}

#[test]
fn a_world_cut_into_terrains_is_shaded_as_it_is_whole() {
    let (whole, _, _) = part(0, 0, 256);
    let parts: Vec<_> = (0..64).map(|i| part(i % 8 * 32, i / 8 * 32, 32)).collect();
    let (mut alike, mut alone, mut count) = (0, 0, 0);
    for (i, own) in parts.iter().enumerate() {
        let others: Vec<_> = parts
            .iter()
            .enumerate()
            .filter_map(|(j, p)| (j != i).then_some(p))
            .collect();
        let tile = own.0.tile(0);
        let shaded = tile.with_beside(&beside(own, 0, &others));
        let there = whole.layout().index(0, i as u32 % 8, i as u32 / 8);
        let want = angles(&whole.tile(there).horizon);
        // Horizons under 1° are not looked for; within half a degree.
        let near = |a: i32, b: i32| (a.max(2071) - b.max(2071)).abs() <= 11;
        for ((s, a), w) in angles(&shaded.horizon)
            .into_iter()
            .zip(angles(&tile.horizon))
            .zip(want)
        {
            count += 1;
            alike += usize::from(near(s, w));
            alone += usize::from(near(a, w));
        }
    }
    assert!(alike * 100 > count * 97, "{alike} of {count}");
    assert!(alone * 100 < count * 70, "{alone} of {count}");
}

#[test]
fn a_terrain_that_goes_or_changes_leaves_a_horizon_no_trace() {
    // Coarser tiles too, and a middle one that differs in size.
    let own = part(64, 64, 64);
    let west = part(0, 64, 64);
    let north = part(64, 32, 32);
    let mut east = part(128, 64, 64);
    for index in 0..own.0.layout().tile_count() {
        let all = beside(&own, index, &[&west, &north, &east]);
        assert_eq!(all, beside(&own, index, &[&east, &north, &west]));
        let gone = lies(&own, &east).unwrap();
        let mut build = own.0.begin_beside(index, Some(&all), &[gone]);
        for o in [&west, &north] {
            let at = lies(&own, o).unwrap();
            own.0.add_beside(&mut build, &o.0, &at, true);
        }
        let left = own.0.finish_beside(build);
        assert_eq!(left, beside(&own, index, &[&west, &north]));
        assert_ne!(left, all);
        let mut build = own.0.begin_beside(index, Some(&left), &[]);
        own.0.add_beside(&mut build, &east.0, &gone, false);
        assert_eq!(own.0.finish_beside(build), all);
    }
    // Edited in place, it is read as the field it became.
    let raise = |f: &mut TerrainData| {
        let brush = Brush {
            mode: 0,
            center: on_grid(f, Vec2::new(-9.0, 14.0)),
            height: 0.0,
            radius: 6.0,
            falloff: 1.0,
            strength: 30.0,
            layer: 0,
        };
        apply(f, &brush, 1);
    };
    let mut data = part_data(128, 64, 64);
    raise(&mut data);
    let at = Vec2::new(-9.0, 14.0);
    // The tile nearest it.
    let near = own.0.layout().index(0, 1, 1);
    let old = beside(&own, near, &[&east]);
    east.0.edit(data.clone(), at - 6.0, at + 6.0);
    east.2 = data.range();
    let edited = beside(&own, near, &[&east]);
    let layout = data.layout(32).unwrap();
    east.0 = FieldTiles::new(data, layout);
    assert_eq!(edited, beside(&own, near, &[&east]));
    assert_ne!(edited, old);
}

#[test]
fn painting_a_layer_leaves_the_wheel_tracks_as_they_are() {
    let mut d = ground(0, 0, 64, 7);
    let tracks: Vec<u8> = (0..65 * 65 * 4).map(|i| (i * 7 % 253) as u8).collect();
    let page = [255, 0, 0, 0].repeat(65 * 65);
    d.control = Some(TerrainControl {
        width: 65,
        height: 65,
        rgba: page.into_iter().chain(tracks.iter().copied()).collect(),
        tracks: true,
    });
    let brush = Brush {
        mode: 4,
        center: on_grid(&d, Vec2::ZERO),
        height: 0.0,
        radius: 6.0,
        falloff: 0.0,
        strength: 1.0,
        layer: 5,
    };
    // A layer of a second page, which the map did not hold yet.
    apply(&mut d, &brush, 2);
    let c = d.control.as_ref().unwrap();
    assert_eq!((c.pages(), c.stored()), (2, 3));
    assert_eq!(&c.page(2).rgba[..], &tracks[..]);
    let weights = d.control_at(Vec2::ZERO);
    assert_eq!((weights[0], weights[5]), (0.0, 1.0));
}

/// The mean linear light, seen from above, of the ground within 40 cm of
/// `x`: heights a metre apart along x (`height`), its layer displaced,
/// under a sun alone, 0.12 up for 1 towards -x.
fn sunlit(renderer: &mut og_render::Renderer, x: f32, height: fn(u32) -> f32) -> f32 {
    use og_render::{Background, Camera, Exposure, Projection, RenderTarget, TerrainLayer};
    let mut scene = RenderScene::new();
    let mut data = TerrainData::flat(Vec2::splat(128.0), 129, 129);
    data.heights = (0..129 * 129).map(|i| height(i % 129)).collect();
    let ground = data.at((x + 64.0) as i64, 64);
    let handle = scene.add_terrain(data);
    scene.world.terrains.push(Terrain {
        layers: vec![TerrainLayer {
            color: Vec3::splat(0.8),
            roughness: 1.0,
            displacement: 0.1,
            ..Default::default()
        }],
        horizon_shadows: false,
        ..Terrain::new(handle)
    });
    scene.frame.camera = Camera {
        position: Vec3::new(x, ground + 1.5, 0.5),
        target: Vec3::new(x, ground, 0.5),
        up: Vec3::Z,
        projection: Projection::Perspective {
            fov_y_degrees: 30.0,
        },
        near: 0.05,
        exposure: Exposure::Manual { ev: 0.0 },
        ..Default::default()
    };
    scene.lighting.environment.background = Background::Color(Vec3::ZERO);
    scene.lighting.environment.intensity = 0.0;
    let light = &mut scene.lighting.light;
    light.direction_to_light = Vec3::new(-1.0, 0.12, 0.0).normalize();
    light.color = Vec3::ONE;
    light.intensity = 12.0;
    scene.look.post.tonemap = og_render::Tonemap::None;
    scene.look.post.bloom = None;
    scene.look.post.gi = None;
    scene.look.post.ssr = None;
    scene.look.post.ao = None;
    for tick in 1..4 {
        scene.frame.tick = tick;
        renderer
            .render_capture(&scene, &RenderTarget::Offscreen)
            .expect("render");
    }
    let image = renderer.read_offscreen().expect("capture");
    let pixels = image.pixels.as_chunks::<4>().0;
    let light = |p: &[u8; 4]| (f32::from(p[1]) / 255.0).powf(2.2);
    pixels.iter().map(light).sum::<f32>() / pixels.len() as f32
}

#[test]
#[ignore = "requires GPU"]
fn a_displaced_grounds_triangles_do_not_stand_out_under_a_low_sun() {
    let mut renderer = og_render::Renderer::new_blocking(&og_render::RenderDesc {
        width: 64,
        height: 64,
        ..Default::default()
    })
    .expect("renderer");
    // One metre in four falls 0.17: its own plane turns from the sun, the
    // ground's normal there (half that slope) does not.
    let stepped = |c: u32| -0.17 * (c / 4) as f32;
    let level = sunlit(&mut renderer, 1.5, stepped);
    let turned = sunlit(&mut renderer, -0.5, stepped);
    let past = sunlit(&mut renderer, 0.5, stepped);
    // Ground that falls so all along is turned from the sun, and the foot
    // of a step of 2 m lies in its shadow.
    let away = sunlit(&mut renderer, -0.5, |c| -0.17 * c as f32);
    let foot = sunlit(&mut renderer, -0.5, |c| if c < 63 { 2.0 } else { 0.0 });
    println!(
        "level {level:.4}, turned {turned:.4}, past it {past:.4}, a slope {away:.4}, a step's foot {foot:.4}"
    );
    assert!((0.1..0.9).contains(&level), "{level} on level ground");
    // About (0.12 - 0.085) / 0.12 of the level ground's.
    let share = turned / level;
    assert!(
        (0.15..0.45).contains(&share),
        "{share} of the level ground's"
    );
    // And from there to the level ground's.
    let share = past / level;
    assert!((0.4..1.0).contains(&share), "{share} past the triangle");
    assert!(away < 0.002, "{away} on a slope turned from the sun");
    assert!(foot < 0.002, "{foot} at the foot of a step");
}

#[test]
#[ignore = "requires GPU"]
fn the_ground_takes_the_colour_of_each_of_fifteen_covers_from_afar() {
    use og_render::{Camera, RenderTarget};
    let mut renderer = og_render::Renderer::new_blocking(&og_render::RenderDesc {
        width: 64,
        height: 64,
        ..Default::default()
    })
    .expect("renderer");
    let mut scene = RenderScene::new();
    let ground = scene.add_terrain(TerrainData::flat(glam::Vec2::splat(1024.0), 129, 129));
    scene.world.terrains.push(Terrain::new(ground));
    // Far over where any blade is drawn.
    scene.frame.camera = Camera {
        position: Vec3::new(0.0, 700.0, 0.0),
        target: Vec3::ZERO,
        up: Vec3::Z,
        ..Default::default()
    };
    scene.atmosphere.fog = None;
    let mut red_over_green = |thin: usize| {
        // What is thin hides nothing; the one after them all, red, does.
        scene.world.grass = (0..=thin)
            .map(|k| og_render::GrassDraw {
                terrain: 0,
                grass: og_render::Grass {
                    layers: 0,
                    density: if k == thin { 800.0 } else { 0.001 },
                    base_color: Vec3::new(0.5, 0.01, 0.01),
                    tip_color: Vec3::new(0.5, 0.01, 0.01),
                    dryness: 0.0,
                    seasonal: false,
                    seed: k as u32 + 1,
                    ..Default::default()
                },
            })
            .collect();
        for _ in 0..12 {
            scene.frame.tick += 1;
            renderer
                .render_capture(&scene, &RenderTarget::Offscreen)
                .expect("render");
        }
        let image = renderer.read_offscreen().expect("capture");
        let sum = |c: usize| -> f32 {
            let of = image.pixels.as_chunks::<4>().0.iter();
            of.map(|p| f32::from(p[c])).sum()
        };
        sum(0) / sum(1)
    };
    let (alone, last) = (red_over_green(0), red_over_green(14));
    println!("alone {alone:.3}, the fifteenth {last:.3}");
    assert!(alone > 1.5, "{alone}: a red meadow colours its ground");
    assert!((last / alone - 1.0).abs() < 0.03, "{last} against {alone}");
}

#[test]
#[ignore = "requires GPU"]
fn exposed_soil_among_blades_is_lit_as_ground() {
    use og_render::{Background, Camera, Exposure, RenderTarget, TerrainLayer};
    let mut renderer = og_render::Renderer::new_blocking(&og_render::RenderDesc {
        width: 128,
        height: 128,
        ..Default::default()
    })
    .expect("renderer");
    let mut brightest = |expose_soil: bool| {
        let mut scene = RenderScene::new();
        let ground = scene.add_terrain(TerrainData::flat(Vec2::splat(64.0), 65, 65));
        scene.world.terrains.push(Terrain {
            layers: vec![TerrainLayer {
                color: Vec3::new(0.08, 0.2, 0.04),
                roughness: 1.0,
                ..Default::default()
            }],
            expose_soil,
            ..Terrain::new(ground)
        });
        scene.world.grass = vec![og_render::GrassDraw {
            terrain: 0,
            grass: og_render::Grass {
                layers: 0,
                density: 300.0,
                ..Default::default()
            },
        }];
        scene.frame.camera = Camera {
            position: Vec3::new(0.0, 2.0, 0.0),
            target: Vec3::ZERO,
            up: Vec3::Z,
            exposure: Exposure::Manual { ev: 0.0 },
            ..Default::default()
        };
        scene.atmosphere.fog = None;
        scene.lighting.environment.background = Background::Color(Vec3::ZERO);
        scene.lighting.environment.intensity = 0.0;
        let light = &mut scene.lighting.light;
        light.direction_to_light = Vec3::Y;
        light.color = Vec3::ONE;
        light.intensity = 2.0;
        scene.look.post.tonemap = og_render::Tonemap::None;
        scene.look.post.bloom = None;
        scene.look.post.gi = None;
        for _ in 0..12 {
            scene.frame.tick += 1;
            renderer
                .render_capture(&scene, &RenderTarget::Offscreen)
                .expect("render");
        }
        let image = renderer.read_offscreen().expect("capture");
        let pixels = image.pixels.as_chunks::<4>().0.iter();
        pixels.flat_map(|p| [p[0], p[1], p[2]]).max().unwrap()
    };
    let (covered, exposed) = (brightest(false), brightest(true));
    println!("covered {covered}, exposed {exposed}");
    assert!(covered > 20, "{covered}: nothing is lit");
    assert!(exposed < 230, "{exposed} against {covered}");
}

/// A dome in the middle of the map, as wide as four fifths of it: its height
/// as a grey, and its normals (glTF: red to the right, green up the image).
fn dome() -> [og_render::TextureData; 2] {
    use og_render::{ColorSpace, Mips, TextureData};
    const SIDE: u32 = 128;
    let (mut grey, mut normals) = (Vec::new(), Vec::new());
    for at in 0..SIDE * SIDE {
        let part = |k: u32| (k as f32 + 0.5) / SIDE as f32 - 0.5;
        let (right, down) = (part(at % SIDE), part(at / SIDE));
        let high = (1.0 - Vec2::new(right, down).length_squared() / 0.16).max(0.0);
        let steep = if high > 0.0 { 2.0 } else { 0.0 };
        let n = Vec3::new(steep * right, -steep * down, 1.0).normalize();
        let byte = |v: f32| (v * 255.0).round() as u8;
        grey.extend([byte(0.5 + 0.4 * high); 3]);
        grey.push(255);
        normals.extend((n * 0.5 + 0.5).to_array().map(byte));
        normals.push(255);
    }
    let map = |rgba, color_space| TextureData {
        width: SIDE,
        height: SIDE,
        rgba,
        color_space,
        mips: Mips::Generate,
    };
    [
        map(grey, ColorSpace::Srgb),
        map(normals, ColorSpace::Linear),
    ]
}

/// What wears the domes.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Domed {
    /// Ground seen from above, and slopes of 76 degrees that face -x and -z,
    /// their maps broken up by so much `anti_tiling`.
    Ground(f32),
    FacingX(f32),
    FacingZ(f32),
    /// A mesh's material.
    Mesh,
}

/// How far the sides of `what`'s domes that face up the picture (or, `aside`,
/// to its right) are the lit ones under a light from there: 1 all, -1 none.
fn lit_side(renderer: &mut og_render::Renderer, what: Domed, aside: bool) -> f32 {
    use og_render::{Background, Camera, Exposure, RenderTarget, TerrainLayer};
    let mut scene = RenderScene::new();
    let [grey, normals] = dome().map(|map| scene.add_texture(map));
    let (out, up) = match what {
        Domed::Ground(_) | Domed::Mesh => (Vec3::Y, Vec3::Z),
        Domed::FacingX(_) => (Vec3::new(-4.0, 1.0, 0.0).normalize(), Vec3::Y),
        Domed::FacingZ(_) => (Vec3::new(0.0, 1.0, -4.0).normalize(), Vec3::Y),
    };
    if let Domed::Ground(anti_tiling) | Domed::FacingX(anti_tiling) | Domed::FacingZ(anti_tiling) =
        what
    {
        let mut data = TerrainData::flat(Vec2::splat(32.0), 33, 33);
        let rise = |at: usize| match what {
            Domed::FacingX(_) => 4.0 * (at % 33) as f32 - 64.0,
            Domed::FacingZ(_) => 4.0 * (at / 33) as f32 - 64.0,
            _ => 0.0,
        };
        data.heights = (0..33 * 33).map(rise).collect();
        let handle = scene.add_terrain(data);
        scene.world.terrains.push(Terrain {
            layers: vec![TerrainLayer {
                albedo: Some(grey),
                normal: Some(normals),
                roughness: 1.0,
                tile: 1.0,
                anti_tiling,
                macro_tint: 0.0,
                macro_relief: 0.0,
                ..Default::default()
            }],
            horizon_shadows: false,
            ..Terrain::new(handle)
        });
    } else {
        let sheet = scene.add_mesh(og_render::shapes::plane(1.0, 1.0));
        let material = scene.add_standard_material(og_render::StandardMaterial {
            map: grey.slot(),
            normalMap: normals.slot(),
            ..Default::default()
        });
        scene.add_instance(sheet, material, glam::Mat4::IDENTITY);
    }
    let wide = if what == Domed::Mesh { 1.6 } else { 7.0 };
    scene.frame.camera = Camera {
        position: out * wide,
        target: Vec3::ZERO,
        up,
        exposure: Exposure::Manual { ev: 0.0 },
        ..Default::default()
    };
    scene.atmosphere.fog = None;
    scene.lighting.environment.background = Background::Color(Vec3::ZERO);
    scene.lighting.environment.intensity = 0.0;
    scene.look.post.tonemap = og_render::Tonemap::None;
    scene.look.post.bloom = None;
    scene.look.post.gi = None;
    scene.look.post.ssr = None;
    scene.look.post.ao = None;
    let right = (-out).cross(up).normalize();
    let from = if aside { right } else { right.cross(-out) };
    let mut under = |sun: Vec3| {
        let light = &mut scene.lighting.light;
        light.direction_to_light = sun.normalize();
        light.color = Vec3::ONE;
        light.intensity = 2.0;
        for _ in 0..6 {
            scene.frame.tick += 1;
            renderer
                .render_capture(&scene, &RenderTarget::Offscreen)
                .expect("render");
        }
        let image = renderer.read_offscreen().expect("capture");
        let pixels = image.pixels.as_chunks::<4>().0.iter();
        let light = pixels.map(|p| (f32::from(p[1]) / 255.0).powf(2.2) + 1e-3);
        light.collect::<Vec<_>>()
    };
    // Lit from the eye the domes show how high they are.
    let (high, low_sun) = (under(out), under(out + from));
    let (mut both, mut a, mut b) = (0.0, 0.0, 0.0);
    for y in 32..SEEN as usize - 32 {
        for x in 32..SEEN as usize - 32 {
            let at = y * SEEN as usize + x;
            let step = if aside { 1 } else { SEEN as usize };
            let falls = if aside {
                high[at - step] - high[at + step]
            } else {
                high[at + step] - high[at - step]
            };
            // (What level ground takes of a light 45 degrees up.)
            let lit = low_sun[at] / high[at] - std::f32::consts::FRAC_1_SQRT_2;
            both += lit * falls;
            a += lit * lit;
            b += falls * falls;
        }
    }
    both / (a * b).sqrt().max(1e-9)
}

/// The side in pixels of what `lit_side` reads.
const SEEN: u32 = 256;

#[test]
#[ignore = "requires GPU"]
fn a_layers_bumps_are_lit_from_the_side_a_materials_are() {
    let mut renderer = og_render::Renderer::new_blocking(&og_render::RenderDesc {
        width: SEEN,
        height: SEEN,
        ..Default::default()
    })
    .expect("renderer");
    let faces = [Domed::Ground, Domed::FacingX, Domed::FacingZ];
    let ground = faces.into_iter().flat_map(|face| [face(0.0), face(1.0)]);
    let wrong: Vec<_> = ground
        .chain([Domed::Mesh])
        .flat_map(|what| [(what, false), (what, true)])
        .map(|(what, aside)| (what, aside, lit_side(&mut renderer, what, aside)))
        .inspect(|(what, aside, lit)| println!("{what:?}, aside {aside}: {lit:.2}"))
        .filter(|(.., lit)| *lit < 0.1)
        .collect();
    assert!(wrong.is_empty(), "lit from the wrong side: {wrong:?}");
}

/// A layer's image that is not square lies on the ground in its own shape,
/// and stays where it is when the scene's origin moves by whole tiles.
#[test]
#[ignore = "requires GPU"]
fn a_layers_image_keeps_its_shape() {
    use og_render::{Background, Camera, ColorSpace, Exposure, Mips, TerrainLayer, TextureData};
    let mut renderer = og_render::Renderer::new_blocking(&og_render::RenderDesc {
        width: SEEN,
        height: SEEN,
        ..Default::default()
    })
    .expect("renderer");
    // The upper half of the image is white, the lower half black.
    let mut seen = |[width, height]: [u32; 2], origin: Vec3| {
        let mut scene = RenderScene::new();
        let image = scene.add_texture(TextureData {
            width,
            height,
            rgba: (0..width * height)
                .flat_map(|at| {
                    let v = if at / width < height / 2 { 255 } else { 0 };
                    [v, v, v, 255]
                })
                .collect(),
            color_space: ColorSpace::Srgb,
            mips: Mips::Generate,
        });
        let handle = scene.add_terrain(TerrainData::flat(Vec2::splat(32.0), 33, 33));
        scene.world.terrains.push(Terrain {
            layers: vec![TerrainLayer {
                albedo: Some(image),
                roughness: 1.0,
                tile: 4.0,
                anti_tiling: 0.0,
                macro_tint: 0.0,
                macro_relief: 0.0,
                ..Default::default()
            }],
            horizon_shadows: false,
            transform: glam::Mat4::from_translation(-origin),
            ..Terrain::new(handle)
        });
        scene.frame.origin = origin;
        // 16 m of ground up the picture, -z at its top.
        scene.frame.camera = Camera {
            position: Vec3::Y * 8.0 - origin,
            target: -origin,
            up: Vec3::NEG_Z,
            projection: og_render::Projection::Perspective {
                fov_y_degrees: 90.0,
            },
            exposure: Exposure::Manual { ev: 0.0 },
            ..Default::default()
        };
        scene.atmosphere.fog = None;
        scene.lighting.environment.background = Background::Color(Vec3::ZERO);
        scene.look.post.tonemap = og_render::Tonemap::None;
        scene.look.post.bloom = None;
        scene.look.post.gi = None;
        scene.look.post.ao = None;
        scene.lighting.light.direction_to_light = Vec3::Y;
        for _ in 0..6 {
            scene.frame.tick += 1;
            renderer
                .render_capture(&scene, &og_render::RenderTarget::Offscreen)
                .expect("render");
        }
        let picture = renderer.read_offscreen().expect("capture");
        // Whether the ground is white every metre, from z = -7.5 to 7.5.
        (0..16)
            .map(|m| {
                let row = (m * 2 + 1) * SEEN / 32;
                picture.pixels[((row * SEEN + SEEN / 2) * 4 + 1) as usize] > 60
            })
            .collect::<Vec<_>>()
    };
    // `tile` is 4 m, so the images are 4, 2 and 8 m long.
    for (shape, half) in [([64, 64], 2.0), ([128, 64], 1.0), ([64, 128], 4.0)] {
        let white = |m: i32| (f64::from(m) - 7.5).rem_euclid(2.0 * half) < half;
        let expected: Vec<bool> = (0..16).map(white).collect();
        for origin in [Vec3::ZERO, Vec3::new(4.0, 0.0, 4.0)] {
            assert_eq!(seen(shape, origin), expected, "{shape:?} from {origin}");
        }
    }
}
