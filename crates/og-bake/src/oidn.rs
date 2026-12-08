//! Optional runtime Intel Open Image Denoise (OIDN) CLI bridge via Portable FloatMap (PFM).
//!
//! Strictly opt-in for [`crate::BakeProfile::PreviewGpu`] when `OG_OIDN_BIN` or
//! `oidnDenoise` is present on the host. [`crate::BakeProfile::CanonicalCpu`]
//! never invokes external binaries so canonical bakes remain bit-identical across
//! machines. Falls back gracefully to [`crate::atrous::denoise`] if unavailable.

use glam::Vec3;
use std::io::{self, Read, Write};
use std::path::Path;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

static TEMP_SEQ: AtomicU64 = AtomicU64::new(0);

/// Writes a little-endian RGB PFM (`PF`) image (`rgb` row-major top-to-bottom).
/// PFM stores scanlines bottom-to-top per Paul Debevec's specification.
pub fn write_pfm(path: &Path, width: usize, height: usize, rgb: &[[f32; 3]]) -> io::Result<()> {
    if rgb.len() != width * height {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "pfm pixel buffer length mismatch",
        ));
    }
    let mut f = std::fs::File::create(path)?;
    write!(f, "PF\n{width} {height}\n-1.0\n")?;
    let mut row_bytes = Vec::with_capacity(width * 12);
    for y in (0..height).rev() {
        row_bytes.clear();
        let row = &rgb[y * width..(y + 1) * width];
        for px in row {
            row_bytes.extend_from_slice(&px[0].to_le_bytes());
            row_bytes.extend_from_slice(&px[1].to_le_bytes());
            row_bytes.extend_from_slice(&px[2].to_le_bytes());
        }
        f.write_all(&row_bytes)?;
    }
    Ok(())
}

/// Reads an RGB PFM (`PF`) image into row-major top-to-bottom `[f32; 3]` pixels.
pub fn read_pfm(path: &Path) -> io::Result<(usize, usize, Vec<[f32; 3]>)> {
    let mut bytes = Vec::new();
    std::fs::File::open(path)?.read_to_end(&mut bytes)?;

    let mut pos = 0usize;
    let next_line = |pos: &mut usize| -> io::Result<&str> {
        let start = *pos;
        while *pos < bytes.len() && bytes[*pos] != b'\n' {
            *pos += 1;
        }
        if *pos >= bytes.len() {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "truncated pfm header",
            ));
        }
        let line = std::str::from_utf8(&bytes[start..*pos])
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?
            .trim();
        *pos += 1;
        Ok(line)
    };

    let magic = next_line(&mut pos)?;
    if magic != "PF" {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("unsupported pfm magic: {magic}"),
        ));
    }
    let dims = next_line(&mut pos)?;
    let mut it = dims.split_whitespace();
    let width: usize = it
        .next()
        .and_then(|s| s.parse().ok())
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "invalid pfm width"))?;
    let height: usize = it
        .next()
        .and_then(|s| s.parse().ok())
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "invalid pfm height"))?;
    let scale_line = next_line(&mut pos)?;
    let scale: f32 = scale_line
        .parse()
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "invalid pfm scale"))?;
    let little_endian = scale < 0.0;

    let expected = width
        .checked_mul(height)
        .and_then(|n| n.checked_mul(12))
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "pfm size overflow"))?;
    let payload = bytes
        .get(pos..pos + expected)
        .ok_or_else(|| io::Error::new(io::ErrorKind::UnexpectedEof, "truncated pfm payload"))?;

    let mut out = vec![[0.0f32; 3]; width * height];
    let read_f32 = |chunk: &[u8]| -> f32 {
        let arr: [u8; 4] = [chunk[0], chunk[1], chunk[2], chunk[3]];
        if little_endian {
            f32::from_le_bytes(arr)
        } else {
            f32::from_be_bytes(arr)
        }
    };
    for y in 0..height {
        let dst_y = height - 1 - y;
        let row_off = y * width * 12;
        for x in 0..width {
            let off = row_off + x * 12;
            out[dst_y * width + x] = [
                read_f32(&payload[off..off + 4]),
                read_f32(&payload[off + 4..off + 8]),
                read_f32(&payload[off + 8..off + 12]),
            ];
        }
    }
    Ok((width, height, out))
}

/// Attempts to denoise an HDR lightmap `page` (`w × h`) using an external
/// `oidnDenoise` binary (`OG_OIDN_BIN` or `oidnDenoise` in `PATH`).
///
/// Returns `None` cleanly if OIDN is not installed or fails, allowing callers
/// to fall back to [`crate::atrous::denoise`].
pub fn try_denoise(
    page: &[[f32; 4]],
    normals: &[Vec3],
    w: usize,
    h: usize,
) -> Option<Vec<[f32; 4]>> {
    if w == 0 || h == 0 || page.len() != w * h || normals.len() != w * h {
        return None;
    }
    let bin = std::env::var("OG_OIDN_BIN").unwrap_or_else(|_| "oidnDenoise".to_owned());
    if bin.trim().is_empty() {
        return None;
    }

    let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("og-bake-oidn-{}-{seq}", std::process::id()));
    std::fs::create_dir_all(&dir).ok()?;

    let color_path = dir.join("color.pfm");
    let normal_path = dir.join("normal.pfm");
    let out_path = dir.join("out.pfm");

    let cleanup = || {
        let _ = std::fs::remove_dir_all(&dir);
    };

    let color_rgb: Vec<[f32; 3]> = page
        .iter()
        .map(|p| {
            if p[3] > 0.0 {
                [p[0].max(0.0), p[1].max(0.0), p[2].max(0.0)]
            } else {
                [0.0; 3]
            }
        })
        .collect();
    let normal_rgb: Vec<[f32; 3]> = normals.iter().map(|n| [n.x, n.y, n.z]).collect();

    if write_pfm(&color_path, w, h, &color_rgb).is_err()
        || write_pfm(&normal_path, w, h, &normal_rgb).is_err()
    {
        cleanup();
        return None;
    }

    let status = Command::new(&bin)
        .arg("--hdr")
        .arg(&color_path)
        .arg("--nrm")
        .arg(&normal_path)
        .arg("-o")
        .arg(&out_path)
        .status();

    let ok = status.is_ok_and(|s| s.success());
    if !ok {
        cleanup();
        return None;
    }

    let result = match read_pfm(&out_path) {
        Ok((rw, rh, rgb)) if rw == w && rh == h => {
            let merged = page
                .iter()
                .zip(rgb)
                .map(|(orig, d)| {
                    if orig[3] > 0.0 {
                        [d[0].max(0.0), d[1].max(0.0), d[2].max(0.0), orig[3]]
                    } else {
                        *orig
                    }
                })
                .collect();
            Some(merged)
        }
        _ => None,
    };
    cleanup();
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pfm_roundtrips_hdr_and_signed_normals() {
        let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let dir =
            std::env::temp_dir().join(format!("og-bake-pfm-test-{}-{seq}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("create temp dir");
        let path = dir.join("roundtrip.pfm");
        let pixels = vec![
            [12.5, 0.25, 4.75],
            [-0.8, 0.0, -0.6],
            [0.0, 1.0, 0.0],
            [100.0, 50.0, 0.001],
            [-1.0, -0.5, 0.5],
            [0.125, 0.25, 0.5],
        ];
        write_pfm(&path, 3, 2, &pixels).expect("write pfm");
        let (w, h, read_back) = read_pfm(&path).expect("read pfm");
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!((w, h), (3, 2));
        assert_eq!(read_back, pixels);
    }
}
