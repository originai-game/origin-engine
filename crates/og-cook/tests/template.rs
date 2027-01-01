//! The cook end to end on the project template
//! (`tests/fixtures/cook-assets/assets`): its determinism, and what it
//! writes loading back as authored.
//!
//! Ways this could fail, and the test that catches each:
//! - output bytes depend on thread scheduling, map order, timestamps or
//!   uninitialised padding → `every_thread_count_cooks_the_same_bytes`
//!   (cooks of a small template on 1, 2 and 8 threads, three at a time);
//! - QOA, font and scene compilation produce data the loaders cannot read
//!   or that means something else → `sounds_fonts_and_scenes_load_as_authored`;
//! - a sound's takes are the same sound, change the sound itself, ignore
//!   `spread` or are dropped by a publish → `a_sound_declaration_cooks_its_takes`.

use og_cook::cook::{CookOptions, TextureOptions, cook_project};
use og_cook::runtime::Bundle;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[path = "template/behaviours.rs"]
mod behaviours;
#[path = "template/clothes.rs"]
mod clothes;
#[path = "template/delivery.rs"]
mod delivery;
#[path = "template/districts.rs"]
mod districts;
#[path = "template/flipbooks.rs"]
mod flipbooks;
#[path = "template/font_packs.rs"]
mod font_packs;
#[path = "template/imports.rs"]
mod imports;
#[path = "template/levels.rs"]
mod levels;
#[path = "template/lightmaps.rs"]
mod lightmaps;
#[path = "template/locales.rs"]
mod locales;
#[path = "template/motion.rs"]
mod motion;
#[path = "template/navigation.rs"]
mod navigation;
#[path = "template/pixel_effects.rs"]
mod pixel_effects;
#[path = "template/places.rs"]
mod places;
#[path = "template/rigs.rs"]
mod rigs;
#[path = "template/skeletons.rs"]
mod skeletons;
#[path = "template/skin.rs"]
mod skin;
#[path = "template/sounds.rs"]
mod sounds;
#[path = "template/stories.rs"]
mod stories;
#[path = "template/tables.rs"]
mod tables;
#[path = "template/terrains.rs"]
mod terrains;
#[path = "template/tilesets.rs"]
mod tilesets;

/// `tests/fixtures/cook-assets/assets`: what the template ships.
fn template_assets() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/cook-assets/assets")
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap() {
        let e = e.unwrap();
        let dst = to.join(e.file_name());
        if e.file_type().unwrap().is_dir() {
            copy_dir(&e.path(), &dst);
        } else {
            std::fs::copy(e.path(), dst).unwrap();
        }
    }
}

