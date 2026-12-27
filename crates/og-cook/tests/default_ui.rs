//! What of the default UI a game's bundle holds, and what of that the web
//! fetches before its first frame.
use og_bundle::runtime::{MANIFEST, Manifest, after_boot};
use og_cook::cook::CodeGraph;
use std::path::Path;

/// The outputs of a game whose one screen is `code`: each id, and whether
/// the web boot fetches it.
fn cooked(name: &str, code: &str) -> Vec<(String, bool)> {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("default-ui-{name}-{}", std::process::id()));
    crate::init_project(&root);
    let main = root.join("src/main.tsx");
    std::fs::create_dir_all(main.parent().unwrap()).unwrap();
    std::fs::write(&main, code).unwrap();
    let engine = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/engine");
    let options = og_cook::CookOptions {
        entry_only: true,
        code: CodeGraph::scan(&main, &root, &engine, &[]).unwrap(),
        ..Default::default()
    };
    let report = og_cook::cook_project(&root, &options).unwrap();
    assert!(report.ok(), "{:?}", report.errors());
    let bytes = std::fs::read(root.join("cooked").join(MANIFEST)).unwrap();
    let manifest = Manifest::from_bytes(&bytes).unwrap();
    let outputs = manifest
        .outputs()
        .map(|o| {
            let boots = !after_boot(&o.file) || manifest.preload.contains(&o.file);
            (o.id.clone(), boots)
        })
        .collect();
    let _ = std::fs::remove_dir_all(&root);
    outputs
}

/// Whether `id` boots; `None` when the bundle does not hold it.
fn boots(outputs: &[(String, bool)], id: &str) -> Option<bool> {
    outputs.iter().find(|o| o.0 == id).map(|o| o.1)
}

const SPARKS: &str = "@styles/shared/fx/sparks.particles.ts";
const FIRE: &str = "@styles/shared/fx/fire.vfx.ts";
const FIRE_SHEET: &str = "@styles/shared/fx/fire-sheet.png";
const TAP: &str = "@styles/shared/sfx/default/tap.ogg";
const LEVELUP: &str = "@styles/shared/sfx/default/levelup.ogg";
const ICONS: &str = "@styles/shared/icons/game.ts";
const SANS: &str = "@styles/shared/InstrumentSans[wdth,wght].ttf";
const ROUNDED: &str = "@styles/shared/Fredoka[wdth,wght].ttf";

#[test]
fn a_bundle_boots_only_what_of_the_default_ui_the_code_names() {
    let named = cooked(
        "named",
        "export const a = <b class=\"p-2 hover:effect-sparks font-rounded\" />;\nexport const tap = \"@styles/shared/sfx/default/tap.ogg\";\n",
    );
    assert_eq!(boots(&named, SPARKS), Some(true));
    assert_eq!(boots(&named, FIRE), None);
    assert_eq!(boots(&named, FIRE_SHEET), None);
    assert_eq!(boots(&named, SANS), Some(true));
    assert_eq!(boots(&named, ROUNDED), Some(true));
    // A sound the code loads itself is there when it asks; the rest follow.
    assert_eq!(boots(&named, TAP), Some(true));
    assert_eq!(boots(&named, LEVELUP), Some(false));
    assert_eq!(boots(&named, ICONS), Some(false));
}

#[test]
fn a_class_cut_short_by_a_substitution_keeps_every_effect_it_may_write() {
    let any = cooked(
        "any",
        "export const a = (kind: string) => <b class={`p-2 effect-${kind}`} />;\n",
    );
    assert_eq!(boots(&any, SPARKS), Some(true));
    assert_eq!(boots(&any, FIRE), Some(true));
    assert_eq!(boots(&any, FIRE_SHEET), Some(true));
    assert_eq!(boots(&any, ROUNDED), Some(false));
}

#[test]
fn a_game_that_draws_icons_boots_the_icon_set() {
    for (name, code) in [
        (
            "tag",
            "import { Icon } from \"@origingame/engine/ui\";\nexport const a = <Icon name=\"gift\" />;\n",
        ),
        (
            "attribute",
            "export const a = (Row: any) => <Row spentIcon=\"gift\" />;\n",
        ),
        (
            "record",
            "export const a = [{ icon: \"gift\" }];\nexport const b = <b />;\n",
        ),
    ] {
        assert_eq!(boots(&cooked(name, code), ICONS), Some(true), "{name}");
    }
}
