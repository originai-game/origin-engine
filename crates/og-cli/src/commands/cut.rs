//! `og process cut <picture…> --out <dir> [--width n]`: a generated piece of
//! the interface cut to what is painted on it. A generator leaves an uneven
//! clear margin, which a skin would draw as part of the piece. Pictures given
//! together are the states of one piece: they take one crop, so a state lies
//! on the resting one, and how far each one's edges stray from the first's is
//! said, for a state redrawn a little larger jumps when it comes in.

use super::openings::{Rect, areas, bounds};
use crate::action::{Action, ActionOutput, PositionalArg, ProjectCtx, Scope};
use crate::output_error::OgCliError;
use image::{RgbaImage, imageops};
use og_cook::cook::animated::resample;
use og_core::reflect::source::schemars::{self, JsonSchema};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeSet;

/// What a generator leaves on a clear ground is under this alpha.
const HAZE: u8 = 24;
/// Paint of fewer pixels is a stray fleck, not the piece.
const FLECK: usize = 64;

#[derive(Clone, Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProcessCutReq {
    /// The pictures, on a clear ground: one piece, or its states, the resting one first.
    pub images: Vec<String>,
    /// The directory the cut PNGs go to, by the names they have.
    pub out: String,
    /// The width to make them, in pixels: twice the widest the piece is drawn. As painted without it; never enlarged.
    #[serde(default)]
    pub width: Option<u32>,
}

pub struct ProcessCutAction;

fn bad(message: String) -> OgCliError {
    OgCliError::new("CLI_INVALID_ARGS", message)
}

impl Action for ProcessCutAction {
    type Req = ProcessCutReq;
    type Resp = Value;

    const NAME: &'static str = "process.cut";
    const CLI_PATH: &'static str = "process cut";
    const SUMMARY: &'static str =
        "Cut generated UI pictures to their paint, the states of one piece alike";
    const SCOPE: Scope = Scope::Author;
    const POSITIONALS: &'static [PositionalArg] = &[PositionalArg {
        field: "images",
        required: true,
        variadic: true,
    }];

    fn run(&self, ctx: &ProjectCtx, req: ProcessCutReq) -> Result<ActionOutput<Value>, OgCliError> {
        if req.width == Some(0) {
            return Err(bad("--width is at least 1".to_owned()));
        }
        let dir = ctx.resolve_caller_path(&req.out);
        let mut pictures = Vec::new();
        let mut files = Vec::new();
        for name in &req.images {
            let path = ctx.resolve_caller_path(name);
            let img = image::open(&path)
                .map_err(|e| {
                    OgCliError::new("CLI_INSPECT_ERROR", format!("{}: {e}", path.display()))
                })?
                .to_rgba8();
            let file = dir
                .join(path.file_name().unwrap_or_default())
                .with_extension("png");
            if file == path {
                return Err(bad(format!("--out {}: it holds {name} itself", req.out)));
            }
            pictures.push(img);
            files.push(file);
        }
        if files.iter().collect::<BTreeSet<_>>().len() < files.len() {
            return Err(bad("two of the pictures have one name".to_owned()));
        }
        let cut = cut(&pictures, req.width)
            .map_err(|(i, why)| bad(format!("{}: {why}", req.images[i])))?;
        std::fs::create_dir_all(&dir)
            .map_err(|e| OgCliError::new("CLI_IO_ERROR", format!("{}: {e}", dir.display())))?;
        let [w, h] = cut.size;
        let mut human = format!("size: [{w}, {h}]\n");
        for ((file, img), stray) in files.iter().zip(&cut.images).zip(&cut.stray) {
            img.save(file)
                .map_err(|e| OgCliError::new("CLI_IO_ERROR", format!("{}: {e}", file.display())))?;
            human += &format!("  {}", file.display());
            if *stray > 0 {
                human += &format!(": an edge is {stray} px from the first's");
            }
            human.push('\n');
        }
        let result = json!({
            "ok": true, "size": cut.size, "crop": cut.crop,
            "images": files.iter().zip(&cut.stray).map(|(f, s)| json!({ "file": f, "stray": s })).collect::<Vec<_>>(),
        });
        Ok(ActionOutput::new(result)
            .with_human(human)
            .with_images(files))
    }
}

#[derive(Debug)]
struct Cut {
    images: Vec<RgbaImage>,
    size: [u32; 2],
    /// What was kept, in the pictures' own pixels.
    crop: Rect,
    /// The most an edge of each one's paint lies from the first's, in the cut pictures' pixels.
    stray: Vec<u32>,
}

