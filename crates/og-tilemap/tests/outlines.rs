//! Integration tests for spatial-grid `chunk_outline` and 5-orientation `chunks_in`.

use og_core::glam::Vec2;
use og_tilemap::{
    CHUNK, Collision, Filter, Layer, MapState, Orientation, TileDef, TilemapAsset, Tileset,
    TilesetRef, cell_center, chunk_outline, chunks_in,
};
use std::collections::BTreeSet;
use std::sync::Arc;

#[test]
fn spatial_grid_chunk_outline_cancels_interior_and_cross_chunk_edges() {
    let mut ts = Tileset {
        texture: "t.png".into(),
        tile_width: 16,
        tile_height: 16,
        columns: 2,
        rows: 2,
        margin: 0,
        spacing: 0,
        filter: Filter::Nearest,
        tiles: Default::default(),
        terrains: Vec::new(),
    };
    ts.tiles.insert(
        0,
        TileDef {
            collision: Some(Collision::Full),
            ..Default::default()
        },
    );
    let ts = Arc::new(ts);
    let mut layer = Layer::new("solid", 32, 32, 0);
    layer.collision = true;
    layer.cells.fill(1);
    let asset = TilemapAsset {
        orientation: Orientation::Orthogonal,
        width: 32,
        height: 32,
        tile_width_px: 16,
        tile_height_px: 16,
        unit: 1.0,
        tilesets: vec![TilesetRef::Embedded((*ts).clone())],
        layers: vec![layer],
        objects: Vec::new(),
    };
    let s = MapState::new(&asset, &[ts]).unwrap();
    let mut total_len = 0.0f32;
    for cy in 0..2 {
        for cx in 0..2 {
            let outline = chunk_outline(&s, 0, cx, cy, 1);
            // Each corner 16x16 chunk of a solid 32x32 map owns only its two merged
            // outer map edges (2 segments of length 16 each), zero interior/shared edges.
            assert_eq!(outline.segments.len(), 2);
            for [a, b] in outline.segments {
                let pa = outline.positions[a as usize];
                let pb = outline.positions[b as usize];
                total_len += (pb - pa).length();
            }
        }
    }
    assert!((total_len - 128.0).abs() < 1e-3);
}

#[test]
fn chunks_in_covers_visible_cells_for_all_five_orientations() {
    let ts = Arc::new(Tileset {
        texture: "t.png".into(),
        tile_width: 16,
        tile_height: 16,
        columns: 2,
        rows: 2,
        margin: 0,
        spacing: 0,
        filter: Filter::Nearest,
        tiles: Default::default(),
        terrains: Vec::new(),
    });
    for orientation in [
        Orientation::Orthogonal,
        Orientation::Isometric,
        Orientation::Staggered,
        Orientation::Hexagonal { flat: false },
        Orientation::Hexagonal { flat: true },
    ] {
        let mut layer = Layer::new("ground", 40, 40, 0);
        layer.cells.fill(1);
        let asset = TilemapAsset {
            orientation,
            width: 40,
            height: 40,
            tile_width_px: 16,
            tile_height_px: 16,
            unit: 1.0,
            tilesets: vec![TilesetRef::Embedded((*ts).clone())],
            layers: vec![layer],
            objects: Vec::new(),
        };
        let s = MapState::new(&asset, std::slice::from_ref(&ts)).unwrap();
        let mid = cell_center(&asset, 20, 20);
        let view_min = mid - Vec2::splat(3.0);
        let view_max = mid + Vec2::splat(3.0);
        let returned: BTreeSet<(u32, u32)> = chunks_in(&s, 0, view_min, view_max).collect();
        let mut brute = BTreeSet::new();
        for y in 0..40 {
            for x in 0..40 {
                let c = cell_center(&asset, x, y);
                if c.x >= view_min.x && c.x <= view_max.x && c.y >= view_min.y && c.y <= view_max.y
                {
                    brute.insert((x / CHUNK, y / CHUNK));
                }
            }
        }
        assert!(
            !brute.is_empty(),
            "{orientation:?} viewport should hit cells"
        );
        for chunk in &brute {
            assert!(
                returned.contains(chunk),
                "{orientation:?}: chunks_in missed visible chunk {chunk:?} (returned {returned:?})"
            );
        }
        assert!(
            returned.len() < 9,
            "{orientation:?}: expected viewport culling (<9 chunks), got {returned:?}"
        );
    }
}
