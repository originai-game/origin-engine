//! Edits are deterministic and a snapshot restores them.

use crate::support;
use og_tilemap::MapState;
use support::*;

fn edits(s: &mut MapState) {
    for i in 0..200u32 {
        let (x, y) = ((i * 37) % 20, (i * 11) % 15);
        if i % 3 == 0 {
            s.set(1, x, y, (i % 2) as i32).unwrap();
        } else {
            s.set(0, x, y, (i % 40) as i32 - 1).unwrap();
        }
    }
}

#[test]
fn equal_edits_give_equal_states_and_bytes_and_decode_restores_them() {
    let a = map(20, 15);
    let (mut s1, mut s2) = (state(&a, "filled"), state(&a, "filled"));
    edits(&mut s1);
    edits(&mut s2);
    let (mut b1, mut b2) = (Vec::new(), Vec::new());
    s1.encode(&mut b1);
    s2.encode(&mut b2);
    assert_eq!(b1, b2);
    let back = MapState::decode(&a, &[tileset("filled")], &b1).unwrap();
    assert_eq!(back, s1);
    for l in 0..2 {
        for y in 0..15 {
            for x in 0..20 {
                assert_eq!(back.tile(l, x, y), s1.tile(l, x, y), "layer {l} ({x}, {y})");
                assert_eq!(back.get(l, x, y), s1.get(l, x, y));
            }
        }
    }
    assert_ne!(back, state(&a, "filled"), "the edits are in the snapshot");
    let e = MapState::decode(&map(19, 15), &[tileset("filled")], &b1).unwrap_err();
    assert!(e.to_string().contains("another size"), "{e}");
}

#[test]
fn collision_unions_keep_slopes_and_remove_chunk_seams() {
    let mut a = map(36, 2);
    a.layers[0].collision = true;
    let mut s = state(&a, "filled");
    // Two adjacent full tiles spanning a chunk boundary.
    s.set(0, 31, 0, 60).unwrap();
    s.set(0, 32, 0, 60).unwrap();
    let lines: Vec<_> = (0..3)
        .flat_map(|cx| {
            let o = og_tilemap::chunk_outline(&s, 0, cx, 0, 1);
            o.segments
                .iter()
                .map(|&[a, b]| (o.positions[a as usize], o.positions[b as usize]))
                .collect::<Vec<_>>()
        })
        .collect();
    assert!(
        !lines.iter().any(|(a, b)| a.x == 32.0 && b.x == 32.0),
        "no internal chunk wall: {lines:?}"
    );
    let perimeter: f32 = lines.iter().map(|(a, b)| a.distance(*b)).sum();
    assert!((perimeter - 6.0).abs() < 1e-5);
    // An authored triangle remains a slope, not the tile's AABB.
    let mut ts = (*tileset("filled")).clone();
    ts.tiles.get_mut(&62).unwrap().collision = None;
    ts.tiles.get_mut(&62).unwrap().polygons = vec![vec![[0.0, 16.0], [16.0, 16.0], [16.0, 0.0]]];
    let mut bytes = Vec::new();
    ts.encode(&mut bytes);
    let ts = std::sync::Arc::new(og_tilemap::Tileset::decode(&bytes).unwrap());
    let mut slope = MapState::new(&a, &[ts]).unwrap();
    slope.set(0, 2, 0, 62).unwrap();
    let o = og_tilemap::chunk_outline(&slope, 0, 0, 0, 1);
    assert!(o.segments.iter().any(|&[a, b]| {
        let d = o.positions[a as usize] - o.positions[b as usize];
        d.x != 0.0 && d.y != 0.0
    }));
}

