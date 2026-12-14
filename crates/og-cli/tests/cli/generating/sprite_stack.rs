use super::*;

#[test]
fn sprite_stack_import_preserves_order_alpha_and_runtime_bytes() {
    let root = TempDir::new("og-stack");
    let caller = TempDir::new("og-stack-png");
    std::fs::write(root.join("og-project.json"), r#"{"engine":"0.9.0"}"#).unwrap();
    std::fs::write(root.join("project.ts"),
        "import {defineProject} from '@origingame/engine/author'; export default defineProject({name:'stack',id:'stack',entry:'src/main.ts'});").unwrap();
    std::fs::create_dir(root.join("src")).unwrap();
    // The import transaction's check must accept the descriptor as game code.
    std::fs::write(
        root.join("src/main.ts"),
        "import stack from '../assets/props/tree.ts'; export default {stack};",
    )
    .unwrap();
    let call = |args: &[&str]| {
        og().args(["import", "sprite-stack", "base/props/tree"])
            .args(args)
            .args(["--project", root.to_str().unwrap(), "--json"])
            .current_dir(&caller)
            .env("OG_ENGINE_PACKAGE", repo().join("packages/engine"))
            .output()
            .unwrap()
    };
    let low = [23, 71, 201, 255, 11, 22, 33, 0];
    let mid = [0; 8];
    let high = [255, 2, 3, 1, 0, 0, 0, 0];
    for (name, pixels) in [("z.png", low), ("m.png", mid), ("a.png", high)] {
        image::save_buffer(caller.join(name), &pixels, 2, 1, image::ColorType::Rgba8).unwrap();
    }
    image::save_buffer(
        caller.join("wide.png"),
        &[255; 12],
        3,
        1,
        image::ColorType::Rgba8,
    )
    .unwrap();
    std::fs::write(caller.join("bad.png"), b"not a PNG").unwrap();
    for (args, why) in [
        (&["z.png", "wide.png"][..], "expected 2x1"),
        (&["bad.png"], "still PNG"),
        (&["m.png"], "transparent"),
        (&["z.png", "--columns", "0"], "--columns"),
    ] {
        let out = call(args);
        assert!(
            !out.status.success() && text(&out).contains(why),
            "{}",
            text(&out)
        );
    }
    let out = call(&["z.png", "m.png", "a.png", "--dry-run"]);
    assert!(out.status.success(), "{}", text(&out));
    assert_eq!(terminal_json(&out)["dryRun"], true);
    assert!(!root.join("assets").exists() && !root.join("content").exists());

    let args = ["z.png", "m.png", "a.png", "--columns", "2"];
    let out = call(&args);
    assert!(out.status.success(), "{}", text(&out));
    let report = terminal_json(&out);
    assert_eq!(report["solidPixels"], 2);
    assert_eq!(
        report["geometry"],
        serde_json::json!({
            "width":4,"height":2,"cellWidth":2,"cellHeight":1,"layers":3
        })
    );
    let expected = [low, mid, high, [0; 8]].concat();
    let asset = |key: &str| root.join(report[key].as_str().unwrap());
    assert_eq!(std::fs::read(asset("rgba")).unwrap(), expected);
    assert_eq!(
        image::open(asset("atlas")).unwrap().into_rgba8().into_raw(),
        expected
    );
    let preview = image::open(asset("preview")).unwrap().into_rgba8();
    assert!(preview.pixels().any(|p| p.0 == [255, 2, 3, 255]));
    let run = Command::new("bun").current_dir(&root).args(["-e",
        "import s from './assets/props/tree.ts'; const {rgba,...dims}=s; if (!(rgba instanceof Uint8Array)) throw Error('not bytes'); console.log(JSON.stringify({dims,bytes:[...rgba]}))"
    ]).output().unwrap();
    assert!(run.status.success(), "{}", text(&run));
    let loaded = terminal_json(&run);
    assert_eq!(loaded["dims"], report["geometry"]);
    assert_eq!(loaded["bytes"], serde_json::json!(expected));
    let refused = call(&["a.png"]);
    assert!(
        !refused.status.success() && text(&refused).contains("--force"),
        "{}",
        text(&refused)
    );
    assert_eq!(std::fs::read(asset("rgba")).unwrap(), expected);

    // A transparent run longer than a u16 must not shift the following pixel.
    let mut sparse = image::RgbaImage::new(257, 256);
    sparse.put_pixel(256, 255, image::Rgba([4, 5, 6, 7]));
    sparse.save(caller.join("sparse.png")).unwrap();
    let out = call(&["sparse.png", "--force"]);
    assert!(out.status.success(), "{}", text(&out));
    assert!(std::fs::metadata(asset("descriptor")).unwrap().len() < sparse.len() as u64);
    let run = Command::new("bun")
        .current_dir(&root)
        .args([
            "-e",
            "import s from './assets/props/tree.ts'; process.stdout.write(s.rgba)",
        ])
        .output()
        .unwrap();
    assert!(run.status.success(), "{}", text(&run));
    assert_eq!(run.stdout, sparse.into_raw());
}
