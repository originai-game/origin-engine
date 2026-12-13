//! `og inspect svg`: render one source at multiple resolutions. PNG sizes
//! and digests describe exactly the bytes written when --out is supplied.

use crate::action::{Action, ActionOutput, PositionalArg, ProjectCtx, Scope};
use crate::output_error::OgCliError;
use image::ImageEncoder;
use og_cook::cook::{DecodedImage, atomic_write, materials::hash, svg};
use og_core::reflect::source::schemars::{self, JsonSchema};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{collections::VecDeque, fs, io::Read};

#[derive(Clone, Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct InspectSvgReq {
    /// Uncompressed UTF-8 SVG file (up to 8 MiB). External files are not loaded.
    pub input: String,
    /// Comma-separated longest edges in pixels, e.g. 32,128,512 (default 256; up to 8 sizes, each 1..4096).
    pub sizes: Option<String>,
    /// Optional directory for the measured PNG previews, named by dimensions.
    pub out: Option<String>,
}

pub struct InspectSvgAction;

impl Action for InspectSvgAction {
    type Req = InspectSvgReq;
    type Resp = Value;

    const NAME: &'static str = "inspect.svg";
    const CLI_PATH: &'static str = "inspect svg";
    const SUMMARY: &'static str =
        "Measure SVG references, PNG sizes and enclosed transparent regions";
    const SCOPE: Scope = Scope::Author;
    const POSITIONALS: &'static [PositionalArg] = &[PositionalArg {
        field: "input",
        required: true,
        variadic: false,
    }];

    fn run(&self, ctx: &ProjectCtx, req: InspectSvgReq) -> Result<ActionOutput<Value>, OgCliError> {
        let mut sizes = Vec::new();
        for size in req.sizes.as_deref().unwrap_or("256").split(',') {
            match size.trim().parse::<u32>() {
                Ok(n @ 1..=4096) if sizes.len() < 8 && !sizes.contains(&n) => sizes.push(n),
                _ => {
                    return Err(OgCliError::new(
                        "CLI_INVALID_ARGS",
                        "--sizes expects up to 8 distinct comma-separated integers in 1..4096",
                    ));
                }
            }
        }
        const LIMIT: u64 = 8 << 20;
        let path = ctx.resolve_caller_path(&req.input);
        let mut bytes = Vec::new();
        fs::File::open(&path)
            .and_then(|f| f.take(LIMIT + 1).read_to_end(&mut bytes))
            .map_err(|e| OgCliError::new("CLI_IO_ERROR", format!("{}: {e}", path.display())))?;
        if bytes.len() as u64 > LIMIT {
            return Err(OgCliError::new("CLI_INSPECT_ERROR", "SVG exceeds 8 MiB"));
        }
        let error =
            |e: String| OgCliError::new("CLI_INSPECT_ERROR", format!("{}: {e}", path.display()));
        let source = svg::inspect(&bytes).map_err(error)?;
        let (width, height) = source.dimensions();
        let mut human = format!(
            "{}: {width}x{height}, {} bytes uncompressed SVG\n  duplicate IDs: {:?}; unresolved local references: {:?}; embedded images: {}\n",
            req.input,
            bytes.len(),
            source.duplicate_ids,
            source.unresolved_refs,
            source.embedded_images
        );
        let mut renders = Vec::new();
        let mut images = Vec::new();
        for size in sizes {
            let image = source.render(size).map_err(error)?;
            let (w, h) = (image.width, image.height);
            let mut png = Vec::new();
            image::codecs::png::PngEncoder::new(&mut png)
                .write_image(&image.rgba, w, h, image::ExtendedColorType::Rgba8)
                .map_err(|e| error(e.to_string()))?;
            let (count, regions) = enclosed(image);
            let mut row = json!({
                "width": w, "height": h, "pngBytes": png.len(), "pngSha256": hash(&png),
                "pngToSvgRatio": png.len() as f64 / bytes.len() as f64,
                "enclosedRegionCount": count, "enclosedRegions": regions,
                "regionsTruncated": count > regions.len(),
            });
            human += &format!(
                "  {w}x{h}: {} bytes PNG, {count} enclosed transparent region(s)\n",
                png.len()
            );
            if let Some(out) = &req.out {
                let file = ctx.resolve_caller_path(out).join(format!("{w}x{h}.png"));
                atomic_write(&file, &png).map_err(|e| {
                    OgCliError::new("CLI_IO_ERROR", format!("{}: {e}", file.display()))
                })?;
                row["preview"] = json!(file);
                images.push(file);
            }
            renders.push(row);
        }
        let evidence = super::evidence::receipt(
            "test",
            "inspect.svg",
            (hash(&bytes), &req.sizes),
            &renders,
            "complete",
        );
        Ok(ActionOutput::new(json!({
            "evidence":evidence,
            "ok": true, "input": req.input, "width": width, "height": height,
            "svgBytes": bytes.len(), "svgSha256": hash(&bytes), "renders": renders,
            "duplicateIds": source.duplicate_ids, "unresolvedLocalRefs": source.unresolved_refs,
            "embeddedImages": source.embedded_images,
        }))
        .with_human(human)
        .with_images(images))
    }
}

