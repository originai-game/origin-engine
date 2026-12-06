//! Streamed video (docs/design.md §2.9, roadmap G3-2): AV1 cooked into the
//! engine's own `og.VideoStream` blob (og-bundle) and decoded as it plays.
//!
//! - [`ivf`]: the IVF the cook has ffmpeg write, read into temporal units
//!   with their key frames marked (cook side, no decoder needed).
//! - [`mp4`]: the MP4 the cook has ffmpeg write a stream's H.264 or HEVC
//!   rendition to (for browsers without an AV1 decoder), read the same way,
//!   with its decoder configuration record and codec string.
//! - [`yuv`]: 8-bit 4:2:0 to RGBA8 in fixed point (the cook's poster).
//! - [`decode`] (feature `decode`): rav1d, BSD-2-Clause, the memory-safe
//!   Rust port of dav1d, through its dav1d C ABI.
//! - [`stream`]: the decode plan every host shares and, natively, a decode
//!   thread per stream.
//!
//! Decoding is presentation: what a decoder has ready never reaches the
//! world (og-runtime's `og.video` system advances the player by the tick).

#[cfg(feature = "decode")]
pub mod decode;
pub mod ivf;
pub mod mp4;
pub mod stream;
pub mod yuv;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ivf_reader_rejects_bad_magic_wrong_codec_zero_timebase_and_empty_stream() {
        assert!(ivf::read(b"short").is_err());
        let mut hdr = vec![0u8; 32];
        hdr[0..4].copy_from_slice(b"DKIF");
        hdr[6..8].copy_from_slice(&32u16.to_le_bytes());
        hdr[8..12].copy_from_slice(b"VP90");
        hdr[16..20].copy_from_slice(&30u32.to_le_bytes());
        hdr[20..24].copy_from_slice(&1u32.to_le_bytes());
        assert!(ivf::read(&hdr).unwrap_err().contains("not AV1"));

        hdr[8..12].copy_from_slice(b"AV01");
        hdr[16..20].copy_from_slice(&0u32.to_le_bytes());
        assert!(ivf::read(&hdr).unwrap_err().contains("no time base"));

        hdr[16..20].copy_from_slice(&30u32.to_le_bytes());
        assert!(ivf::read(&hdr).unwrap_err().contains("no frames"));
    }

    #[test]
    fn yuv_i420_converts_neutral_black_and_white_accurately() {
        let y_black = [16u8; 4];
        let uv_neutral = [128u8; 1];
        let mut out = [0u8; 16];
        yuv::i420_to_rgba(
            yuv::Plane {
                data: &y_black,
                stride: 2,
            },
            yuv::Plane {
                data: &uv_neutral,
                stride: 1,
            },
            yuv::Plane {
                data: &uv_neutral,
                stride: 1,
            },
            2,
            2,
            yuv::Matrix::Bt709,
            &mut out,
        );
        assert_eq!(
            out,
            [0, 0, 0, 255, 0, 0, 0, 255, 0, 0, 0, 255, 0, 0, 0, 255]
        );

        let y_white = [235u8; 4];
        yuv::i420_to_rgba(
            yuv::Plane {
                data: &y_white,
                stride: 2,
            },
            yuv::Plane {
                data: &uv_neutral,
                stride: 1,
            },
            yuv::Plane {
                data: &uv_neutral,
                stride: 1,
            },
            2,
            2,
            yuv::Matrix::Bt709,
            &mut out,
        );
        for px in out.as_chunks::<4>().0 {
            assert!(
                px[0] >= 253 && px[1] >= 253 && px[2] >= 253 && px[3] == 255,
                "{px:?}"
            );
        }
    }
}
