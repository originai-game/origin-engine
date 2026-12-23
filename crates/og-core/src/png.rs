//! The PNG every captured frame leaves the engine as: encoded once, where it
//! is written or sent. Inside the engine a frame stays pixels.

/// A PNG of an RGBA8 image `width`×`height`, rows top to bottom: every
/// row but the first filtered with `Up` and deflated as it is filtered by
/// fdeflate, whose one fixed code for small residuals and runs of zeros is
/// made for filtered image rows. A 1280×720 frame encodes two to four times
/// faster than at zlib's fastest level and 10 to 35 times faster than at
/// level 6, in a file about 1.5 times level 6's on a detailed frame and up
/// to 8 times on a flat one;
/// the pixels decode exactly.
pub fn encode(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
    let stride = width as usize * 4;
    let mut out = Vec::with_capacity(rgba.len() / 3 + 64);
    out.extend_from_slice(b"\x89PNG\r\n\x1a\n");
    let mut ihdr = [0u8; 13];
    ihdr[..4].copy_from_slice(&width.to_be_bytes());
    ihdr[4..8].copy_from_slice(&height.to_be_bytes());
    // 8-bit RGBA, deflate, adaptive filtering, not interlaced.
    ihdr[8..].copy_from_slice(&[8, 6, 0, 0, 0]);
    chunk(&mut out, b"IHDR", &ihdr);
    // IDAT is written in place: its length is known once the stream ends.
    let idat = out.len();
    out.extend_from_slice(&[0, 0, 0, 0]);
    out.extend_from_slice(b"IDAT");
    let mut z = fdeflate::Compressor::new(out).expect("a Vec takes every write");
    let mut row = vec![0u8; stride + 1];
    let mut prev: &[u8] = &[];
    for (y, cur) in rgba.chunks_exact(stride.max(1)).enumerate() {
        if y == 0 {
            row[0] = 0;
            row[1..].copy_from_slice(cur);
        } else {
            row[0] = 2;
            for ((f, c), p) in row[1..].iter_mut().zip(cur).zip(prev) {
                *f = c.wrapping_sub(*p);
            }
        }
        z.write_data(&row).expect("a Vec takes every write");
        prev = cur;
    }
    let mut out = z.finish().expect("a Vec takes every write");
    let len = (out.len() - idat - 8) as u32;
    out[idat..idat + 4].copy_from_slice(&len.to_be_bytes());
    let crc = crate::crc32::crc32(&out[idat + 4..]);
    out.extend_from_slice(&crc.to_be_bytes());
    chunk(&mut out, b"IEND", &[]);
    out
}

/// Appends a PNG chunk: its length, `kind`, `data` and their CRC.
pub fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    let at = out.len();
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    let crc = crate::crc32::crc32(&out[at..]);
    out.extend_from_slice(&crc.to_be_bytes());
}
