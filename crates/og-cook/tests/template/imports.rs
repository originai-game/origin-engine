use super::*;

/// Explicit imports own identity and controls; external model inputs invalidate
/// the same native asset without depending on filename aliases or sidecars.
#[test]
fn typed_imports_capture_external_inputs_and_keep_canonical_identity() {
    let root = crate::temp::TempDir::new("typed-imports");
    crate::init_project(&root);
    let write = |file: &str, text: &str| {
        let path = root.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };
    write(
        "content/props/gate.ts",
        "import {file} from '@origingame/engine/author';import {lods} from '../../lib/options.ts';export default file.import({kind:'model',source:'sources/raw/mesh.gltf',lods,conform:'off'});",
    );
    write("lib/options.ts", "export const lods=[1];");
    write(
        "sources/raw/mesh.gltf",
        r#"{"asset":{"version":"2.0"},"scene":0,"scenes":[{"nodes":[0]}],"nodes":[{"mesh":0}],"meshes":[{"primitives":[{"attributes":{"POSITION":0}}]}],"buffers":[{"uri":"mesh.bin","byteLength":36}],"bufferViews":[{"buffer":0,"byteLength":36}],"accessors":[{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[-2,0,0],"max":[3,4,0]}]}"#,
    );
    let mut prior = None;
    for (threads, top) in [(1, 4.0_f32), (3, 4.0), (2, 7.0)] {
        let positions = [[-2.0_f32, 0.0, 0.0], [3.0, 0.0, 0.0], [1.0, top, 0.0]];
        std::fs::write(
            root.join("sources/raw/mesh.bin"),
            bytemuck::cast_slice(&positions),
        )
        .unwrap();
        let options = CookOptions {
            threads,
            ..Default::default()
        };
        let report = cook_project(&root, &options).unwrap();
        assert!(report.ok(), "{:?}", report.errors());
        let b = Bundle::open(&root.join("cooked")).unwrap();
        let model = b.load_model("base/props/gate").unwrap();
        assert_eq!(model.primitives[0].max.y, top);
        assert!(b.load_model("raw/mesh.gltf").is_err());
        let bytes = b.read("base/props/gate").unwrap().to_vec();
        if let Some(previous) = &prior {
            if top == 4.0 {
                assert_eq!(&bytes, previous);
            } else {
                assert_ne!(&bytes, previous);
            }
        }
        prior = Some(bytes);
    }
    write("lib/options.ts", "export const lods=[0.5,1];");
    let report = cook_project(&root, &CookOptions::default()).unwrap();
    assert!(!report.ok(), "changed imported settings were not checked");
    write("lib/options.ts", "export const lods=[1];");
    write(
        "assets/import.ogt",
        "type import\n---\nmatch \"*.png\" {texture {kind pixel}}\n",
    );
    let report = cook_project(&root, &CookOptions::default()).unwrap();
    assert!(!report.ok(), "removed directory defaults were accepted");
    std::fs::remove_file(root.join("assets/import.ogt")).unwrap();
    write(
        "sources/raw/mesh.gltf",
        r#"{"asset":{"version":"2.0"},"buffers":[{"uri":"../../../outside.bin","byteLength":36}]}"#,
    );
    let report = cook_project(&root, &CookOptions::default()).unwrap();
    assert!(!report.ok(), "external buffer escaped its owning module");
}
