//! Pack ordered horizontal PNG slices without filtering or trimming. The texture
//! declaration is for drawing the atlas; geometry needs the original RGBA8, not
//! the cooked texture's (possibly compressed) texels.

use super::authoring::{commit, paths};
use crate::action::{Action, ActionOutput, PositionalArg, ProjectCtx};
use crate::output_error::OgCliError;
use image::codecs::png::{PngDecoder, PngEncoder};
use image::{DynamicImage, ImageDecoder, ImageEncoder, Rgba, RgbaImage};
use og_author::source_transaction::{self as transaction, Plan};
use og_cook::cook::source_project;
use og_core::reflect::source::schemars::{self, JsonSchema};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{fs::File, io::BufReader, path::Path};

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ImportSpriteStackReq {
    /// New texture ID, e.g. base/props/tree.
    id: String,
    /// Equal-size sRGB PNGs, bottom to top (+Y). Right is +X, down is +Z; only alpha zero is empty.
    slices: Vec<String>,
    /// Cells per row (default ceil(sqrt(layers))). Top-left first, no gutters; spare cells are transparent.
    columns: Option<u32>,
    /// Replace existing outputs. Otherwise the import fails if any output exists.
    #[serde(default)]
    force: bool,
}

pub struct ImportSpriteStackAction;

impl Action for ImportSpriteStackAction {
    type Req = ImportSpriteStackReq;
    type Resp = Value;
    const NAME: &'static str = "import.sprite-stack";
    const CLI_PATH: &'static str = "import sprite-stack";
    const SUMMARY: &'static str = "Pack equal sRGB PNGs bottom to top into a texture, .rgba, spriteStackGeometry TS input and isometric preview. Example: og import sprite-stack base/tree trunk.png crown.png";
    const POSITIONALS: &'static [PositionalArg] = &[
        PositionalArg {
            field: "id",
            required: true,
            variadic: false,
        },
        PositionalArg {
            field: "slices",
            required: true,
            variadic: true,
        },
    ];

    fn run(&self, ctx: &ProjectCtx, req: Self::Req) -> Result<ActionOutput<Value>, OgCliError> {
        let root = ctx.require_root()?;
        let project = source_project::Project::open(root).map_err(error)?;
        let content = paths::content_file(&project, &req.id).map_err(error)?;
        let (module, stem) = req.id.split_once('/').expect("validated content ID");
        let local = format!("assets/{stem}");
        let prefix = match project.modules[module].root.as_str() {
            "" => local.clone(),
            dir => format!("{dir}/{local}"),
        };
        let atlas = format!("{prefix}.png");
        let raw = format!("{prefix}.rgba");
        let descriptor = format!("{prefix}.ts");
        let preview = format!("{prefix}.preview.png");
        let stack = pack(ctx, &req)?;
        let dims = json!({"width":stack.atlas.width(), "height":stack.atlas.height(),
            "cellWidth":stack.w, "cellHeight":stack.h, "layers":req.slices.len()});
        let declaration = format!(
            "import {{ file }} from '@origingame/engine/author';\nexport default file.import({{ kind: 'texture', usage: 'pixel', source: {} }});\n",
            json!(format!("{local}.png"))
        );
        let mut plan = Plan::new();
        for (file, bytes) in [
            (&content, declaration.into_bytes()),
            (&atlas, png(&stack.atlas)?),
            (&preview, png(&stack.preview)?),
            (&descriptor, module_source(&dims, &stack.atlas).into_bytes()),
            (&raw, stack.atlas.into_raw()),
        ] {
            transaction::put(&mut plan, root, file, Some(bytes), req.force).map_err(error)?;
        }
        if !ctx.dry_run {
            commit::commit(root, &plan, false)
                .map_err(|e| error(e.message).with_context(json!({"diagnostics":e.diagnostics})))?;
        }
        let entry = Path::new(&project.input.entry);
        let import = paths::relative(
            entry.parent().unwrap_or(Path::new("")),
            Path::new(&descriptor),
        );
        let example = format!(
            "import stack from {};\nog.render.spriteStackGeometry(world, stack);",
            json!(import)
        );
        let human = format!(
            "{}{}: {} layers ({}x{}), {} solid pixels\n  {atlas}, {raw}, {content}, {descriptor}\n  Preview: {preview}\n{example}\n",
            if ctx.dry_run { "Dry run: " } else { "" },
            req.id,
            req.slices.len(),
            stack.w,
            stack.h,
            stack.solid
        );
        let mut out = ActionOutput::new(json!({"ok":true,"dryRun":ctx.dry_run,"id":req.id,
            "atlas":atlas,"rgba":raw,"descriptor":descriptor,"content":content,"preview":preview,
            "geometry":dims,"solidPixels":stack.solid,"example":example}))
        .with_human(human);
        if !ctx.dry_run {
            out = out.with_images([root.join(preview), root.join(atlas)]);
        }
        Ok(out)
    }
}

fn error(e: impl ToString) -> OgCliError {
    OgCliError::new("CLI_SOURCE_ERROR", e.to_string())
}

fn png(img: &RgbaImage) -> Result<Vec<u8>, OgCliError> {
    let mut bytes = Vec::new();
    PngEncoder::new(&mut bytes)
        .write_image(
            img,
            img.width(),
            img.height(),
            image::ExtendedColorType::Rgba8,
        )
        .map_err(error)?;
    Ok(bytes)
}

