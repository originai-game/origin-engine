//! What a skin relies on: openings are clear to their edge, a carving is
//! not, a mirrored solid is laid at both ends, and a wrong part says why.
use super::render::render;
use og_author::source_schemas::procedural::UiPartInput;
use serde_json::{Value, json};

fn draw(solids: Value) -> Result<crate::cook::DecodedImage, String> {
    let input = json!({ "size": [64, 32], "solids": solids });
    render(&UiPartInput::schema().decode(input).unwrap())
}

fn plate() -> Value {
    json!({ "shape": { "kind": "box", "rect": [4, 4, 60, 28] }, "height": 4,
        "material": { "kind": "metal", "color": "#808080", "wear": 0 } })
}

#[test]
fn a_cut_as_deep_as_the_solid_opens_it_and_a_shallow_one_carves_it() {
    let alpha = |depth: f32| {
        let cut = json!({ "shape": { "kind": "box", "rect": [20, 10, 30, 22] }, "cut": depth });
        let image = draw(json!([plate(), cut])).unwrap();
        move |x: usize, y: usize| image.rgba[(y * 64 + x) * 4 + 3]
    };
    let open = alpha(4.0);
    // Clear on the opening's own pixels, solid on the first past them.
    assert_eq!([open(20, 16), open(29, 16)], [0, 0]);
    assert_eq!([open(19, 16), open(30, 16)], [255, 255]);
    assert_eq!([open(3, 16), open(4, 16)], [0, 255]);
    let carved = alpha(3.0);
    assert_eq!([carved(20, 16), carved(25, 16)], [255, 255]);
}

#[test]
fn a_mirrored_solid_lies_at_both_ends() {
    let image = draw(
        json!([{ "shape": { "kind": "disc", "at": [10, 16], "radius": 5 }, "mirror": "x",
        "material": { "kind": "enamel", "color": "#ff0000" } }]),
    )
    .unwrap();
    let alpha = |x: usize| image.rgba[(16 * 64 + x) * 4 + 3];
    assert_eq!([alpha(10), alpha(32), alpha(53)], [255, 0, 255]);
}

#[test]
fn a_wrong_part_names_its_solid_and_why() {
    let fails = |solids: Value, solid: &str, why: &str| {
        let Err(e) = draw(solids) else {
            panic!("{solid} was drawn: {why}")
        };
        assert!(e.starts_with(solid) && e.contains(why), "{e}");
    };
    let with = |key: &str, value: Value| {
        let mut p = plate();
        p[key] = value;
        p
    };
    fails(
        json!([plate(), with("cut", json!(3))]),
        "solid 1",
        "takes no `material`",
    );
    let cut = |key: &str, value: Value| {
        let mut c = json!({ "shape": { "kind": "disc", "at": [20, 16], "radius": 4 }, "cut": 3 });
        c[key] = value;
        json!([plate(), c])
    };
    fails(
        cut("grooves", json!([{ "inset": 1, "width": 1 }])),
        "solid 1",
        "`grooves`",
    );
    fails(
        cut("glow", json!({ "color": "#ff0000", "strength": 1 })),
        "solid 1",
        "`glow`",
    );
    fails(
        json!([with("grooves", json!([{ "inset": 12, "width": 4 }]))]),
        "solid 0",
        "groove 0",
    );
    fails(
        json!([with(
            "shape",
            json!({ "kind": "disc", "at": [90, 16], "radius": 4 })
        )]),
        "solid 0",
        "outside the picture",
    );
    fails(
        json!([with(
            "shape",
            json!({ "kind": "box", "rect": [4, 4, 60, 28], "corner": { "kind": "cut", "size": 13 } })
        )]),
        "solid 0",
        "corners",
    );
}
