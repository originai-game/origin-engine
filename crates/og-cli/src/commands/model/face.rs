//! File contract and captions for `og process face`.
use super::{Failure, Files, actions::FaceReq, failed, source::Local};
use crate::{action::ProjectCtx, contact_sheet::text};
use image::{Rgba, RgbaImage};
use og_cook::cook::asset::face;
use serde_json::json;

pub(super) fn run(ctx: &ProjectCtx, req: FaceReq) -> Result<String, Failure> {
    let input = ctx.resolve_caller_path(&req.input);
    let out = match req.out {
        Some(s) => ctx.resolve_caller_path(&s),
        None if ctx.dry_run => input.clone(),
        None => return Err(Failure::Usage("provide --out new.glb or --dry-run".into())),
    };
    if out.extension().is_none_or(|s| s != "glb") || input.extension().is_none_or(|s| s != "glb") {
        return Err(failed("expected .glb input and output"));
    }
    if !ctx.dry_run && Local.read(&out).is_ok() {
        return Err(failed(
            "--out must name a new GLB; the original is never overwritten",
        ));
    }
    let points = req
        .landmarks
        .as_deref()
        .map(|p| Local.read(&ctx.resolve_caller_path(p)))
        .transpose()?;
    let mut result = face::process(
        &Local.read(&input)?,
        points.as_deref(),
        ctx.dry_run,
        req.opening.unwrap_or(1.),
        req.iris.as_deref(),
    )
    .map_err(failed)?;
    let mut sheet = RgbaImage::from_pixel(
        result.views[0].width() * result.views.len() as u32,
        result.views[0].height() + 28,
        Rgba([25, 27, 32, 255]),
    );
    for (i, view) in result.views.iter().enumerate() {
        let offset = i as u32 * view.width();
        image::imageops::replace(&mut sheet, view, offset.into(), 0);
        let label = if ctx.dry_run {
            ["FRONT", "SIDE"][i]
        } else {
            [
                "SOURCE",
                "NEUTRAL",
                "BLINK",
                "OPEN",
                "LOOK LEFT",
                "LOOK RIGHT",
                "SOURCE SIDE",
                "SIDE",
            ][i]
        };
        text(&mut sheet, offset + 8, view.height() + 7, label, 2);
        if ctx.dry_run {
            for (n, &[x, y]) in result.pins[i].iter().enumerate() {
                let x = x.clamp(4, view.width() - 26) + offset;
                let y = y.clamp(4, view.height() - 20);
                for d in 0..7 {
                    for p in [(x + d - 3, y), (x, y + d - 3)] {
                        sheet.put_pixel(p.0, p.1, Rgba([0, 255, 214, 255]))
                    }
                }
                text(&mut sheet, x + 4, y + 3, &(n + 1).to_string(), 1);
            }
        }
    }
    let image = out.with_extension(if ctx.dry_run {
        "points.png"
    } else {
        "check.png"
    });
    let mut png = std::io::Cursor::new(Vec::new());
    sheet
        .write_to(&mut png, image::ImageFormat::Png)
        .map_err(failed)?;
    Local.write(&image, &png.into_inner())?;
    result.report["image"] = json!(image);
    if ctx.dry_run {
        let path = out.with_extension("points.json");
        if req.landmarks.is_none() {
            Local.write(
                &path,
                &serde_json::to_vec_pretty(&result.report["candidates"]).map_err(failed)?,
            )?;
            result.report["landmarks"] = json!(path);
        }
    } else if let Some(bytes) = result.glb {
        Local.write(&out, &bytes)?;
        result.report["output"] = json!(out);
    }
    Ok(result.report.to_string())
}
