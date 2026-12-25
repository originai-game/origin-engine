//! A tool recooks one model while the open world keeps another.
use og_cook::cook::{CookOptions, cook_project};
use og_cook::runtime::{Bundle, is_shared_texture};
use serde_json::json;
use std::collections::BTreeMap;
use std::fs;

#[test]
fn preview_reassigns_a_shared_texture_without_losing_the_other_model() {
    let root = crate::temp::TempDir::new("model-preview");
    crate::init_project(&root);
    let assets = root.join("assets");
    fs::create_dir_all(&assets).unwrap();
    let verts = [
        0_f32, 0., 0., 1., 0., 0., 0., 1., 0., 0., 0., 1., 0., 0., 1.,
    ];
    fs::write(
        assets.join("shape.bin"),
        verts
            .into_iter()
            .flat_map(f32::to_le_bytes)
            .collect::<Vec<_>>(),
    )
    .unwrap();
    for (id, c) in [("a", 32), ("b", 128)] {
        crate::declare_import(&root, id, "model", &format!("assets/{id}.gltf"));
        image::RgbImage::from_pixel(8, 8, image::Rgb([c, 50, 100]))
            .save(assets.join(format!("{id}.png")))
            .unwrap();
    }
    let point = |name: &str, image: &str| {
        let file = json!({
          "asset":{"version":"2.0"}, "scene":0, "scenes":[{"nodes":[0]}], "nodes":[{"mesh":0}],
          "meshes":[{"primitives":[{"attributes":{"POSITION":0,"TEXCOORD_0":1},"material":0}]}],
          "buffers":[{"uri":"shape.bin","byteLength":60}],
          "bufferViews":[{"buffer":0,"byteLength":36},{"buffer":0,"byteOffset":36,"byteLength":24}],
          "accessors":[{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[1,1,0]},
          {"bufferView":1,"componentType":5126,"count":3,"type":"VEC2"}],
          "images":[{"uri":image}],"textures":[{"source":0}],
          "materials":[{"pbrMetallicRoughness":{"baseColorTexture":{"index":0}}}]
        });
        fs::write(assets.join(format!("{name}.gltf")), file.to_string()).unwrap();
    };
    let cook = |ids: &[&str]| {
        let report = cook_project(
            &root,
            &CookOptions {
                threads: 1,
                roots: (!ids.is_empty()).then(|| ids.iter().map(|s| s.to_string()).collect()),
                ..Default::default()
            },
        )
        .unwrap();
        assert!(report.ok(), "{:?}", report.errors());
        if !ids.is_empty() {
            assert!(
                report
                    .assets
                    .iter()
                    .all(|a| ids.contains(&a.source.as_str())),
                "{:?}",
                report.assets
            );
        }
    };
    let read = || {
        let bundle = Bundle::open(&root.join("cooked")).unwrap();
        let m = bundle.manifest();
        let mut h = BTreeMap::new();
        let outputs: Vec<_> = m.outputs().collect();
        for o in &outputs {
            assert!(root.join("cooked").join(&o.file).is_file());
            assert!(
                h.insert(o.id.clone(), o.hash).is_none(),
                "duplicate id {}",
                o.id
            );
        }
        for model in ["base/a", "base/b"] {
            assert!(
                m.refs
                    .iter()
                    .any(|row| outputs[row.from_output as usize].id == model
                        && is_shared_texture(&outputs[row.to_output as usize].id)),
                "lost texture of {model}"
            );
        }
        h
    };
    point("a", "a.png");
    point("b", "a.png");
    cook(&[]);
    let initial = read();
    // Edit the model that did not plan the shared texture first.
    cook(&["base/b"]);
    assert_eq!(read(), initial);
    // Give the owner its own texture. The remaining model keeps the first.
    point("a", "b.png");
    cook(&["base/a"]);
    let split = read();
    assert_ne!(split["base/a"], initial["base/a"]);
    assert_eq!(split["base/b"], initial["base/b"]);
    assert!(split.len() > initial.len());
    let manifest = || fs::read(root.join("cooked/bundle.ogb")).unwrap();
    let before = manifest();
    fs::write(assets.join("a.gltf"), "{").unwrap();
    assert!(
        cook_project(
            &root,
            &CookOptions {
                roots: Some(vec!["base/a".into()]),
                ..Default::default()
            }
        )
        .is_err()
    );
    assert_eq!(manifest(), before);
    assert_eq!(read(), split);
    point("a", "a.png");
    cook(&["base/a"]);
    assert_eq!(read(), initial);
    point("b", "b.png");
    cook(&["base/a", "base/b"]);
    let preview = read();
    cook(&[]);
    assert_eq!(read(), preview);
}
