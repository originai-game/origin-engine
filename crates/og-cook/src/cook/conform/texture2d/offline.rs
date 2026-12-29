//! Explicit, single-sprite PNG export. Use the same checked project look
//! and cell processor as cook, without modifying any project sources.

use super::{Art, Role, decode_rgba, look, run};
use crate::cook::{
    pipeline::author, source_index, source_project, source_schemas::procedural::LookBase,
};
use std::path::Path;

pub struct PaintedSprite {
    pub png: Vec<u8>,
    pub width: u32,
    pub height: u32,
    pub pixel: bool,
    pub steps: Vec<String>,
}

impl PaintedSprite {
    /// An ordinary typed import. No sidecar or special PNG marker.
    pub fn declaration(&self, source: &str) -> String {
        let input = serde_json::json!({
            "kind": "texture",
            "source": source,
            "usage": if self.pixel { "pixel" } else { "color" },
            "conform": {"kind": "off"}
        });
        format!(
            "import {{ file }} from \"@origingame/engine/author\";\nexport default file.import({input});\n"
        )
    }
}

/// Bake a whole sprite, not a sheet. The PNG carries final colours, not
/// palette indices. Import with `conform: { kind: "off" }` and pixel usage
/// for a pixel grid or palette, just as the automatic pass would encode it.
pub fn paint_sprite(root: &Path, bytes: &[u8]) -> Result<PaintedSprite, String> {
    let project = source_project::Project::open(root).map_err(|e| e.to_string())?;
    let id = match project
        .input
        .look
        .as_ref()
        .ok_or("project.ts needs a look")?
    {
        LookBase::Preset(name) => format!("@looks/{name}"),
        LookBase::Asset(reference) => reference.id.clone(),
    };
    let index = source_index::Index::open(root, &project).map_err(|e| e.to_string())?;
    let (_, sources) = author::looks(root, &project, &index).map_err(|e| e.0)?;
    let source = sources
        .iter()
        .find(|s| s.rel == id)
        .ok_or_else(|| format!("missing look {id}"))?;
    let assets = root.join("assets");
    let full = look::flattened(source, &assets, &|name| {
        look::builtin(name).is_some()
            || og_author::source_path::checked(root, &format!("assets/{name}"))
                .is_ok_and(|p| p.is_file())
    })?;
    let art = Art::for_bake(&full, &look::contract_from(&full), &assets)?
        .ok_or_else(|| format!("{id} has no 2D paint, pixels, palette or line settings"))?;
    if art.rotation_steps >= 2 {
        return Err("a prerotated sheet needs automatic conformance, not a single PNG".into());
    }
    if crate::cook::image_orientation(bytes) != 1 {
        return Err("apply EXIF orientation before painting a sprite".into());
    }
    let done = run(&art, &decode_rgba(bytes)?, &Role::Sprite, None);
    Ok(PaintedSprite {
        png: done.image.png(),
        width: done.image.w,
        height: done.image.h,
        pixel: done.pixel,
        steps: done.what,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cook::conform_core::texture2d::Rgba;
    use std::fs;

    const WASH: &str = r##"{ Stylise: { paintRadius: 3.5, paintAnisotropy: 0.65, paintEdgeDarkening: 0.35, paintBleed: 0.25,
        paintStrokes: 0.3, paintCanvas: ref("@canvas/linen.png"), paintCanvasStrength: 0.42, watercolorEdgeDarkening: 0.55,
        watercolorGranulation: 0.42, watercolorTurbulence: 0.3, watercolorDryBrush: 0.22, watercolorWobble: 1.1,
        watercolorDilution: 0.32, watercolorPaper: "#f7f1e3" }, ArtPalette: { maxColors: 48, rampSteps: 5 } }"##;

    fn project(look: &str) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::create_dir(root.join("src")).unwrap();
        fs::create_dir(root.join("content")).unwrap();
        fs::write(root.join("src/main.ts"), "export {};").unwrap();
        fs::write(root.join("og-project.json"), r#"{"engine":"0.1.1"}"#).unwrap();
        fs::write(
            root.join("project.ts"),
            r#"import { defineProject, ref } from "@origingame/engine/author";
export default defineProject({ name: "Paint", id: "paint", entry: "src/main.ts", look: ref("base/look") });"#,
        )
        .unwrap();
        fs::write(
            root.join("content/look.ts"),
            format!(
                "import {{ file, ref }} from \"@origingame/engine/author\";\nexport default file.look({look});"
            ),
        )
        .unwrap();
        dir
    }

    #[test]
    fn watercolor_keeps_soft_edges_without_hidden_colour_bleed() {
        let dir = project(WASH);
        let mut src = Rgba::new(13, 11);
        for (i, p) in src.px.iter_mut().enumerate() {
            *p = [
                i as u8,
                120,
                80,
                match i % 13 {
                    0 => 0,
                    1 => 90,
                    _ => 255,
                },
            ];
        }
        let bake = |src: &Rgba| {
            let output = paint_sprite(dir.path(), &src.png()).unwrap();
            assert_eq!((output.width, output.height), (src.w, src.h));
            decode_rgba(&output.png).unwrap()
        };
        let first = bake(&src);
        for p in src.px.iter_mut().filter(|p| p[3] == 0) {
            *p = [255, 0, 255, 0];
        }
        let second = bake(&src);
        let mut colors = std::collections::BTreeSet::new();
        for ((p, a), b) in src.px.iter().zip(first.px).zip(second.px) {
            assert_eq!((a[3], b[3]), (p[3], p[3]));
            if p[3] != 0 {
                assert_eq!(a, b);
                colors.insert([a[0], a[1], a[2]]);
            }
        }
        assert!((1..=48).contains(&colors.len()));
    }

    #[test]
    fn typed_import_skips_the_second_pass() {
        use crate::cook::{ConformAction, imports};
        let dir = project(WASH);
        let root = dir.path();
        let mut src = Rgba::new(3, 3);
        src.px[4] = [80, 90, 100, 127];
        let result = paint_sprite(root, &src.png()).unwrap();
        assert_ne!(decode_rgba(&result.png).unwrap().px[4], src.px[4]);
        fs::create_dir(root.join("assets")).unwrap();
        fs::write(root.join("assets/paint.png"), &result.png).unwrap();
        fs::write(
            root.join("content/paint.ts"),
            result.declaration("assets/paint.png"),
        )
        .unwrap();
        let project = source_project::Project::open(root).unwrap();
        let index = source_index::Index::open(root, &project).unwrap();
        let (_, mut sources) = author::looks(root, &project, &index).unwrap();
        let assets = root.join("assets");
        let full =
            look::flattened(&sources[0], &assets, &|id| look::builtin(id).is_some()).unwrap();
        let contract = (sources[0].rel.clone(), look::contract_from(&full));
        imports::prepare(
            root,
            &project,
            &index,
            &mut sources,
            &mut Default::default(),
        )
        .unwrap();
        let known = look::builtin_files(&full)
            .into_iter()
            .map(|(id, _)| id.to_owned())
            .collect();
        let (entries, _) = super::super::conform(
            &Default::default(),
            crate::look::Profile::TwoD,
            &assets,
            &mut sources,
            &known,
            Some(&contract),
        )
        .unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].action, ConformAction::Off);
        assert!(sources[1].conformed.is_none());
        assert_eq!(sources[1].bytes, result.png);
    }

    #[test]
    fn pixel_art_uses_the_grid_and_only_the_named_palette() {
        let dir = project(
            r#"{ ArtPalette: { colors: ref("@palettes/lcd2.hex"), strict: true, dither: "bayer4" },
                ArtPixels: { unit: 16, logicalHeight: 180, spriteSizes: [16, 32], rotation: "nearest", snap: true } }"#,
        );
        let src = Rgba {
            w: 64,
            h: 32,
            px: vec![[120, 80, 255, 255]; 64 * 32],
        };
        let output = paint_sprite(dir.path(), &src.png()).unwrap();
        assert!(output.pixel);
        let img = decode_rgba(&output.png).unwrap();
        assert_eq!((img.w, img.h), (16, 8));
        let (id, bytes) = look::builtin("@palettes/lcd2.hex").unwrap();
        let palette = crate::look::parse_palette(id, std::str::from_utf8(bytes).unwrap()).unwrap();
        assert!(
            img.px
                .iter()
                .all(|p| p[3] == 255 && palette.contains(&[p[0], p[1], p[2]]))
        );
    }
}
