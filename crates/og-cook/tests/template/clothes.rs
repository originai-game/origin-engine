//! `wear` of a model import, on clothes as they come: without bones, with
//! every seam open, or made on another person's skeleton.
use super::skeletons::{Posts, Rigged, pack, person, unpack};
use og_cook::cook::asset::{self, Edit};
use og_cook::cook::wear::Piece;
use serde_json::json;

const HAND: [f64; 3] = [0.7, 0.91, 0.];
const ARM: [&str; 4] = ["leftShoulder", "leftUpperArm", "leftLowerArm", "leftHand"];

/// Sleeves tight at the wrist and so wide at the top that their underside is
/// nearer the chest than the arm inside.
fn sleeves() -> Posts {
    Posts::default().pair(
        ["left", "right"],
        [0.2, 1.41, 0.],
        [0.6, 1.01, 0.],
        [0.14, 0.05],
    )
}

fn put_on(body: &[u8], cloth: &[u8]) -> Result<Vec<u8>, String> {
    put_on_as(body, cloth, false)
}

fn put_on_as(body: &[u8], cloth: &[u8], keep_body: bool) -> Result<Vec<u8>, String> {
    let none = |_: &str| Err("one file".to_string());
    let make = || {
        let piece = Piece {
            name: "cloth".into(),
            bytes: cloth.to_vec(),
            read: &none,
        };
        asset::process(
            body,
            &none,
            Edit::Wear {
                pieces: vec![piece],
                keep_body,
            },
        )
    };
    let (glb, _) = make()?;
    assert_eq!(glb, make()?.0, "the same clothes give the same bytes");
    Ok(glb)
}

#[test]
fn a_loose_sleeve_follows_its_arm_and_not_the_chest_beside_it() {
    let body = person(HAND).rigged(json!({})).unwrap();
    let whole = Rigged::read(&put_on(&body, &sleeves().glb()).unwrap(), 1);
    whole.follows(|p| p.x > 0.35, &ARM);
    let under = |p: glam::DVec3| p.x > 0.2 && p.x + p.y < 1.56;
    whole.follows(under, &ARM);

    let soup = Rigged::read(&put_on(&body, &sleeves().apart().glb()).unwrap(), 1);
    soup.follows(|p| p.x > 0.35, &ARM);
    soup.follows(under, &ARM);
}

#[test]
fn clothes_made_on_another_skeleton_are_laid_along_this_one() {
    let body = person(HAND).rigged(json!({})).unwrap();
    let child = person(HAND).sized(0.67).rigged(json!({})).unwrap();
    let both = put_on(&child, &sleeves().sized(0.67).glb()).unwrap();
    // The clothes alone, with the bones of the child they were made on.
    let (mut doc, bin) = unpack(&both);
    for node in doc["nodes"].as_array_mut().unwrap() {
        if node["mesh"] == 0 {
            node.as_object_mut()
                .unwrap()
                .retain(|k, _| k != "mesh" && k != "skin");
        }
    }
    let worn = Rigged::read(&put_on(&body, &pack(&doc, bin)).unwrap(), 1);
    worn.follows(|p| p.x > 0.35, &ARM);
    let end = worn.skin.iter().map(|v| v.0.x).fold(0.0, f64::max);
    assert!((0.58..0.68).contains(&end), "the sleeve ends at {end}");
}

#[test]
fn clothes_that_are_not_on_the_body_are_refused_with_where_both_are() {
    let body = person(HAND).rigged(json!({})).unwrap();
    let far = Posts::default().post("cloth", [3., 1., 0.], [3., 1.5, 0.], [0.1, 0.1]);
    let e = put_on(&body, &far.glb()).expect_err("it is refused");
    assert!(
        e.contains("nowhere on the body") && e.contains("x 2.90 to 3.10"),
        "{e}"
    );
}

/// Skin bends otherwise than the cloth over it, so what is covered is drawn
/// in; where it shows, and under loose cloth, it is as it was.
#[test]
fn skin_close_under_clothes_is_drawn_in_and_what_shows_is_not() {
    let body = person(HAND).rigged(json!({})).unwrap();
    let tight = Posts::default().pair(
        ["left", "right"],
        [0.22, 1.39, 0.],
        [0.6, 1.01, 0.],
        [0.06, 0.05],
    );
    let at = |glb: &[u8]| -> Vec<glam::DVec3> {
        Rigged::read(glb, 0).skin.iter().map(|v| v.0).collect()
    };
    let bare = at(&body);
    let kept = at(&put_on_as(&body, &tight.glb(), true).unwrap());
    assert_eq!(bare, kept);
    let worn = at(&put_on(&body, &tight.glb()).unwrap());
    let loose = at(&put_on(&body, &sleeves().glb()).unwrap());
    // How thick the arm is, and where along it a place is.
    let arm = |p: glam::DVec3| {
        let (from, way) = (glam::dvec3(0.18, 1.43, 0.), glam::dvec3(0.707, -0.707, 0.));
        let along = (p - from).dot(way);
        (along, (p - from - way * along).length())
    };
    let (mut drawn, mut free) = (0, 0);
    for ((&was, &is), &under) in bare.iter().zip(&worn).zip(&loose) {
        let (along, thick) = arm(was);
        if was.x > 0.2 && (0.25..0.4).contains(&along) {
            drawn += 1;
            assert!(arm(is).1 < thick - 0.005, "{was} went to {is}");
        }
        if was.x.abs() < 0.15 || along > 0.6 {
            assert_eq!(was, is);
        }
        // The sleeve's closed top is near the skin up to 0.08.
        if was.x > 0.2 && (0.1..0.2).contains(&along) {
            free += 1;
            assert_eq!(was, under);
        }
    }
    assert!(drawn > 20 && free > 20, "{drawn} {free}");
}

