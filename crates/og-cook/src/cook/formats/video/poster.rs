use super::frames::frame_options;
use super::stream::encoded;
use super::*;

/// Downscales an RGBA8 image by box/area averaging to fit `max_side`.
fn downscale_poster(width: u32, height: u32, rgba: &[u8], max_side: u32) -> (u32, u32, Vec<u8>) {
    let long = width.max(height);
    if max_side == 0 || long <= max_side {
        return (width, height, rgba.to_vec());
    }
    let scale = f64::from(max_side) / f64::from(long);
    let dw = ((f64::from(width) * scale).round() as u32).max(2);
    let dh = ((f64::from(height) * scale).round() as u32).max(2);
    let mut out = vec![0u8; (dw * dh * 4) as usize];
    for dy in 0..dh {
        let y0 = (dy * height) / dh;
        let y1 = (((dy + 1) * height).div_ceil(dh)).min(height).max(y0 + 1);
        for dx in 0..dw {
            let x0 = (dx * width) / dw;
            let x1 = (((dx + 1) * width).div_ceil(dw)).min(width).max(x0 + 1);
            let mut sum = [0u32; 4];
            let mut cnt = 0u32;
            for sy in y0..y1 {
                for sx in x0..x1 {
                    let i = ((sy * width + sx) * 4) as usize;
                    for c in 0..4 {
                        sum[c] += u32::from(rgba[i + c]);
                    }
                    cnt += 1;
                }
            }
            let o = ((dy * dw + dx) * 4) as usize;
            let half = cnt / 2;
            for c in 0..4 {
                out[o + c] = ((sum[c] + half) / cnt) as u8;
            }
        }
    }
    (dw, dh, out)
}

/// The poster: frame 0 as rav1d decodes it, scaled to `posterSize` if set,
/// cooked as a texture of the video's kind.
pub fn cook_poster(
    path: &Path,
    hash: u64,
    plan: &VideoPlan,
    opts: &super::TextureOptions,
    stamp: u64,
) -> Result<Vec<u8>, CookError> {
    let e = encoded(path, hash, plan)?;
    let mut d = og_video::decode::Decoder::new(1)
        .map_err(CookError)?
        .packed_alpha(plan.decl.alpha);
    let pic = d
        .decode(&e.units[0].data)
        .map_err(|x| CookError(format!("{}: frame 0: {x}", path.display())))?
        .ok_or_else(|| CookError(format!("{}: frame 0 shows no picture", path.display())))?;
    let (width, height, rgba) =
        downscale_poster(pic.width, pic.height, &pic.rgba, plan.decl.poster_size);
    let img = texture::Image {
        width,
        height,
        rgba,
    };
    texture::cook(&img, plan.decl.kind, &frame_options(opts), stamp)
}
