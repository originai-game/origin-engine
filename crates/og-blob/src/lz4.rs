//! Deterministic, pure-Rust LZ4 block compression for `.ogb` v2 sections
//! (BVH tables, terrain tile pyramids, environment maps, lossless KTX2 pages).
//!
//! Uses `lz4_flex` with `safe-encode`, `safe-decode`, and `checked-decode`
//! (zero `unsafe`, zero platform-dependent behavior, identical bytes on native
//! and WASM).

/// Compresses `raw` into a deterministic LZ4 block.
pub fn compress(raw: &[u8]) -> Vec<u8> {
    if raw.is_empty() {
        return Vec::new();
    }
    lz4_flex::block::compress(raw)
}

/// Decompresses an LZ4 block whose exact uncompressed byte length is `expected_len`.
/// Refuses truncated, oversized, or corrupted payloads with an error value.
pub fn decompress(compressed: &[u8], expected_len: usize) -> Result<Vec<u8>, String> {
    if expected_len == 0 {
        return if compressed.is_empty() {
            Ok(Vec::new())
        } else {
            Err(format!(
                "lz4: expected 0 bytes, got {} compressed bytes",
                compressed.len()
            ))
        };
    }
    let out = lz4_flex::block::decompress(compressed, expected_len)
        .map_err(|e| format!("lz4 decompress: {e}"))?;
    if out.len() != expected_len {
        return Err(format!(
            "lz4: decompressed {} bytes, expected {expected_len}",
            out.len()
        ));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_and_length_guard() {
        let input: Vec<u8> = (0..4096u32).map(|i| ((i * 31) ^ (i >> 3)) as u8).collect();
        let packed = compress(&input);
        assert!(packed.len() < input.len());
        let restored = decompress(&packed, input.len()).expect("lz4 roundtrip");
        assert_eq!(restored, input);
        assert!(decompress(&packed, input.len() - 1).is_err());
        assert!(decompress(&packed, input.len() + 1).is_err());
    }

    #[test]
    fn empty_roundtrip() {
        let packed = compress(&[]);
        assert!(packed.is_empty());
        assert_eq!(decompress(&packed, 0).expect("empty"), Vec::<u8>::new());
    }
}