// Six bytes per run (big-endian count and straight RGBA) are exactly eight
// base64 characters. Decode in pairs of 24-bit words, without a host's atob.
fn module_source(dims: &Value, bytes: &[u8]) -> String {
    let mut runs = Vec::new();
    for same in bytes.as_chunks::<4>().0.chunk_by(|a, b| a == b) {
        for run in same.chunks(u16::MAX as usize) {
            runs.extend_from_slice(&(run.len() as u16).to_be_bytes());
            runs.extend_from_slice(&run[0]);
        }
    }
    let encoded = og_core::base64::encode(&runs);
    format!(
        r#"// Generated by og import sprite-stack. Bottom centre; +X right, +Z down, +Y up.
function unpack(data: string): Uint8Array {{
  const alphabet = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/';
  const rgba = new Uint8Array({});
  let at = 0;
  for (let i = 0; i < data.length; i += 8) {{
    let head = 0, tail = 0;
    for (let j = 0; j < 4; j++) {{
      head = (head << 6) | alphabet.indexOf(data.charAt(i + j));
      tail = (tail << 6) | alphabet.indexOf(data.charAt(i + j + 4));
    }}
    const end = at + (head >>> 8) * 4;
    if ((head & 255) === 0 && tail === 0) at = end;
    while (at < end) {{
      rgba[at++] = head & 255;
      rgba[at++] = tail >>> 16;
      rgba[at++] = (tail >>> 8) & 255;
      rgba[at++] = tail & 255;
    }}
  }}
  return rgba;
}}
export default {{ ...{dims}, rgba: unpack('{encoded}') }};
"#,
        bytes.len()
    )
}

struct Stack {
    w: u32,
    h: u32,
    atlas: RgbaImage,
    preview: RgbaImage,
    solid: u32,
}

fn pack(ctx: &ProjectCtx, req: &ImportSpriteStackReq) -> Result<Stack, OgCliError> {
    let layers = req.slices.len();
    if !(1..=1024).contains(&layers) {
        return Err(error("expected 1 to 1024 PNG slices"));
    }
    let layers = layers as u32;
    let cols = req.columns.unwrap_or_else(|| (layers - 1).isqrt() + 1);
    if !(1..=layers).contains(&cols) {
        return Err(error(format!("--columns must be in 1..={layers}")));
    }
    let mut stack = None;
    for (i, name) in req.slices.iter().enumerate() {
        let path = ctx.resolve_caller_path(name);
        let file = File::open(&path).map_err(|e| error(format!("{name}: {e}")))?;
        let mut limits = image::Limits::default();
        limits.max_image_width = Some(1024);
        limits.max_image_height = Some(1024);
        let invalid = |e: image::ImageError| {
            error(format!("{name}: expected a still PNG up to 1024x1024: {e}"))
        };
        let decoder = PngDecoder::with_limits(BufReader::new(file), limits).map_err(invalid)?;
        if decoder.is_apng().map_err(invalid)? {
            return Err(error(format!("{name}: supply one still PNG per layer")));
        }
        let (w, h) = decoder.dimensions();
        let (width, height) = (w * cols, h * layers.div_ceil(cols));
        if u64::from(width) * u64::from(height) > 4_194_304 || width.max(height) > 8192 {
            return Err(error(
                "atlas exceeds 4 Mi pixels or 8192 per side; reduce dimensions or change --columns",
            ));
        }
        let s = stack.get_or_insert_with(|| Stack {
            w,
            h,
            atlas: RgbaImage::new(width, height),
            preview: RgbaImage::new(2 * (w + h), w + h + layers * 2),
            solid: 0,
        });
        if (w, h) != (s.w, s.h) {
            return Err(error(format!(
                "{name}: {w}x{h}, expected {}x{} like {}",
                s.w, s.h, req.slices[0]
            )));
        }
        let slice = DynamicImage::from_decoder(decoder)
            .map_err(invalid)?
            .into_rgba8();
        let y = i as u32;
        image::imageops::replace(
            &mut s.atlas,
            &slice,
            i64::from(y % cols * w),
            i64::from(y / cols * h),
        );
        // Painter order from -X,-Z,-Y towards the camera. Each solid voxel
        // stamps a top diamond and two shaded sides on an integer 2:1 grid.
        for (x, z, &Rgba([r, g, b, a])) in slice.enumerate_pixels() {
            if a == 0 {
                continue;
            }
            s.solid += 1;
            let left = 2 * (x + h - 1 - z);
            let top = x + z + 2 * (layers - 1 - y);
            let shade = |n: u16| {
                let [r, g, b] = [r, g, b].map(|c| (u16::from(c) * n / 4) as u8);
                Rgba([r, g, b, 255])
            };
            for dx in 0..4 {
                let dy = u32::from(dx == 1 || dx == 2);
                if dy == 1 {
                    s.preview.put_pixel(left + dx, top, Rgba([r, g, b, 255]));
                    s.preview
                        .put_pixel(left + dx, top + 1, Rgba([r, g, b, 255]));
                }
                let side = shade(if dx < 2 { 3 } else { 2 });
                s.preview.put_pixel(left + dx, top + dy + 1, side);
                s.preview.put_pixel(left + dx, top + dy + 2, side);
            }
        }
    }
    stack
        .filter(|s| s.solid != 0)
        .ok_or_else(|| error("all slices are transparent"))
}
