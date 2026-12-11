use super::*;

/// `variants` cooks takes of one sound beside it: the sound itself is the
/// declared one, every take differs, `spread` says by how much, and a
/// publish keeps the takes of a sound it keeps. A noise layer is white
/// unless it names a rate.
#[test]
fn a_sound_declaration_cooks_its_takes() {
    let root = crate::temp::TempDir::new("sound-takes");
    crate::init_project(&root);
    let write = |file: &str, fields: &str| {
        let path = root.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(
            path,
            format!(
                "import {{file}} from '@origingame/engine/author';export default file.sfx({{{fields}layers:[{{wave:'noise',lowpass:2400,q:2,attack:0.001,decay:0.09}},{{wave:'sine',freq:180,freqEnd:90,decay:0.12}}]}});"
            ),
        )
        .unwrap();
    };
    write("content/one.ts", "");
    write("content/step.ts", "variants:4,");
    write("content/tight.ts", "variants:4,spread:0,");
    // A noise layer with no rate is white noise, not the oscillators' 440 Hz.
    for (name, freq) in [
        ("hiss", ""),
        ("white", "freq:48000,"),
        ("rumble", "freq:440,"),
    ] {
        std::fs::write(
            root.join(format!("content/{name}.ts")),
            format!(
                "import {{file}} from '@origingame/engine/author';export default file.sfx({{layers:[{{wave:'noise',{freq}lowpass:2400,decay:0.09}}]}});"
            ),
        )
        .unwrap();
    }
    let report = cook_project(&root, &CookOptions::default()).unwrap();
    assert!(report.ok(), "{:?}", report.errors());
    let bundle = Bundle::open(&root.join("cooked")).unwrap();
    let pcm = |id: &str| bundle.load_sound(id).unwrap().decode().unwrap().samples;
    let one = pcm("base/one");
    for sound in ["base/step", "base/tight"] {
        // Asking for takes leaves the sound itself as declared.
        assert_eq!(pcm(sound), one, "{sound}");
        assert!(bundle.read(&format!("{sound}#4")).is_err());
        let takes: Vec<_> = (0..4)
            .map(|n| pcm(&og_cook::runtime::take_id(sound, n)))
            .collect();
        for (i, a) in takes.iter().enumerate() {
            for b in &takes[i + 1..] {
                assert_ne!(a, b, "{sound}");
            }
        }
        // A take's decay moves with the spread, and with it the length.
        let lengths = takes.iter().filter(|t| t.len() != one.len()).count();
        assert_eq!(lengths > 0, sound == "base/step", "{sound}");
    }
    assert!(bundle.read("base/one#1").is_err());
    assert_eq!(pcm("base/hiss"), pcm("base/white"));
    assert_ne!(pcm("base/hiss"), pcm("base/rumble"));
    let index = og_cook::cook::assets::Index::read(&root).unwrap();
    let refs = |id: &str| &index.assets.iter().find(|a| a.id == id).unwrap().refs;
    assert_eq!(
        refs("base/step").iter().collect::<Vec<_>>(),
        ["base/step#1", "base/step#2", "base/step#3"]
    );
    assert!(refs("base/one").is_empty());

    write("content/many.ts", "variants:9,");
    let refused = cook_project(&root, &CookOptions::default()).unwrap_err();
    assert!(refused.to_string().contains("/variants"), "{refused}");
}
