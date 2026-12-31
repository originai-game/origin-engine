use super::{Config, Frames, bake, outputs};

const ID: &str = "base/textures/fire";

fn config() -> Config {
    Config {
        mode: "fire".into(),
        size: 8,
        frames: 3,
        directions: None,
        draught: None,
        sheet_only: None,
        columns: 2,
        grid: 8,
        steps: 2,
        dt: 0.025,
        pressure: 3,
        seed: 17,
        frequency: 2.5,
        range: 1.5,
        turbulence: 0.2,
        source: [0.5, 0.3, 0.5],
        detail: 0.25,
        vorticity: 0.4,
        radius: 0.25,
        inject: 0.2,
        density: 8.0,
        heat: 5.0,
        buoyancy: 0.3,
        expansion: 0.4,
        decay: 0.6,
        cooling: 0.9,
        absorption: 1.5,
        color: [0.8, 0.85, 0.9],
        emission: [1.0, 0.5, 0.1],
        light: [-1.0, 2.0, 3.0],
        ambient: 0.3,
        direct: 0.7,
    }
}

#[test]
fn planar_impulse_has_synchronised_views_and_cools_independently() {
    let mut c = Config {
        mode: "fluid2d".into(),
        frames: 6,
        directions: Some(2),
        source: [0.25, 0.5, 0.5],
        inject: 0.,
        heat: 0.8,
        cooling: 12.,
        detail: 0.,
        turbulence: 0.,
        buoyancy: 0.,
        expansion: 0.,
        decay: 0.,
        ..config()
    };
    let root = tempfile::tempdir().unwrap();
    let frames = Frames::prepare(root.path(), ID, c.clone()).unwrap();
    let first = frames.image(Some(0), false);
    let back = frames.image(Some(3), false);
    let at = (3 * 8 + 1) * 4;
    assert!(first.rgba[at + 3] > 0);
    assert_eq!(back.rgba[at + 3], 0);
    assert_eq!(back.rgba[(3 * 8 + 6) * 4 + 3], first.rgba[at + 3]);
    assert_eq!(frames.image(Some(2), true).rgba[at + 3], first.rgba[at + 3]);
    assert!(frames.image(Some(2), true).rgba[at] < frames.image(Some(0), true).rgba[at]);
    c.sheet_only = Some(true);
    assert_eq!(
        outputs(&c).collect::<Vec<_>>(),
        [(String::new(), None, false, false)]
    );
    c.directions = Some(4);
    assert!(bake::validate(&c).is_err());
}

#[test]
fn a_draught_draws_the_flames_up_into_a_narrower_fire() {
    let last = |draught: Option<f32>| {
        let c = Config {
            mode: "fluid2d".into(),
            size: 32,
            grid: 32,
            frames: 30,
            source: [0.5, 0.15, 0.5],
            inject: 9.,
            heat: 40.,
            detail: 0.,
            turbulence: 0.,
            expansion: 0.,
            cooling: 6.,
            decay: 4.,
            draught,
            ..config()
        };
        let root = tempfile::tempdir().unwrap();
        let frames = Frames::prepare(root.path(), ID, c).unwrap();
        frames.image(Some(29), true).rgba.clone()
    };
    let (still, drawn) = (last(None), last(Some(2.5)));
    assert_eq!(still, last(Some(0.)));
    // The fire's light in the upper half, and how far it lies from the axis.
    let glow = |rgba: &[u8]| {
        let px = rgba.as_chunks::<4>().0.iter().enumerate();
        px.fold((0., 0.), |(up, wide), (i, p)| {
            let lit = f32::from(p[0]) * f32::from(p[3]);
            let off = ((i % 32) as f32 - 15.5).abs();
            (up + if i < 512 { lit } else { 0. }, wide + lit * off)
        })
    };
    let all = |rgba: &[u8]| -> f32 {
        let px = rgba.as_chunks::<4>().0;
        px.iter().map(|p| f32::from(p[0]) * f32::from(p[3])).sum()
    };
    assert!(
        glow(&drawn).0 > 1.5 * glow(&still).0,
        "it reaches no higher"
    );
    assert!(
        glow(&drawn).1 / all(&drawn) < glow(&still).1 / all(&still),
        "it is no narrower"
    );
    let top = drawn[..32 * 4].as_chunks::<4>().0;
    assert!(
        top.iter().all(|p| p[0] == 0 || p[3] == 0),
        "the edge cuts it"
    );
    assert!(
        super::bake::validate(&Config {
            draught: Some(1.),
            ..config()
        })
        .is_err()
    );
}

#[test]
fn bake_supplies_both_atlases_and_layers() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join(bake::path(ID));
    let pixels: Vec<_> = (0..192u8).flat_map(|i| [i, 1, 2, i, 3, 4, i, i]).collect();
    for mode in ["smoke", "fire", "explosion"] {
        let c = Config {
            mode: mode.into(),
            ..config()
        };
        let digest = bake::digest(&c, &pixels);
        assert_eq!(
            digest,
            bake::digest(
                &Config {
                    sheet_only: Some(true),
                    ..c.clone()
                },
                &pixels
            )
        );
        let mut bytes = pixels.clone();
        bytes.extend_from_slice(digest.as_bytes());
        og_author::cache::atomic_write(&path, &bytes).unwrap();
        let frames = Frames::prepare(root.path(), ID, c).unwrap();
        assert_eq!(frames.baked, Some(digest));
        assert!(frames.data.get().is_some());
        let ids: Vec<_> = outputs(&frames.config).map(|o| o.0).collect();
        assert_eq!(
            ids,
            [
                "",
                "array",
                "array#layer0",
                "array#layer1",
                "array#layer2",
                "emission",
                "emission#array",
                "emission#array#layer0",
                "emission#array#layer1",
                "emission#array#layer2"
            ]
        );
        for emission in [false, true] {
            let sheet = frames.image(None, emission);
            assert_eq!((sheet.width, sheet.height), (16, 16));
            for f in 0..3 {
                let layer = frames.image(Some(f), emission);
                for (n, rgba) in layer.rgba.as_chunks::<4>().0.iter().enumerate() {
                    let at = (f as usize * 64 + n) * 8 + usize::from(emission) * 4;
                    assert_eq!(rgba, &pixels[at..at + 4]);
                    let x = f as usize % 2 * 8 + n % 8;
                    let y = f as usize / 2 * 8 + n / 8;
                    let dst = (y * 16 + x) * 4;
                    assert_eq!(rgba, &sheet.rgba[dst..dst + 4]);
                }
            }
            for row in sheet.rgba.as_chunks::<64>().0.iter().skip(8) {
                assert_eq!(&row[32..], &[0; 32]);
            }
        }
    }
}

#[test]
fn missing_stale_and_damaged_bakes_are_rejected() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join(bake::path(ID));
    let c = config();
    let error = Frames::prepare(root.path(), ID, c.clone()).err().unwrap();
    assert!(error.contains(&bake::path(ID)));
    let mut bytes = vec![0; 8 * 8 * 3 * 8];
    let digest = bake::digest(&c, &bytes);
    bytes.extend_from_slice(digest.as_bytes());
    og_author::cache::atomic_write(&path, &bytes).unwrap();
    let mut edited = c.clone();
    edited.seed += 1;
    assert!(Frames::prepare(root.path(), ID, edited).is_err());
    bytes[0] ^= 1;
    std::fs::write(&path, &bytes).unwrap();
    assert!(Frames::prepare(root.path(), ID, c.clone()).is_err());
    bytes.pop();
    std::fs::write(&path, &bytes).unwrap();
    assert!(Frames::prepare(root.path(), ID, c).is_err());
}
