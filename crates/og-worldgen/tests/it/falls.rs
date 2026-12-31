//! The falls a water stage is asked for.

use og_core::glam::Vec2;
use og_worldgen::graph::NoStore;
use og_worldgen::terrain::{Fall, Recipe, RiverPoint, Source, Step, Water, Waters, is_fall};

const COLUMNS: u32 = 97;
const ROWS: u32 = 129;

/// The water of a terrain 192 by 256 m, 2 m a sample, of height `h` at metres
/// from its centre, whose rivers start 3 m wide at 20 000 m²: more than drains
/// to any place on it but a river's end.
fn water(h: impl Fn(f32, f32) -> f32, falls: &[([f32; 2], f32)]) -> Result<Waters, String> {
    let heights: Vec<f32> = (0..COLUMNS * ROWS)
        .map(|i| {
            let (c, r) = (i % COLUMNS, i / COLUMNS);
            h(2.0 * c as f32 - 96.0, 2.0 * r as f32 - 128.0)
        })
        .collect();
    let made = Recipe {
        columns: COLUMNS,
        rows: ROWS,
        size: [192.0, 256.0],
        seed: 1,
        sea: None,
        control: None,
        holes: None,
        source: Source::Heights(heights.into()),
        steps: vec![Step::Water(Water {
            source: 20_000.0,
            width: 3.0,
            falls: (falls.iter())
                .map(|&(at, width)| Fall { at, width })
                .collect(),
            ..Water::default()
        })],
    }
    .run(&mut NoStore, &mut |_, _| {})?;
    Ok(made.water.expect("a water stage"))
}

/// A valley falling towards +z, its floor along x = 0, with a ledge 20 m high
/// across it at z = 0.
fn valley(x: f32, z: f32) -> f32 {
    (if z < 0.0 { 40.0 } else { 20.0 }) - 0.04 * z + 0.08 * x.abs()
}

/// The lips of the falls 3 m high or more, from the terrain's centre.
fn lips(w: &Waters) -> Vec<(usize, RiverPoint)> {
    let run = |p: &[RiverPoint]| Vec2::new(p[1].x - p[0].x, p[1].z - p[0].z).length();
    (w.rivers.iter().enumerate())
        .flat_map(|(k, r)| r.stations.windows(2).map(move |p| (k, p)))
        .filter(|(_, p)| p[0].level - p[1].level >= 3.0)
        .filter(|(_, p)| is_fall(p[0].level - p[1].level, run(p)))
        .map(|(k, p)| {
            let at = p[0];
            (
                k,
                RiverPoint {
                    x: at.x - 96.0,
                    z: at.z - 128.0,
                    ..at
                },
            )
        })
        .collect()
}

#[test]
fn a_fall_asked_for_stands_on_its_ledge_as_wide_as_asked_on_one_river() {
    // Nothing falls unasked: too little ground drains over the ledge.
    assert!(lips(&water(valley, &[]).unwrap()).is_empty());
    for (x, width) in [(0.0, 9.0), (0.0, 3.0), (40.0, 6.0)] {
        let w = water(valley, &[([x, -2.0], width)]).unwrap();
        let [(river, lip)] = lips(&w)[..] else {
            panic!("one fall at {x}: {:?}", lips(&w));
        };
        assert!(
            Vec2::new(lip.x - x, lip.z).length() <= 2.0 * width,
            "{lip:?}"
        );
        assert!((lip.width - width).abs() <= 0.1 * width, "{lip:?}");
        // The river's width gives its water: 2/3 of 3 m by 0.5 m at 1 m/s
        // where it is 3 m wide, and as the square of it.
        let flow = (width / 3.0) * (width / 3.0);
        assert!((lip.flow - flow).abs() < 0.03 * flow, "{} {flow}", lip.flow);
        // It is one river from well above the lip to well below the foot.
        let ends = |p: Option<&RiverPoint>| p.expect("a station").z - 128.0;
        let r = &w.rivers[river].stations;
        assert!(ends(r.first()) < -38.0, "from {}", ends(r.first()));
        assert!(ends(r.last()) > 100.0, "to {}", ends(r.last()));
        assert!(r.windows(2).all(|p| p[1].level <= p[0].level));
        assert!(r.windows(2).all(|p| p[1].flow >= p[0].flow));
    }
}

#[test]
fn a_fall_without_a_ledge_names_the_nearest() {
    let e = water(valley, &[([10.0, 60.0], 5.0)])
        .map(|w| lips(&w))
        .unwrap_err();
    assert!(e.contains("falls[0] at x 10 z 60"), "{e}");
    // The ledge's lip: the last samples of the upper ground, at z = -2.
    assert!(
        e.contains("the nearest drop is 20.") && e.contains("z -2"),
        "{e}"
    );
    let e = water(|x, z| 0.08 * x.abs() - 0.04 * z, &[([0.0, 0.0], 5.0)])
        .map(|w| lips(&w))
        .unwrap_err();
    assert!(e.contains("no such drop"), "{e}");
}

#[test]
fn a_course_that_misses_the_lip_is_led_to_it_through_a_groove_no_deeper_than_the_river() {
    // The ground behind the ledge falls away from it, past a rise along it.
    let away = |rise: f32| {
        move |x: f32, z: f32| {
            let back = if z < -4.0 { 0.0 } else { rise };
            valley(x, z) + if z < 0.0 { 0.05 * z + back } else { 0.0 }
        }
    };
    let w = water(away(0.3), &[([0.0, -2.0], 8.0)]).unwrap();
    let [(_, lip)] = lips(&w)[..] else {
        panic!("one fall: {:?}", lips(&w));
    };
    assert!((lip.width - 8.0).abs() <= 0.8, "{lip:?}");
    let e = water(away(2.5), &[([0.0, -2.0], 8.0)])
        .map(|w| lips(&w))
        .unwrap_err();
    assert!(
        e.contains("groove") && e.contains("the river is 1.1 m deep"),
        "{e}"
    );
}

#[test]
fn two_falls_of_one_river_agree_on_its_water_or_say_what_each_takes() {
    let stairs = |x: f32, z: f32| valley(x, z) - if z < 60.0 { 0.0 } else { 12.0 };
    let both = |a: f32, b: f32| water(stairs, &[([0.0, 58.0], b), ([0.0, -2.0], a)]);
    let w = both(8.0, 8.2).unwrap();
    assert_eq!(lips(&w).len(), 2, "{:?}", lips(&w));
    for (above, below) in [(8.0, 5.0), (5.0, 8.0)] {
        let e = both(above, below).map(|w| lips(&w)).unwrap_err();
        assert!(e.contains("falls[1] and falls[0] are on one river"), "{e}");
        for width in [above, below] {
            let takes = format!(
                "{width} m at falls[{}] takes {:.1}",
                usize::from(width == above),
                width * width / 9.0
            );
            assert!(e.contains(&takes), "{takes}: {e}");
        }
    }
}
