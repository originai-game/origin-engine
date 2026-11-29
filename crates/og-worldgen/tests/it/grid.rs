//! The 2D generators' contracts: chunks meet at their borders (caves by
//! cell index, chunked WFC by fixed neighbours), and a room graph's edges
//! are the level's only ways between rooms.

use og_core::procgen::{Wfc, WfcTile, wfc};
use og_worldgen::graph::{Graph, Layer, MemoryStore};
use og_worldgen::grid::{self, Caves, RoomEdge, RoomGraph, RoomPrefab};
use og_worldgen::{Lattice, Region};

#[test]
fn cave_chunks_and_wfc_chunks_meet_at_their_borders() {
    let desc = Caves {
        seed: 3,
        fill: 0.46,
        steps: 6,
        birth: 5,
        survive: 4,
    };
    let whole = grid::caves(
        Region {
            start: [-50, 70],
            size: [96, 64],
            halo: 0,
        },
        &desc,
    );
    for (cx, cy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
        let chunk = grid::caves(
            Region {
                start: [-50 + 48 * cx, 70 + 32 * cy],
                size: [48, 32],
                halo: 0,
            },
            &desc,
        );
        for r in 0..32 {
            for c in 0..48 {
                let (gc, gr) = (48 * cx as usize + c, 32 * cy as usize + r);
                assert_eq!(
                    chunk.at(c, r),
                    whole.at(gc, gr),
                    "chunk {cx},{cy} cell {c},{r}"
                );
            }
        }
    }
    assert!(whole.data.contains(&0) && whole.data.contains(&1));

    // As a graph stage, a tile with a halo is the same cells.
    let mut g = Graph::new();
    let node = g.add(desc, &[]).unwrap();
    let port = g.port(node, "cells").unwrap();
    let tile = Region {
        start: [-2, 80],
        size: [40, 32],
        halo: 3,
    };
    let lattice = Lattice {
        spacing: [1.0, 1.0],
    };
    let out = g
        .eval(&lattice, tile, 0, &[port], &mut MemoryStore::default())
        .unwrap();
    let Layer::U8(cells) = &out.layers[0] else {
        panic!("caves write u8 cells")
    };
    for r in 0..cells.region.rows() {
        for c in 0..cells.region.columns() {
            let [x, y] = tile.index(c, r);
            assert_eq!(
                cells.at(c, r),
                whole.at((x + 50) as usize, (y - 70) as usize)
            );
        }
    }

    // Roads that must continue across every edge: in chunks, every pair of
    // neighbouring cells, inside a chunk or across its border, fits.
    let tiles = vec![
        WfcTile {
            weight: 3.0,
            sockets: [0, 0, 0, 0],
            rotations: false,
        },
        WfcTile {
            weight: 1.0,
            sockets: [1, 0, 1, 0],
            rotations: true,
        },
        WfcTile {
            weight: 1.0,
            sockets: [1, 1, 0, 0],
            rotations: true,
        },
        WfcTile {
            weight: 0.3,
            sockets: [1, 1, 1, 0],
            rotations: true,
        },
    ];
    let (w, h) = (75usize, 50usize);
    let out = wfc(&Wfc {
        seed: 5,
        width: w as u32,
        height: h as u32,
        tiles: tiles.clone(),
        fixed: vec![],
        allowed: vec![],
        wrap: false,
        attempts: 10,
        chunk: 16,
    })
    .expect("chunked roads");
    let socket = |i: usize, side: usize| {
        let s = tiles[out.tiles[i] as usize].sockets;
        s[(side + 4 - out.rotations[i] as usize) % 4]
    };
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            if x + 1 < w {
                assert_eq!(
                    socket(i, 1),
                    socket(i + 1, 3),
                    "cells ({x},{y}) and the next"
                );
            }
            if y + 1 < h {
                assert_eq!(socket(i, 2), socket(i + w, 0), "cells ({x},{y}) and below");
            }
        }
    }
}

#[test]
fn a_room_graph_connects_rooms_only_through_its_edges() {
    let room = |w: u32, h: u32| RoomPrefab {
        width: w,
        height: h,
        cells: vec![1; (w * h) as usize],
        weight: 1.0,
    };
    let edges = [(0, 1, 0), (1, 2, 1), (0, 3, 0), (3, 4, 2), (2, 4, 0)];
    let desc = RoomGraph {
        seed: 12,
        width: 60,
        height: 44,
        prefabs: vec![room(5, 4), room(6, 6)],
        nodes: vec![vec![]; 5],
        edges: edges
            .iter()
            .map(|&(a, b, lock)| RoomEdge { a, b, lock })
            .collect(),
        keys: vec![(1, 3), (2, 1)],
        start: 0,
        gap: [2, 5],
        padding: 1,
        attempts: 10,
    };
    let out = grid::room_graph(&desc).expect("a layout");
    assert_eq!(out.order, [0, 1, 3, 2, 4]);
    assert!(out.solvable);
    assert_eq!(out.doors.len(), 2);

    // Flood from each room over floor without crossing doors: it reaches
    // exactly the rooms its open edges join.
    let w = desc.width as usize;
    let room_at = |g: usize| {
        out.rooms.iter().position(|r| {
            let (x, y) = ((g % w) as u32, (g / w) as u32);
            x >= r.x && x < r.x + r.width && y >= r.y && y < r.y + r.height && out.cells[g] == 1
        })
    };
    for (start, r) in out.rooms.iter().enumerate() {
        let mut seen = vec![false; out.cells.len()];
        let first = r.y as usize * w + r.x as usize;
        let mut stack = vec![first];
        seen[first] = true;
        let mut reached = vec![false; out.rooms.len()];
        while let Some(g) = stack.pop() {
            if let Some(k) = room_at(g) {
                reached[k] = true;
            }
            for nb in [g.wrapping_sub(w), g + 1, g + w, g.wrapping_sub(1)] {
                if nb < out.cells.len()
                    && !seen[nb]
                    && (nb % w).abs_diff(g % w) <= 1
                    && matches!(out.cells[nb], 1 | 2)
                {
                    seen[nb] = true;
                    stack.push(nb);
                }
            }
        }
        let mut expect = vec![false; out.rooms.len()];
        expect[start] = true;
        let mut grew = true;
        while grew {
            grew = false;
            for &(a, b, lock) in &edges {
                let (a, b) = (a as usize, b as usize);
                if lock == 0 && expect[a] != expect[b] {
                    expect[a] = true;
                    expect[b] = true;
                    grew = true;
                }
            }
        }
        assert_eq!(reached, expect, "from room {start}");
    }
}
