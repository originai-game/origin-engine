use super::*;

#[test]
fn material_destinations_cannot_escape_or_overwrite_inputs() {
    use crate::cook::source_schemas::world::materials::MaterialsInput;
    let library = serde_json::json!({"materials":[
        {"name":"brick","labels":["wall"],"tile":[2,1],"brief":"London stock brick, soot-darkened, lime mortar","relief":0.02,"surface":{"map":"textures/brick.png","normalMap":"textures/brick-n.png"}},
        {"name":"shopfront","labels":["shopfront"],"tile":[4,4],"facade":true,"brief":"a Victorian shopfront bay","surface":{"map":"textures/shop.png"}},
        {"name":"glass","labels":["glass"],"surface":{"color":[0.02,0.03,0.04]}}
    ]});
    for path in [
        "../brick.png",
        "/brick.png",
        "textures/../brick.png",
        "textures/./brick.png",
        "textures//brick.png",
        "C:\\brick.png",
    ] {
        let mut value = library.clone();
        value["materials"][0]["surface"]["map"] = path.into();
        assert!(
            requests(MaterialsInput::schema().decode(value).unwrap()).is_err(),
            "{path}"
        );
    }
    let mut value = library;
    value["materials"][0]["surface"]["normalMap"] = "textures/brick.source.png".into();
    assert!(
        requests(MaterialsInput::schema().decode(value).unwrap())
            .unwrap_err()
            .contains("used twice")
    );
}

/// A bare wall comes as aged plaster; what its author writes stands, and one
/// with a map of its own, or no wall at all, is left as written.
#[test]
fn a_wall_that_names_only_its_colour_is_plaster() {
    use crate::cook::source_schemas::world::materials::MaterialsInput;
    let made = |fields: serde_json::Value| {
        let mut one = serde_json::json!({"name":"one","labels":["wall","reveal"],"surface":{"color":[0.6,0.5,0.4]}});
        for (k, v) in fields.as_object().unwrap() {
            one[k] = v.clone();
        }
        let input = serde_json::json!({ "materials": [one] });
        declaration(MaterialsInput::schema().decode(input).unwrap(), Form::LIFE)
            .map(|mut m| m.remove(0))
    };
    let bare = made(serde_json::json!({})).unwrap();
    let map = bare.fields.normal_map.as_deref().expect("a relief");
    assert!(plaster::image(map, bare.tile, Form::LIFE).is_some());
    assert!(bare.metric_height && bare.value > 0.0);
    for v in [bare.fields.grime, bare.fields.scuffs, bare.fields.stains] {
        assert!(v.unwrap() > 0.0);
    }

    let new = made(serde_json::json!({"wear": 0})).unwrap();
    assert!(new.fields.normal_map.is_some() && new.fields.stains.is_none() && new.value == 0.0);
    let own = made(serde_json::json!({"tile": [3, 2], "surface": {"normalScale": 0, "stains": 0, "grime": 0.2}}))
        .unwrap();
    assert_eq!(
        (own.fields.stains, own.fields.grime),
        (Some(0.0), Some(0.2))
    );
    assert!(own.fields.normal_map.is_none() && own.tile == [3.0, 2.0]);

    for other in [
        serde_json::json!({"surface": {"map": "textures/brick.png"}}),
        serde_json::json!({"labels": ["roof"]}),
        serde_json::json!({"surface": {"metalness": 1}}),
    ] {
        let m = made(other.clone()).unwrap();
        assert!(
            m.fields.normal_map.is_none() && m.fields.grime.is_none(),
            "{other}"
        );
        let mut aged = other;
        aged["wear"] = 0.5.into();
        assert!(made(aged).unwrap_err().contains("wear"));
    }
}

/// A pattern brings every map, at the size it repeats at, and stands beside
/// no other source of them.
#[test]
fn a_material_of_a_pattern_wears_its_maps_at_their_real_size() {
    use crate::cook::source_schemas::world::materials::MaterialsInput;
    let made = |fields: serde_json::Value| {
        let mut one = serde_json::json!({
            "name": "deck", "labels": ["floor"], "surface": {},
            "pattern": {"pattern": "boards", "side": 64, "size": {"x": 1.2, "y": 2.5}},
        });
        for (k, v) in fields.as_object().unwrap() {
            one[k] = v.clone();
        }
        let input = serde_json::json!({ "materials": [one] });
        declaration(MaterialsInput::schema().decode(input).unwrap(), Form::LIFE)
            .map(|mut m| m.remove(0))
    };
    let m = made(serde_json::json!({})).unwrap();
    assert!((m.tile[0] - 1.2).abs() < 1e-6 && m.tile[1] == 2.5);
    let f = &m.fields;
    for path in [&f.map, &f.normal_map, &f.metalness_map, &f.ao_map] {
        let bytes = pattern::image(path.as_deref().unwrap(), &m).unwrap();
        assert_eq!(crate::cook::surface::pack_size(&bytes), Some((64, 64)));
    }
    for (other, why) in [
        (
            serde_json::json!({"surface": {"map": "a.png"}}),
            "every map",
        ),
        (serde_json::json!({"brief": "oak"}), "every map"),
        (serde_json::json!({"tile": [1, 1]}), "size"),
    ] {
        assert!(made(other).unwrap_err().contains(why), "{why}");
    }
}
