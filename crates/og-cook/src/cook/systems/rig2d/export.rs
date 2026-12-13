//! Freeze a layered declaration once. Only the explicit rig and its imported
//! atlas remain in content/; the original declaration is kept outside the index.
use super::{AttachmentKind, Json, Prepared, Rig2dAsset, SheetFilter};
use crate::cook::{
    source_content::Evaluator, source_index::Index, source_project::Project,
    source_schemas::media::rig2d::Rig2d, source_transaction as tx,
};
use image::{ExtendedColorType, ImageEncoder, codecs::png::PngEncoder};
use serde_json::json;
use std::{collections::BTreeMap, path::Path};

// Only the setup pose is generated. Keep the original evaluated timelines
// by name, including attachment/deform keys: authored attachments are sorted
// by name, whereas the generated ones are in draw order.
fn setup(rig: &Rig2dAsset) -> Result<Json, String> {
    let bone = |i: usize| &rig.bones[i].name;
    let chain = |indices: &[usize]| indices.iter().copied().map(bone).collect::<Vec<_>>();
    let bones = rig
        .bones
        .iter()
        .map(|b| {
            let mut value = json!({"name":b.name,"at":[b.x,b.y],"rotation":b.rotation,
            "skew":b.skew,"scale":b.scale,"length":b.length});
            if let Some(parent) = b.parent {
                value["parent"] = json!(bone(parent));
            }
            value
        })
        .collect::<Vec<_>>();
    let slots = rig
        .slots
        .iter()
        .map(|s| {
            let mut value =
                json!({"name":s.name,"bone":bone(s.bone),"color":s.color,"offset":s.offset});
            if let Some(a) = s.attachment {
                value["attachment"] = json!(rig.attachments[a].name);
            }
            value
        })
        .collect::<Vec<_>>();
    let mut attachments = BTreeMap::new();
    for a in &rig.attachments {
        let slot = &rig.slots[a.slot].name;
        let value = match &a.kind {
            AttachmentKind::Region {
                rect,
                at,
                rotation,
                skew,
                size,
            } => json!({
                "kind":"region","slot":slot,"rect":rect,"at":at,
                "rotation":rotation,"skew":skew,"size":size
            }),
            AttachmentKind::Mesh {
                vertices,
                triangles,
            } => {
                let vertices = vertices
                    .iter()
                    .map(|v| {
                        let influences = v
                            .influences
                            .iter()
                            .map(|i| {
                                json!({
                                    "bone":bone(i.bone),"at":[i.x,i.y],"weight":i.weight
                                })
                            })
                            .collect::<Vec<_>>();
                        json!({"uv":v.uv,"influences":influences})
                    })
                    .collect::<Vec<_>>();
                json!({"kind":"mesh","slot":slot,"vertices":vertices,"triangles":triangles})
            }
            _ => return Err(format!("{}: unsupported auto-rig attachment", a.name)),
        };
        attachments.insert(&a.name, value);
    }
    let iks = rig
        .iks
        .iter()
        .map(|i| {
            json!({
                "name":i.name,"bones":chain(&i.bones),"target":bone(i.target),
                "counterclockwise":i.counterclockwise,"weight":i.weight
            })
        })
        .collect::<Vec<_>>();
    let transforms = rig
        .transforms
        .iter()
        .map(|t| {
            json!({
                "name":t.name,"bones":chain(&t.bones),"target":bone(t.target),"mix":t.mix,
                "at":t.at,"rotation":t.rotation,"scale":t.scale,"shear":t.shear
            })
        })
        .collect::<Vec<_>>();
    Ok(
        json!({"bones":bones,"slots":slots,"attachments":attachments,"iks":iks,"transforms":transforms}),
    )
}

