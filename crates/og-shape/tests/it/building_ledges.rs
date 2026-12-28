//! What a building's ledges shed down its walls, in the walls' vertex alpha.

use glam::{DVec2, Vec3};
use og_shape::generators::building::{
    Building, Dressing, FacadePart, FacadeUse, Fill, Foundation, Level, Opening, Roof, RoofKind,
    Sides, Size, Steps, Storey, Trim, build,
};

/// Water runs down from a sill, most from its ends, and from the eaves, not
/// from a gable's verge; the wall is whole however it is cut for it.
#[test]
fn walls_carry_what_their_ledges_shed() {
    let sill = Trim {
        height: 0.1,
        projection: 0.1,
        overhang: 0.1,
    };
    let fill = |opening| FacadePart {
        size: Size::Fill,
        length: 1.0,
        opening,
    };
    let house = Building {
        // The front along z = 0, longer than the sides: gables at x = 0, 12.
        footprint: [[0.0, 0.0], [12.0, 0.0], [12.0, 6.0], [0.0, 6.0]]
            .map(DVec2::from_array)
            .to_vec(),
        plot: vec![],
        seed: 1,
        ground: None,
        foundation: Foundation {
            level: Level::Fixed,
            height: 0.0,
            plinth: 0.0,
            depth: 0.5,
        },
        storeys: vec![Storey {
            height: 5.0,
            inset: 0.0,
            slab: 0.0,
        }],
        wall: 0.3,
        stonework: None,
        openings: vec![Opening {
            width: 1.0,
            height: 1.0,
            sill: 2.0,
            rise: 0.0,
            kind: 0,
            depth: 0.1,
            dressing: Some(Dressing {
                frame: 0.05,
                frame_depth: 0.05,
                inset: 0.1,
                fill: Fill::Glass,
                bars: [0, 0],
                bar: 0.0,
                sill: Some(sill),
                lintel: None,
                canopy: None,
            }),
        }],
        facades: vec![vec![fill(Some(0))]],
        uses: vec![FacadeUse {
            facade: 0,
            from: 0,
            to: 0,
            sides: Sides::Front,
        }],
        roof: Roof {
            kind: RoofKind::Gable,
            angle: 40.0,
            upper: 0.0,
            rise: 0.0,
            overhang: 0.0,
            thickness: 0.2,
            parapet: 0.0,
            coping: 0.0,
        },
        interior: None,
        steps: Steps {
            riser: 0.0,
            tread: 0.0,
            margin: 0.0,
        },
        corner: None,
        courses: vec![],
        quoins: None,
    };
    let built = build(&house).unwrap();
    let wall = &built.parts.iter().find(|(l, _)| l == "wall").unwrap().1;
    // How much runs at a point of a wall, by the triangle it lies in.
    let runs = |at: [f32; 3]| {
        let at = Vec3::from(at);
        let mut found = None;
        for t in wall.indices.as_chunks::<3>().0 {
            let [a, b, c] = [0, 1, 2].map(|k| Vec3::from(wall.positions[t[k] as usize]));
            let n = (b - a).cross(c - a);
            let share = |p: Vec3, q: Vec3| (p - at).cross(q - at).dot(n) / n.length_squared();
            let w = [share(b, c), share(c, a), share(a, b)];
            if (at - a).dot(n.normalize()).abs() < 1e-3 && w.iter().all(|w| *w > -1e-4) {
                found = Some(
                    (0..3)
                        .map(|k| w[k] * (1.0 - wall.colors[t[k] as usize][3]))
                        .sum::<f32>(),
                );
            }
        }
        found.expect("a point on a wall")
    };
    // The sill reaches 0.1 m past a window from 5.5 to 6.5 m, its underside
    // 1.9 m up.
    let [end, middle, beside, low] =
        [[5.45, 1.85], [6.0, 1.85], [5.2, 1.85], [5.45, 0.3]].map(|[x, y]| runs([x, y, 0.0]));
    assert!(
        end > 0.45 && end > 1.5 * middle && middle > 0.1,
        "{end} {middle}"
    );
    assert!(beside == 0.0 && low < 0.2 * end, "{beside} {low}");
    assert!(runs([2.0, 4.7, 0.0]) > 0.2 && runs([2.0, 4.7, 6.0]) > 0.2);
    assert_eq!(runs([0.0, 4.7, 3.0]), 0.0);
    let area = |positions: &[[f32; 3]], indices: &[u32]| {
        (indices.as_chunks::<3>().0.iter())
            .map(|t| [0, 1, 2].map(|k| Vec3::from(positions[t[k] as usize])))
            .map(|[a, b, c]| (b - a).cross(c - a).length() / 2.0)
            .sum::<f32>()
    };
    assert!((area(&wall.positions, &wall.indices) - (36.0 * 5.0 - 1.0)).abs() < 1e-2);
}
