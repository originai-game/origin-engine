//! Standard IEEE 802.3 / ISO-HDLC CRC-32 (PNG, ZIP/USDZ), backed by `crc32fast`.

/// Computes the IEEE 802.3 CRC-32 checksum of `bytes`.
#[inline]
pub fn crc32(bytes: &[u8]) -> u32 {
    crc32fast::hash(bytes)
}

#[cfg(test)]
mod tests {
    use super::crc32;

    #[test]
    fn ieee_check_vector() {
        assert_eq!(crc32(b"123456789"), 0xcbf4_3926);
    }
}
