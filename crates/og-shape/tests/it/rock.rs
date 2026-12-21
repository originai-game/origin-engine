//! A corner chip must not cut through the body of the rock.

use glam::DVec3;
use og_shape::generators::{Mesh, Rock, rock};

fn volume(mesh: &Mesh) -> f64 {
    let point = |i: u32| DVec3::from(mesh.positions[i as usize].map(f64::from));
    mesh.indices
        .as_chunks::<3>()
        .0
        .iter()
        .map(|&[a, b, c]| point(a).dot(point(b).cross(point(c))) / 6.0)
        .sum()
}

#[test]
fn corner_cuts_remove_at_most_their_own_bounding_boxes() {
    for seed in [1, 37, 83] {
        let mut recipe = Rock {
            seed,
            size: DVec3::ONE,
            facets: 18,
            anisotropy: 0.27,
            dip: 0.11,
            ledges: 3,
            chips: 0,
            chip_size: 0.08,
            relief: 0.0,
            detail: 0,
            ..Rock::default()
        };
        let blank = rock(&recipe).unwrap();
        recipe.chips = 19;
        let loss = volume(&blank) - volume(&rock(&recipe).unwrap());
        let side = recipe.chip_size;
        let bound = f64::from(recipe.chips) * side * side * side;
        assert!(loss > 0.0 && loss <= bound, "seed {seed}: lost {loss} m³");
        recipe.chip_size = 0.0;
        let untouched = rock(&recipe).unwrap();
        assert_eq!(untouched.positions, blank.positions);
        assert_eq!(untouched.indices, blank.indices);
    }
}