fn files(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    fn walk(base: &Path, dir: &Path, out: &mut BTreeMap<String, Vec<u8>>) {
        for e in std::fs::read_dir(dir).unwrap() {
            let e = e.unwrap();
            if e.file_type().unwrap().is_dir() {
                walk(base, &e.path(), out);
            } else {
                let rel = e
                    .path()
                    .strip_prefix(base)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/");
                out.insert(rel, std::fs::read(e.path()).unwrap());
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(dir, dir, &mut out);
    out
}

/// What differs between two `cooked/` trees, one line per difference: a
/// file on one side only, a blob's bytes (its size and first differing
/// Every differing file under `cooked/` (cooked/ holds only deterministic .ogb
/// blobs and bundle.ogb; cook times live under .og/cook/times.ogb).
fn differences(a: &BTreeMap<String, Vec<u8>>, b: &BTreeMap<String, Vec<u8>>) -> Vec<String> {
    let mut out = Vec::new();
    for k in a.keys().filter(|k| !b.contains_key(*k)) {
        out.push(format!("cooked/{k}: only in the first cook"));
    }
    for k in b.keys().filter(|k| !a.contains_key(*k)) {
        out.push(format!("cooked/{k}: only in the second cook"));
    }
    for (k, x) in a {
        let Some(y) = b.get(k) else { continue };
        if x != y {
            let at = x.iter().zip(y).position(|(p, q)| p != q);
            out.push(format!(
                "cooked/{k}: {} against {} bytes, first difference at {}",
                x.len(),
                y.len(),
                at.map_or("the end of the shorter".to_string(), |i| format!(
                    "byte {i}"
                ))
            ));
        }
    }
    out
}

/// The template made small enough to cook thirty times: as the template
/// ships (without the fixture's trickster.glb, whose three 1024² textures
/// are most of a cook; its scene entity is the walker), the two standalone
/// textures cut to 128². Every kind of output and both texture encoders
/// remain.
fn small_template(root: &Path) {
    copy_dir(&template_assets(), &root.join("assets"));
    copy_dir(
        &template_assets().with_file_name("content"),
        &root.join("content"),
    );
    let assets = root.join("assets");
    for t in ["textures/stone.png", "textures/stone_n.png"] {
        let img = image::open(assets.join(t)).unwrap();
        img.resize_exact(128, 128, image::imageops::FilterType::Triangle)
            .save(assets.join(t))
            .unwrap();
    }
}

/// Cooks of one project on one, two and eight threads, the three series
/// at once (so every cook shares the machine with two others and its
/// pool's schedule moves from run to run): every file each writes is the
/// first one-thread cook's bytes, the cook times masked (`differences`).
/// One run a thread count in the quick and functional lanes; ten under
/// `--all` (`OG_GATE_ALL`), whose repeats hunt a race that
/// one schedule may miss (the owner, 2026-11-06: 31 cooks were the gate's
/// slowest test).
#[test]
fn every_thread_count_cooks_the_same_bytes() {
    let base = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("og-cook/threads");
    let _ = std::fs::remove_dir_all(&base);
    let source = base.join("source");
    small_template(&source);
    let cook = |dir: &Path, threads: usize| {
        let _ = std::fs::remove_dir_all(dir);
        crate::init_project(dir);
        copy_dir(&source.join("assets"), &dir.join("assets"));
        copy_dir(&source.join("content"), &dir.join("content"));
        let options = CookOptions {
            threads,
            ..Default::default()
        };
        let report = cook_project(dir, &options).unwrap();
        assert!(report.ok(), "{threads} threads: {:?}", report.errors());
        files(&dir.join("cooked"))
    };
    let reference = cook(&base.join("reference"), 1);
    assert!(!reference.is_empty());
    let runs = if matches!(std::env::var("OG_GATE_ALL").as_deref(), Ok("1")) {
        2
    } else {
        1
    };
    let failures: Vec<String> = std::thread::scope(|s| {
        let series: Vec<_> = [1usize, 2, 8]
            .into_iter()
            .map(|threads| {
                let (base, reference, cook, runs) = (&base, &reference, &cook, runs);
                s.spawn(move || {
                    let mut out = Vec::new();
                    for run in 0..runs {
                        let dir = base.join(format!("t{threads}-{run}"));
                        let got = cook(&dir, threads);
                        for d in differences(reference, &got) {
                            out.push(format!("{threads} threads, run {run}: {d}"));
                        }
                        let _ = std::fs::remove_dir_all(&dir);
                    }
                    out
                })
            })
            .collect();
        series.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    assert!(
        failures.is_empty(),
        "cooks differ from the first one-thread cook:\n{}",
        failures.join("\n")
    );
}

#[test]
fn sounds_fonts_and_scenes_load_as_authored() {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("og-cook/template");
    let _ = std::fs::remove_dir_all(&root);
    crate::init_project(&root);
    copy_dir(&template_assets(), &root.join("assets"));
    copy_dir(
        &template_assets().with_file_name("content"),
        &root.join("content"),
    );
    crate::declare_import(&root, "audio/recording", "sound", "assets/audio/blip.wav");
    let report = cook_project(&root, &CookOptions::default()).unwrap();
    assert!(report.ok(), "{:?}", report.errors());
    let b = Bundle::open(&root.join("cooked")).expect("the manifest loads");
    // Sound: QOA decodes to the WAV's length and stays close to it.
    let s = b.load_sound("base/audio/recording").unwrap();
    let pcm = s.decode().unwrap();
    let mut wav = hound::WavReader::open(template_assets().join("audio/blip.wav")).unwrap();
    let src: Vec<i16> = wav.samples::<i16>().map(Result::unwrap).collect();
    assert_eq!((pcm.channels, pcm.sample_rate), (1, 44100));
    assert_eq!(pcm.samples.len(), src.len());
    let (mut sig, mut err) = (0.0f64, 0.0f64);
    for (a, b) in src.iter().zip(&pcm.samples) {
        sig += (*a as f64).powi(2);
        err += (*a as f64 - *b as f64).powi(2);
    }
    let snr = 10.0 * (sig / err).log10();
    assert!(snr > 20.0, "QOA SNR {snr:.1} dB");

    // Font: the subset with its metrics; no atlas.
    let f = b.load_font("base/fonts/NotoSansSC-Regular-subset").unwrap();
    assert!(f.pages.is_empty() && f.glyphs.is_empty() && f.kerning.is_empty());
    assert!(f.meta.ascender > 0.5 && f.meta.descender < 0.0);

    // Locale data and compiled ICU arguments survive the native blob boundary.
    use og_i18n::BundleStrings;
    let bytes = b.read("base/strings/en").unwrap();
    let strings = b.strings("base/strings/en", &bytes).unwrap();
    assert_eq!(strings.locale, "en");
    assert!(strings.base && strings.fallback.is_none());
    assert_eq!(strings.direction, og_i18n::Direction::Ltr);
    assert_eq!(strings.entries["menu.title"].0, "Origin Engine");
    assert_eq!(strings.entries["menu.spinning"].1.arguments(), ["speed"]);

    // Scene: entities, nesting, model instances and the Transform table.
    let scene = b.load_scene("base/scenes/main").unwrap();
    assert_eq!(scene.name, "Main");
    let names: Vec<&str> = scene.entities.iter().map(|e| e.name.as_str()).collect();
    assert_eq!(names, ["ground", "dropship", "trickster", "marker"]);
    assert_eq!(scene.entities[3].parent, Some(2));
    assert_eq!(
        scene.entities[1].instance.as_deref(),
        Some("base/models/dropship")
    );
    let t = scene
        .components
        .iter()
        .find(|c| c.name == "og.Transform")
        .unwrap();
    assert!(!t.inferred);
    let fields: Vec<&str> = t.schema.fields.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(fields, ["position", "quaternion", "scale"]);
    let marker = t.get(3).unwrap();
    let f32s: Vec<f32> = marker
        .as_chunks::<4>()
        .0
        .iter()
        .map(|c| f32::from_le_bytes(*c))
        .collect();
    assert_eq!(f32s, [0.0, 2.2, 0.0, 0.0, 0.0, 0.0, 1.0, 0.25, 0.25, 0.25]);
}
