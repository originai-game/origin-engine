use super::*;

#[test]
fn publish_keeps_computed_locale_family_without_retaining_other_tables() {
    let root = crate::temp::TempDir::new("locale-prefix");
    crate::init_project(&root);
    std::fs::create_dir_all(root.join("content/strings")).unwrap();
    for (id, locale) in [("game.en", "en"), ("game.zh-CN", "zh-CN"), ("other", "fr")] {
        std::fs::write(root.join(format!("content/strings/{id}.ts")), format!(
            "import {{file}} from '@origingame/engine/author'; export default file.strings({{locale:'{locale}',entries:{{start:'Start'}}}});"
        )).unwrap();
    }
    std::fs::write(root.join("src/main.ts"),
        "import {og as engine} from '@origingame/engine'; export const start = (w, lang) => engine.i18n.load(w, `base/strings/game.${lang}`);").unwrap();
    let mut options = CookOptions::default();
    options.code.files.push(root.join("src/main.ts"));
    let report = cook_project(&root, &options).unwrap();
    assert!(report.ok(), "{:?}", report.errors());
    let bundle = Bundle::open(&root.join("cooked")).unwrap();
    let index = og_cook::cook::assets::Index::read(&root).unwrap();
    let plan = index.publish_plan(bundle.manifest());
    let omitted = |id: &str| plan.omitted.iter().any(|row| row.id == id);
    assert!(!omitted("base/strings/game.en"));
    assert!(!omitted("base/strings/game.zh-CN"));
    assert!(omitted("base/strings/other"));
}

/// Typed locale input reaches the native reader with ICU, metadata and ordered
/// physical font IDs intact, including warm-helper invalidation and refusals.
#[test]
fn typed_locales_preserve_messages_and_resolve_font_chains() {
    use og_i18n::{Arg, BundleStrings, Direction};
    let root = crate::temp::TempDir::new("typed-locales");
    crate::init_project(&root);
    let write = |file: &str, text: &str| {
        let path = root.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };
    std::fs::create_dir_all(root.join("assets/fonts")).unwrap();
    for name in ["first", "second"] {
        std::fs::copy(
            template_assets().join("fonts/NotoSansSC-Regular-subset.ttf"),
            root.join(format!("assets/fonts/{name}.ttf")),
        )
        .unwrap();
        crate::declare_import(
            &root,
            &format!("fonts/{name}"),
            "font",
            &format!("assets/fonts/{name}.ttf"),
        );
    }
    write(
        "lib/messages.ts",
        "export const greeting = '北の{name} — مرحبًا';",
    );
    let declaration = "import {file,ref} from '@origingame/engine/author';\nimport {greeting} from '../../lib/messages.ts';\nexport default file.strings({locale:'ar_eg',fallback:'en_us',base:true,direction:'rtl',fonts:[ref('base/fonts/second'),ref('base/fonts/first')],entries:{hello:greeting,coins:'{n, plural, =0 {None} other {# coins}}'}});";
    write("content/strings/labels.ts", declaration);
    let options = CookOptions::default();
    let mut previous = None;
    for _ in 0..2 {
        let report = cook_project(&root, &options).unwrap();
        assert!(report.ok(), "{:?}", report.errors());
        let bundle = Bundle::open(&root.join("cooked")).unwrap();
        let font = bundle.load_font("base/fonts/first").unwrap();
        use skrifa::MetadataProvider;
        let face = skrifa::FontRef::from_index(font.file.as_deref().unwrap(), 0).unwrap();
        let cmap = face.charmap();
        assert!(cmap.map('北').is_some() && cmap.map('南').is_none());
        let bytes = bundle.read("base/strings/labels").unwrap();
        let table = bundle.strings("base/strings/labels", &bytes).unwrap();
        assert_eq!(
            (
                table.locale.as_str(),
                table.fallback.as_deref(),
                table.base,
                table.direction
            ),
            ("ar-EG", Some("en-US"), true, Direction::Rtl)
        );
        assert_eq!(table.fonts, ["base/fonts/second", "base/fonts/first"]);
        assert_eq!(table.entries["hello"].0, "北の{name} — مرحبًا");
        assert_eq!(
            table.entries["coins"]
                .1
                .format("en", &BTreeMap::from([("n".into(), Arg::Num(3.0))])),
            "3 coins"
        );
        if let Some(previous) = &previous {
            assert_eq!(previous, &bytes.to_vec());
        }
        previous = Some(bytes.to_vec());
    }
    write("lib/messages.ts", "export const greeting = 'New {name}';");
    let report = cook_project(&root, &options).unwrap();
    assert!(report.ok(), "{:?}", report.errors());
    let bundle = Bundle::open(&root.join("cooked")).unwrap();
    let bytes = bundle.read("base/strings/labels").unwrap();
    assert_ne!(previous.unwrap(), bytes.to_vec());
    assert_eq!(
        bundle
            .strings("base/strings/labels", &bytes)
            .unwrap()
            .entries["hello"]
            .0,
        "New {name}"
    );
    for (from, to, expected) in [
        ("base/fonts/second", "base/missing", "base/missing"),
        ("base/fonts/second", "base/strings/labels", "font"),
        ("ar_eg", "bad tag", "locale"),
        ("# coins", "{bad", "coins"),
    ] {
        write("content/strings/labels.ts", &declaration.replace(from, to));
        let error = match cook_project(&root, &options) {
            Err(e) => e.to_string(),
            Ok(r) => r.errors().join("\n"),
        };
        assert!(
            error.contains(expected) && error.contains("content/strings/labels.ts:3"),
            "{error}"
        );
    }
    write("content/strings/labels.ts", declaration);
    write(
        "assets/old.ogt",
        "type strings\n---\nlocale \"en\"\nstring \"hello\" \"Old\"\n",
    );
    assert!(!cook_project(&root, &options).unwrap().ok());
}