/// A face or a shape moves the skin and not the clothes: under them it comes
/// up to the cloth and not through it, all at once too.
#[test]
fn a_shape_swells_no_further_than_the_cloth_over_it() {
    let plain = person(HAND).rigged(json!({})).unwrap();
    let (mut doc, bin) = unpack(&plain);
    let normal = doc["meshes"][0]["primitives"][0]["attributes"]["NORMAL"].clone();
    // Two shapes that each swell the whole body by its normals, a metre.
    let shape = json!({ "POSITION": normal });
    doc["meshes"][0]["primitives"][0]["targets"] = json!([shape, shape]);
    let body = pack(&doc, bin);
    let tight = Posts::default().pair(
        ["left", "right"],
        [0.22, 1.39, 0.],
        [0.6, 1.01, 0.],
        [0.06, 0.05],
    );
    let swollen = |glb: &[u8]| -> Vec<glam::DVec3> {
        let (doc, bin) = unpack(glb);
        let prim = &doc["meshes"][0]["primitives"][0];
        let read = |accessor: &serde_json::Value| -> Vec<glam::DVec3> {
            let a = &doc["accessors"][accessor.as_u64().unwrap() as usize];
            let view = &doc["bufferViews"][a["bufferView"].as_u64().unwrap() as usize];
            let at = view["byteOffset"].as_u64().unwrap_or(0) as usize
                + a["byteOffset"].as_u64().unwrap_or(0) as usize;
            let count = a["count"].as_u64().unwrap() as usize;
            (bin[at..at + 12 * count].as_chunks::<12>().0.iter())
                .map(|b| {
                    let c = |k: usize| f64::from(f32::from_le_bytes(b.as_chunks::<4>().0[k]));
                    glam::dvec3(c(0), c(1), c(2))
                })
                .collect()
        };
        let mut at = read(&prim["attributes"]["POSITION"]);
        for target in prim["targets"].as_array().unwrap() {
            for (p, by) in at.iter_mut().zip(read(&target["POSITION"])) {
                *p += by;
            }
        }
        at
    };
    let was: Vec<_> = Rigged::read(&body, 0).skin.iter().map(|v| v.0).collect();
    let bare = swollen(&body);
    let worn = swollen(&put_on(&body, &tight.glb()).unwrap());
    assert_eq!(
        bare,
        swollen(&put_on_as(&body, &tight.glb(), true).unwrap())
    );
    let mut held = 0;
    for ((was, bare), worn) in was.iter().zip(bare).zip(worn) {
        let way = glam::dvec3(0.707, -0.707, 0.);
        let from = *was - glam::dvec3(0.18, 1.43, 0.);
        let along = from.dot(way);
        if was.x > 0.2 && (0.25..0.4).contains(&along) {
            held += 1;
            let p = worn - glam::dvec3(0.22, 1.39, 0.);
            assert!(
                (p - way * p.dot(way)).length() < 0.062,
                "{was} went to {worn}"
            );
        }
        if was.x.abs() < 0.15 {
            assert_eq!(bare, worn);
        }
    }
    assert!(held > 20);
}

/// A skirt hangs from where it leaves the hips; trousers, however wide, go
/// round each leg, and a jacket ends at the hips.
#[test]
fn what_hangs_from_the_hips_is_told_from_trousers_and_a_jacket() {
    let body = person(HAND).rigged(json!({})).unwrap();
    let hang = |cloth: Posts| {
        let doc = unpack(&put_on(&body, &cloth.glb()).unwrap()).0;
        doc["meshes"][1]["extras"]["ogHang"].clone()
    };
    let skirt = Posts::default().post("skirt", [0., 1.0, 0.], [0., 0.3, 0.], [0.16, 0.36]);
    let skirt = hang(skirt);
    let held = 1.0 - skirt["pinTop"].as_f64().expect("a skirt hangs");
    assert!((0.7..0.97).contains(&held), "held above {held}");
    // As thick as the leg, which the capsule down it stands in for.
    let thigh = (skirt["on"].as_array().unwrap().iter())
        .find(|on| on[0] == "leftUpperLeg")
        .unwrap();
    let thick = thigh[2].as_f64().unwrap();
    assert!((0.06..0.1).contains(&thick), "{thick}");

    let legs = [[0.1, 0.9, 0.], [0.17, 0.1, 0.]];
    let wide = Posts::default().pair(["left", "right"], legs[0], legs[1], [0.13, 0.13]);
    assert!(hang(wide).is_null());
    let jacket = Posts::default().post("jacket", [0., 1.4, 0.], [0., 0.82, 0.], [0.16, 0.2]);
    assert!(hang(jacket).is_null());
}