/// Replace a parts-based `file.rig2d` in place, preserving its content ID.
/// The backup, texture declaration and PNG must not already exist. Validate
/// the generated sources under the project edit lock before committing them.
pub fn export_rig2d(root: &Path, id: &str) -> Result<Vec<String>, String> {
    let project = Project::open(root).map_err(|e| e.to_string())?;
    let index = Index::open(root, &project).map_err(|e| e.to_string())?;
    let entry = index
        .entries
        .get(id)
        .filter(|e| e.factory == "rig2d")
        .ok_or_else(|| format!("{id}: expected a file.rig2d content ID"))?;
    let module = &project.modules[&entry.module].root;
    let module_root = root.join(module);
    let content = Evaluator::default()
        .evaluate(root, &project, entry, &BTreeMap::new(), None)
        .map_err(|e| e.to_string())?;
    let input = content.data().decode_file_value::<Rig2d>()?;
    if !matches!(input, Rig2d::Parts(_)) {
        return Err(format!("{id}: expected file.rig2d with parts"));
    }
    let prepared = Prepared::new(input, &module_root, id)?;
    let atlas = prepared.atlas.ok_or("expected a generated atlas")?;
    let mut png = Vec::new();
    PngEncoder::new(&mut png)
        .write_image(
            &atlas.rgba,
            atlas.width,
            atlas.height,
            ExtendedColorType::Rgba8,
        )
        .map_err(|e| e.to_string())?;
    let (filter, usage) = match prepared.rig.filter {
        SheetFilter::Linear => ("linear", "color"),
        SheetFilter::Nearest => ("nearest", "pixel"),
    };
    let local = id.split_once('/').ok_or("expected module/name")?.1;
    let texture = format!("{id}-atlas");
    let source = format!("assets/{local}-atlas.png");
    let import = json!({"kind":"texture","source":source,"usage":usage,"conform":{"kind":"off"}});
    let import_ts = format!(
        "import {{file}} from '@origingame/engine/author';\nexport default file.import({import});\n"
    );
    let original = content.data().root();
    let (_, parts) = original.unwrap_file()?;
    let mut rig = setup(&prepared.rig)?;
    if let Some(clips) = parts.get("clips") {
        rig["clips"] = clips.to_validation_json(None);
    }
    let conform = parts.get("conform").map_or_else(String::new, |v| {
        format!("conform:{},\n", v.to_validation_json(None))
    });
    let rig_ts = format!(
        "import {{file,ref}} from '@origingame/engine/author';\nexport default file.rig2d({{\ntexture:ref({}),filter:'{filter}',unit:{},\n{conform}rig:{rig}\n}});\n",
        json!(texture),
        prepared.rig.unit
    );

    let prefix = if module.is_empty() {
        String::new()
    } else {
        format!("{module}/")
    };
    let mut plan = tx::Plan::new();
    tx::put(
        &mut plan,
        root,
        &entry.file,
        Some(rig_ts.into_bytes()),
        true,
    )?;
    let backup = plan[&entry.file]
        .before
        .clone()
        .ok_or("rig source disappeared")?;
    if blake3::hash(&backup).to_hex().as_str() != entry.digest {
        return Err(format!("{} changed during export", entry.file));
    }
    for (path, bytes) in [
        (format!("sources/{local}.parts.ts.txt"), backup),
        (format!("content/{local}-atlas.ts"), import_ts.into_bytes()),
        (source, png),
    ] {
        tx::put(
            &mut plan,
            root,
            &format!("{prefix}{path}"),
            Some(bytes),
            false,
        )?;
    }
    tx::apply(root, &plan, |root| -> Result<(), String> {
        let index = Index::open(root, &project).map_err(|e| e.to_string())?;
        for name in [id, texture.as_str()] {
            let entry = index
                .entries
                .get(name)
                .ok_or_else(|| format!("missing exported {name}"))?;
            let data = Evaluator::default()
                .evaluate(root, &project, entry, &BTreeMap::new(), None)
                .map_err(|e| e.to_string())?;
            if name == id {
                let explicit = Prepared::new(data.data().decode_file_value()?, &module_root, id)?;
                if explicit.rig.texture != texture || explicit.atlas.is_some() {
                    return Err(format!("{id}: expected explicit atlas reference"));
                }
            }
        }
        Ok(())
    })
    .map(|(files, ())| files)
    .map_err(|e| e.to_string())
}

#[test]
fn exported_rig_cooks_without_layers() {
    use crate::{CookOptions, cook::cook_project_with_texture_cache, runtime::Bundle};
    use og_anim::cooked::BundleAnim;
    use std::fs;

    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    for dir in ["src", "content", "sources/parts", "assets"] {
        fs::create_dir_all(root.join(dir)).unwrap();
    }
    fs::write(root.join("og-project.json"), r#"{"engine":"0.9.0"}"#).unwrap();
    fs::write(root.join("project.ts"), "import {defineProject} from '@origingame/engine/author';export default defineProject({name:'rig',id:'rig',entry:'src/main.ts'});").unwrap();
    fs::write(root.join("src/main.ts"), "export {};").unwrap();
    let original = "import {file} from '@origingame/engine/author';export default file.rig2d({parts:'sources/parts',template:'creature',filter:'nearest',unit:12,pivots:{tail:[1,4]},clips:[{name:'wave',duration:1,events:[{time:0.25,value:'beat'}],slots:[{slot:'tail',attachment:[{time:0,value:'tail'}]}]}]});";
    let file = root.join("content/pet.ts");
    fs::write(&file, original).unwrap();
    let id = "base/pet";
    let layer = |name: &str, width| {
        image::RgbaImage::from_pixel(width, 9, image::Rgba([83, 119, 211, 255]))
            .save(root.join("sources/parts").join(name))
            .unwrap();
    };
    layer("01-tail.png", 33);
    layer("02-body.png", 32);
    assert!(export_rig2d(root, id).unwrap_err().contains("canvas size"));
    assert_eq!(fs::read_to_string(&file).unwrap(), original);
    layer("02-body.png", 33);
    layer("03-head.png", 33);
    let cook = || {
        let report = cook_project_with_texture_cache(root, &CookOptions::default(), None).unwrap();
        assert!(report.ok(), "{:?}", report.errors());
        Bundle::open(&root.join("cooked"))
            .unwrap()
            .load_rig2d(id)
            .unwrap()
    };
    let before = cook();
    export_rig2d(root, id).unwrap();
    assert_eq!(
        fs::read_to_string(root.join("sources/pet.parts.ts.txt")).unwrap(),
        original
    );
    fs::remove_dir_all(root.join("sources")).unwrap();
    fs::remove_dir_all(root.join("cooked")).unwrap();
    let after = cook();
    assert_eq!(after.texture, "base/pet-atlas");
    assert_eq!(after.bones, before.bones);
    assert_eq!(after.transforms, before.transforms);
    assert_eq!(
        (after.size, after.filter, after.unit),
        (before.size, before.filter, before.unit)
    );
    assert_eq!(after.clips[0].events, before.clips[0].events);
    assert_eq!(after.slots.len(), before.slots.len());
    for (a, b) in after.slots.iter().zip(&before.slots) {
        assert_eq!((&a.name, a.bone), (&b.name, b.bone));
        assert_eq!(
            after.attachments[a.attachment.unwrap()],
            before.attachments[b.attachment.unwrap()]
        );
    }
    let tail = after.clips[0].slots[0].attachment[0].1.unwrap();
    assert_eq!(after.attachments[tail].name, "tail");
    let AttachmentKind::Mesh { vertices, .. } = &after.attachments[tail].kind else {
        panic!("tail mesh")
    };
    assert!(vertices.iter().any(|v| v.influences.len() > 1));
}