/// Flood alpha-zero components with eight neighbours. After encoding we can
/// reuse alpha as the visited bit. Count all; bound detail in raster order.
fn enclosed(mut image: DecodedImage) -> (usize, Vec<Value>) {
    let (w, h) = (image.width, image.height);
    let pixels = image.rgba.as_chunks_mut::<4>().0;
    let mut queue = VecDeque::new();
    let mut count = 0;
    let mut regions = Vec::new();
    for start in 0..w * h {
        if pixels[start as usize][3] != 0 {
            continue;
        }
        pixels[start as usize][3] = 1;
        queue.push_back(start);
        let (mut left, mut top, mut right, mut bottom) = (w, h, 0, 0);
        let mut area = 0;
        while let Some(i) = queue.pop_front() {
            let (x, y) = (i % w, i / w);
            left = left.min(x);
            top = top.min(y);
            right = right.max(x);
            bottom = bottom.max(y);
            area += 1;
            for ny in y.saturating_sub(1)..=(y + 1).min(h - 1) {
                for nx in x.saturating_sub(1)..=(x + 1).min(w - 1) {
                    let next = ny * w + nx;
                    let alpha = &mut pixels[next as usize][3];
                    if *alpha == 0 {
                        *alpha = 1;
                        queue.push_back(next);
                    }
                }
            }
        }
        if left > 0 && top > 0 && right + 1 < w && bottom + 1 < h {
            count += 1;
            if count <= 1024 {
                regions.push(json!({"area": area, "bounds": {
                    "x": left, "y": top, "width": right-left+1, "height": bottom-top+1
                }}));
            }
        }
    }
    (count, regions)
}

#[test]
fn diagonal_border_connections_and_nonzero_alpha() {
    let mut rgba = vec![1; 7 * 5 * 4];
    for (x, y) in [(0, 0), (1, 1), (2, 2), (4, 1), (5, 2), (4, 3)] {
        rgba[(y * 7 + x) * 4 + 3] = 0;
    }
    let (count, regions) = enclosed(DecodedImage {
        width: 7,
        height: 5,
        rgba,
    });
    assert_eq!(count, 1);
    assert_eq!(
        regions,
        [json!({"area": 3, "bounds": {"x": 4, "y": 1, "width": 2, "height": 3}})]
    );
}

#[test]
fn invalid_sizes_fail_before_reading_or_writing() {
    let ctx = ProjectCtx::from_env(None, false, None, true).unwrap();
    for sizes in ["0", "1,4097", "1,2,3,4,5,6,7,8,9", "32,32", "32,"] {
        let req = InspectSvgReq {
            input: "missing.svg".into(),
            sizes: Some(sizes.into()),
            out: None,
        };
        assert_eq!(
            InspectSvgAction.run(&ctx, req).unwrap_err().code,
            "CLI_INVALID_ARGS"
        );
    }
}

#[test]
fn preview_bytes_match_report() {
    let mut ctx = ProjectCtx::from_env(None, false, None, true).unwrap();
    ctx.caller_cwd = std::env::temp_dir().join(format!("og-svg-{}", std::process::id()));
    fs::create_dir(&ctx.caller_cwd).unwrap();
    let source = br#"<svg xmlns="http://www.w3.org/2000/svg" width="8" height="4"><path fill-rule="evenodd" d="M0 0H8V4H0Z M1 1H7V3H1Z"/></svg>"#;
    fs::write(ctx.caller_cwd.join("ring.svg"), source).unwrap();
    let result = InspectSvgAction
        .run(
            &ctx,
            InspectSvgReq {
                input: "ring.svg".into(),
                sizes: Some("8,16".into()),
                out: Some("out".into()),
            },
        )
        .unwrap();
    let previews = result
        .images
        .iter()
        .map(|p| fs::read(p).unwrap())
        .collect::<Vec<_>>();
    fs::remove_dir_all(&ctx.caller_cwd).unwrap();
    assert_eq!(result.data["svgBytes"], source.len());
    assert_eq!(result.data["svgSha256"], hash(source));
    assert_eq!(previews.len(), 2);
    for (i, png) in previews.iter().enumerate() {
        let row = &result.data["renders"][i];
        assert_eq!(row["pngBytes"], png.len());
        assert_eq!(row["pngSha256"], hash(png));
        let scale = i as u32 + 1;
        assert_eq!(
            image::load_from_memory(png)
                .unwrap()
                .into_rgba8()
                .dimensions(),
            (8 * scale, 4 * scale)
        );
        assert_eq!(row["enclosedRegions"][0]["area"], 12 * scale * scale);
    }
}
