//! Named theme lengths survive cooking and select layout density on both
//! sides of the automatic breakpoints, without overriding explicit classes.
use og_ui_next::{
    classes::{Classes, Env},
    pack::{Layer, Pack, Scheme, input::PackInput},
};
use rune_taffy::prelude::{Dimension, LengthPercentage, LengthPercentageAuto};
use taffy::style::CoreStyle;

#[test]
fn cooked_pack_lengths_follow_density_scheme_and_container_independently() {
    let input: PackInput = serde_json::from_str(r#"{
        "theme": {
            "space": { "gutter": { "compact": 7, "comfortable": 19, "touch": 23, "pad": 31 } },
            "size": {
                "control": { "light": { "compact": 29, "comfortable": 37, "touch": 47, "pad": 53 }, "dark": 61 },
                "hud-control": 173,
                "safe-control": 83
            }
        },
        "variants": {
            "Test.frame": "@Test.spacing @Test.control",
            "Test.spacing": "gap-gutter pb-safe-gutter",
            "Test.control": "min-h-control w-hud-control max-w-safe-control",
            "Test.narrow": "gap-1",
            "Test.cycle": "@Test.cycle"
        }
    }"#).unwrap();
    let layer = Layer::from_input(input, Clone::clone).unwrap();
    let layer = Layer::from_bytes(&layer.to_bytes().unwrap()).unwrap();
    let pack = Pack::new(&[layer]);
    let (mut classes, ignored) = Classes::new(Some(&pack.theme_json(Scheme::Light))).unwrap();
    assert!(ignored.is_empty(), "{ignored:?}");
    classes.set_variants(pack.variants().clone());
    assert_eq!(
        classes.unknown("compact:p-2 narrow:flex-col"),
        ["compact:p-2", "narrow:flex-col"]
    );
    assert_eq!(classes.unknown("@Test.cycle"), ["@Test.cycle"]);
    // Offsets, including transforms, take named space steps.
    assert!(
        classes
            .unknown("top-gutter -translate-y-gutter translate-x-gutter")
            .is_empty()
    );
    let class = "@Test.frame @sm:@Test.narrow";
    assert!(classes.unknown(class).is_empty());
    let resolve = |classes: &mut Classes, window, touch, data| {
        classes.record_data(
            class,
            "",
            &Env {
                window,
                touch,
                ..Default::default()
            },
            data,
        )
    };
    for (window, touch, data, gap, height) in [
        ([599.0, 720.0], false, "", 7.0, 29.0),
        ([600.0, 500.0], false, "", 19.0, 37.0),
        ([900.0, 499.0], false, "", 7.0, 29.0),
        ([900.0, 720.0], true, "", 23.0, 47.0),
        ([390.0, 844.0], true, "density-pad", 31.0, 53.0),
        ([900.0, 720.0], true, "density-compact", 7.0, 29.0),
    ] {
        let record = resolve(&mut classes, window, touch, data);
        assert_eq!(record.layout.gap().width, LengthPercentage::length(gap));
        assert_eq!(
            record.layout.padding().bottom,
            LengthPercentage::length(gap)
        );
        assert_eq!(
            record.layout.min_size().height,
            LengthPercentageAuto::length(height)
        );
        assert_eq!(record.layout.size().width, Dimension::length(173.0));
        assert_eq!(
            record.layout.max_size().width,
            LengthPercentageAuto::length(83.0)
        );
        assert_ne!(record.safe[0][1] & 4, 0);
    }
    let record = resolve(&mut classes, [900.0, 720.0], false, "density-pad /#400");
    assert_eq!(record.layout.gap().width, LengthPercentage::length(4.0));
    assert_eq!(
        record.layout.padding().bottom,
        LengthPercentage::length(31.0)
    );
    let record = classes.record(
        "p-gutter p-2 -mt-gutter",
        &Env {
            window: [900.0, 720.0],
            ..Default::default()
        },
    );
    assert_eq!(record.layout.padding().top, LengthPercentage::length(8.0));
    assert_eq!(
        record.layout.margin().top,
        LengthPercentageAuto::length(-19.0)
    );
    let (mut dark, ignored) = Classes::new(Some(&pack.theme_json(Scheme::Dark))).unwrap();
    assert!(ignored.is_empty());
    let record = dark.record("min-h-control", &Env::default());
    assert_eq!(
        record.layout.min_size().height,
        LengthPercentageAuto::length(61.0)
    );
}