/// Where a picture is painted.
fn paint(img: &RgbaImage) -> Result<Rect, String> {
    let (w, h) = (img.width() as usize, img.height() as usize);
    let on: Vec<bool> = img.pixels().map(|p| p[3] > HAZE).collect();
    if on.iter().all(|v| *v) {
        return Err("it has no clear ground: ask for a transparent background".to_owned());
    }
    areas(&on, w, 0..w * h)
        .iter()
        .filter(|a| a.len() >= FLECK)
        .map(|a| bounds(a, w))
        .reduce(join)
        .ok_or_else(|| "nothing is painted on it".to_owned())
}

fn join(a: Rect, b: Rect) -> Rect {
    [
        a[0].min(b[0]),
        a[1].min(b[1]),
        a[2].max(b[2]),
        a[3].max(b[3]),
    ]
}

/// The pictures cut alike; the one that cannot be, and why.
fn cut(pictures: &[RgbaImage], width: Option<u32>) -> Result<Cut, (usize, String)> {
    let size = pictures[0].dimensions();
    let mut painted = Vec::new();
    for (i, img) in pictures.iter().enumerate() {
        if img.dimensions() != size {
            let ((w, h), (fw, fh)) = (img.dimensions(), size);
            return Err((
                i,
                format!("it is {w}x{h} and the first {fw}x{fh}: states are drawn on one canvas"),
            ));
        }
        painted.push(paint(img).map_err(|why| (i, why))?);
    }
    let crop = painted.iter().copied().reduce(join).unwrap_or_default();
    let (w, h) = (crop[2] - crop[0], crop[3] - crop[1]);
    let scale = width.map_or(1.0, |to| (to as f32 / w as f32).min(1.0));
    let images: Vec<RgbaImage> = pictures
        .iter()
        .map(|img| {
            let part = imageops::crop_imm(img, crop[0], crop[1], w, h).to_image();
            let (rgba, w, h) = resample(&part, w, h, scale);
            RgbaImage::from_raw(w, h, rgba).expect("resample answers its own size")
        })
        .collect();
    let stray = painted
        .iter()
        .map(|p| {
            let most = (0..4).map(|k| p[k].abs_diff(painted[0][k])).max();
            (most.unwrap_or(0) as f32 * scale).round() as u32
        })
        .collect();
    Ok(Cut {
        size: images[0].dimensions().into(),
        images,
        crop,
        stray,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    fn plate(size: (u32, u32), [x0, y0, x1, y1]: Rect) -> RgbaImage {
        RgbaImage::from_fn(size.0, size.1, |x, y| {
            Rgba(if (x0..x1).contains(&x) && (y0..y1).contains(&y) {
                [200, 40, 20, 255]
            } else if (x, y) == (1, 1) {
                // A fleck, off the piece.
                [255, 255, 255, 255]
            } else {
                // Black under a clear ground, and its haze.
                [0, 0, 0, 10]
            })
        })
    }

    #[test]
    fn states_take_one_crop_and_say_how_far_they_stray() {
        let rest = plate((200, 100), [20, 30, 180, 70]);
        let lit = plate((200, 100), [20, 26, 184, 70]);
        let made = cut(&[rest, lit], Some(82)).unwrap();
        assert_eq!(made.crop, [20, 26, 184, 70]);
        assert_eq!(made.size, [82, 22]);
        // 4 px of the painting, drawn at a half.
        assert_eq!(made.stray, [0, 2]);
        // The resting one keeps its place under the lit one.
        assert!(made.images[0].get_pixel(40, 0)[3] < 32);
        assert_eq!(made.images[1].get_pixel(40, 0)[3], 255);
        // The clear ground's black is not in the edge.
        let edge = made.images[0].get_pixel(40, 2);
        assert!(edge[0] >= 198, "{edge:?}");
    }

    #[test]
    fn a_picture_is_never_enlarged_and_one_without_a_clear_ground_is_refused() {
        let made = cut(&[plate((200, 100), [20, 30, 180, 70])], Some(900)).unwrap();
        assert_eq!(made.size, [160, 40]);
        let solid = RgbaImage::from_pixel(80, 80, Rgba([9, 9, 9, 255]));
        assert!(
            cut(&[solid], None)
                .unwrap_err()
                .1
                .contains("no clear ground")
        );
        let other = plate((100, 100), [20, 30, 80, 70]);
        assert_eq!(
            cut(&[plate((200, 100), [20, 30, 180, 70]), other], None)
                .unwrap_err()
                .0,
            1
        );
    }
}
