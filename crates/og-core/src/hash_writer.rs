//! Zero-allocation streaming [`std::io::Write`] adapter over [`StableHasher`].
//!
//! Used by `World::world_hash()` and `og_net::shared_hash()` so deterministic
//! state hashing never allocates intermediate snapshot `Vec<u8>` buffers.

use crate::hash::StableHasher;
use std::io::{self, Write};

/// Streaming FNV-1a [`Write`] sink backed by [`StableHasher`].
#[derive(Clone, Copy, Debug, Default)]
pub struct HashWriter(pub StableHasher);

impl HashWriter {
    #[inline]
    pub fn new() -> Self {
        Self(StableHasher::new())
    }

    #[inline]
    pub fn finish(&self) -> u64 {
        self.0.finish()
    }

    #[inline]
    pub fn write_u8(&mut self, value: u8) {
        self.0.write(&[value]);
    }

    #[inline]
    pub fn write_u32(&mut self, value: u32) {
        self.0.write_u32(value);
    }

    #[inline]
    pub fn write_u64(&mut self, value: u64) {
        self.0.write_u64(value);
    }

    #[inline]
    pub fn write_length(&mut self, len: usize) {
        self.write_u32(u32::try_from(len).expect("length fits in u32"));
    }

    #[inline]
    pub fn write_sized(&mut self, bytes: &[u8]) {
        self.write_length(bytes.len());
        self.0.write(bytes);
    }

    #[inline]
    pub fn write_str(&mut self, s: &str) {
        self.write_sized(s.as_bytes());
    }
}

impl Write for HashWriter {
    #[inline]
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.write(buf);
        Ok(buf.len())
    }

    #[inline]
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hash::hash_bytes;

    #[test]
    fn matches_hash_bytes_exactly() {
        let mut w = HashWriter::new();
        w.write_all(b"origin-engine").unwrap();
        w.write_u32(42);
        w.write_u64(0xdead_beef_cafe_babe);

        let mut expected = Vec::new();
        expected.extend_from_slice(b"origin-engine");
        expected.extend_from_slice(&42u32.to_le_bytes());
        expected.extend_from_slice(&0xdead_beef_cafe_babeu64.to_le_bytes());

        assert_eq!(w.finish(), hash_bytes(&expected));
    }
}