#[test]
fn isometric_hex_cell_polygons_flips_and_cell_blocked() {
    use glam::Vec2;
    use og_tilemap::{
        Collision, FLIP_X, FLIP_Y, Orientation, TileDef, Tileset, TilesetRef, cell_blocked,
        cell_center, cell_polygons, chunk_cell_polygons, polygon_outline,
    };
    use std::sync::Arc;

    // 1. Isometric + Hexagonal full cells + custom d.polygons
    for orientation in [
        Orientation::Isometric,
        Orientation::Hexagonal { flat: false },
        Orientation::Hexagonal { flat: true },
    ] {
        let mut ts = (*tileset("filled")).clone();
        // Custom right-triangle polygon on tile 63
        ts.tiles.insert(
            63,
            TileDef {
                collision: None,
                polygons: vec![vec![[0.0, 0.0], [16.0, 0.0], [0.0, 8.0]]],
                ..Default::default()
            },
        );
        let ts = Arc::new(ts);
        let mut a = map(4, 4);
        a.layers.truncate(1);
        a.orientation = orientation;
        a.tile_width_px = 32;
        a.tile_height_px = 16;
        a.layers[0].collision = true;
        a.layers[0].cell_colliders = true;
        let mut s = MapState::new(&a, &[ts]).unwrap();
        s.set(0, 1, 1, 60).unwrap(); // Full cell
        s.set(0, 2, 1, 63).unwrap(); // Custom polygon cell

        let full_polys = cell_polygons(&s, 0, 1, 1);
        assert_eq!(full_polys.len(), 1);
        let expected_verts = match orientation {
            Orientation::Isometric => 4,
            Orientation::Hexagonal { .. } => 6,
            _ => unreachable!(),
        };
        assert_eq!(full_polys[0].len(), expected_verts);
        let c = cell_center(&a, 1, 1);
        let centroid: Vec2 =
            full_polys[0].iter().copied().sum::<Vec2>() / full_polys[0].len() as f32;
        assert!((centroid - c).length() < 1e-4);

        let custom_polys = cell_polygons(&s, 0, 2, 1);
        assert_eq!(custom_polys.len(), 1);
        assert_eq!(custom_polys[0].len(), 3);

        let owned = chunk_cell_polygons(&s, 0, 0, 0);
        assert_eq!(owned.len(), 2);
        assert_eq!((owned[0].0, owned[0].1), (1, 1));
        assert_eq!((owned[1].0, owned[1].1), (2, 1));

        // polygon_outline produces closed single-cell boundary for custom polygon
        let outline = polygon_outline(
            &custom_polys
                .iter()
                .cloned()
                .map(|p| (true, p))
                .collect::<Vec<_>>(),
            1e-5,
            1,
            u32::MAX,
        );
        assert_eq!(outline.segments.len(), 3);

        // cell_blocked agrees for full, custom polygon, and empty neighbour
        assert!(cell_blocked(&s, 0, 1, 1));
        assert!(cell_blocked(&s, 0, 2, 1));
        assert!(!cell_blocked(&s, 0, 0, 1));
        assert!(!cell_blocked(&s, 0, 1, 0));
    }

    // 2. FLIP_X / FLIP_Y mirror custom polygon and Collision::Rect consistently
    let mut ts = Tileset {
        texture: "t.png".into(),
        tile_width: 16,
        tile_height: 16,
        columns: 4,
        rows: 4,
        margin: 0,
        spacing: 0,
        filter: og_tilemap::Filter::Nearest,
        tiles: Default::default(),
        terrains: Vec::new(),
    };
    ts.tiles.insert(
        0,
        TileDef {
            collision: None,
            polygons: vec![vec![[0.0, 0.0], [16.0, 0.0], [0.0, 8.0]]],
            ..Default::default()
        },
    );
    ts.tiles.insert(
        1,
        TileDef {
            collision: Some(Collision::Rect {
                x: 0.0,
                y: 0.0,
                w: 4.0,
                h: 4.0,
            }),
            ..Default::default()
        },
    );
    let ts = Arc::new(ts);
    let mut a = map(4, 2);
    a.tilesets = vec![TilesetRef::Embedded((*ts).clone())];
    a.layers.truncate(1);
    a.layers[0].collision = true;
    a.layers[0].cells[0] = 1;
    a.layers[0].cells[1] = 1 | FLIP_X;
    a.layers[0].cells[2] = 2 | FLIP_X | FLIP_Y;
    let s = MapState::new(&a, &[ts]).unwrap();

    let p0 = &cell_polygons(&s, 0, 0, 0)[0];
    let p1 = &cell_polygons(&s, 0, 1, 0)[0];
    assert!((p0[0] - Vec2::new(0.0, 0.0)).length() < 1e-5);
    assert!((p1[0] - Vec2::new(2.0, 0.0)).length() < 1e-5);
    assert!((p1[2] - Vec2::new(2.0, -0.5)).length() < 1e-5);

    let r_flipped = &cell_polygons(&s, 0, 2, 0)[0];
    let min_x = r_flipped.iter().map(|v| v.x).fold(f32::INFINITY, f32::min);
    let max_y = r_flipped
        .iter()
        .map(|v| v.y)
        .fold(f32::NEG_INFINITY, f32::max);
    // Top-left 4×4 mirrored in X & Y moves to bottom-right of cell (2,0): x in [2.75, 3.0], y in [-1.0, -0.75]
    assert!((min_x - 2.75).abs() < 1e-5);
    assert!((max_y - (-0.75)).abs() < 1e-5);

    assert!(cell_blocked(&s, 0, 0, 0));
    assert!(cell_blocked(&s, 0, 1, 0));
    assert!(cell_blocked(&s, 0, 2, 0));
    assert!(!cell_blocked(&s, 0, 3, 0));
}
