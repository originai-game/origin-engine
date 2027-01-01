//! The 14 rivers of the example valley, replayed over their recorded beds and timed.
//!
//!   tar xf exp/river-beds/beds.tar.xz -C /tmp
//!   RIVER_BEDS=/tmp/beds cargo test --release -p og-env all_rivers -- --ignored --nocapture
//!
//! A file is one river, little-endian u32: the count of stations, eight f32 each (x, y, z, width,
//! speed, white, depth, flow or -1); then the count of questions the river asked of its bed, each
//! the point asked (x, y, z as f32 bits) and the height answered. A river that asks about a point
//! no file answers (its mesh changed) fails the test: record the beds again.
use super::River;
use og_core::glam::Vec3;

#[test]
#[ignore = "a measurement: needs RIVER_BEDS"]
#[allow(clippy::disallowed_methods)] // Only the benchmark reads the clock, never the solver.
fn all_rivers() {
    let mut rivers = Vec::new();
    let mut names: Vec<_> =
        std::fs::read_dir(std::env::var("RIVER_BEDS").expect("the unpacked beds directory"))
            .unwrap()
            .map(|e| e.unwrap().path())
            .collect();
    names.sort();
    let mut made = 0.;
    for path in names {
        let bytes = std::fs::read(&path).unwrap();
        let mut at = 0;
        let mut next = || {
            let v = u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
            at += 4;
            v
        };
        let n = next();
        let stations: Vec<super::Station> = (0..n)
            .map(|_| {
                let v: [f32; 8] = std::array::from_fn(|_| f32::from_bits(next()));
                super::Station {
                    at: Vec3::new(v[0], v[1], v[2]),
                    width: v[3],
                    speed: v[4],
                    white: v[5],
                    depth: v[6],
                    flow: (v[7] >= 0.).then_some(v[7]),
                }
            })
            .collect();
        let m = next();
        let mut told = std::collections::HashMap::new();
        for _ in 0..m {
            let k = [next(), next(), next()];
            told.insert(k, f32::from_bits(next()));
        }
        let missed = std::cell::Cell::new(0);
        let bed = |p: Vec3| {
            told.get(&[p.x.to_bits(), p.y.to_bits(), p.z.to_bits()])
                .copied()
                .unwrap_or_else(|| {
                    missed.set(missed.get() + 1);
                    p.y
                })
        };
        let t = std::time::Instant::now();
        let river = River::over_bed(&stations, Some(&bed)).unwrap();
        made += t.elapsed().as_secs_f64() * 1e3;
        assert_eq!(missed.get(), 0, "{path:?}");
        rivers.push(river);
    }
    let advance = |r: &mut River| r.advance(1. / 60.);
    let parallel = |rs: &mut [River]| og_lanes::for_each_mut(og_lanes::Site::Water, rs, 1, advance);
    for _ in 0..3600 {
        parallel(&mut rivers);
    }
    let mut original = rivers.clone();
    let mut times = [Vec::new(), Vec::new()];
    for tick in 0..3600 {
        for schedule in [tick % 2, 1 - tick % 2] {
            let t = std::time::Instant::now();
            if schedule == 0 {
                parallel(&mut rivers);
            } else {
                original.iter_mut().for_each(advance);
            }
            times[schedule].push(t.elapsed().as_secs_f64() * 1e3);
        }
        if tick % 60 == 59 {
            assert!(
                original == rivers,
                "schedules diverged at tick {}",
                tick + 3601
            );
        }
    }
    let high = rivers
        .iter()
        .flat_map(|r| &r.channels)
        .map(|c| {
            (0..c.grid.cells.len())
                .filter(|&i| c.grid.accepts_impulse(i))
                .map(|i| c.grid.cells[i].bed + c.grid.cells[i].depth)
                .fold(0., f32::max)
        })
        .fold(0., f32::max);
    eprintln!(
        "ALL {} rivers, {} cells, made in {made:.0} ms (with lookups), highest {high:.2} m over a reach's start, {} workers",
        rivers.len(),
        rivers
            .iter()
            .flat_map(|r| &r.channels)
            .map(|c| c.grid.cells.len())
            .sum::<usize>(),
        og_lanes::threads()
    );
    for (name, mut samples) in ["runtime schedule", "original schedule"]
        .into_iter()
        .zip(times)
    {
        samples.sort_by(f64::total_cmp);
        eprintln!(
            "advance only, {name}: median {:.3} ms, p95 {:.3} ms a tick",
            samples[1800], samples[3420]
        );
    }
}
