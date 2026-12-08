//! Pure objective per-frame rendering & exposure telemetry (`Seam 5` canonical contract).
//!
//! Produced by `og-render` from the 256-bin exposure histogram pass (`GpuTelemetryHeader`
//! and 256 `u32` histogram bins = 1,044 bytes total) and `FrameStats`. Zero taste judgments
//! or pass/fail thresholds live here.

use serde::{Deserialize, Serialize};

/// Number of log2-luminance bins in the GPU exposure histogram.
pub const TELEMETRY_HIST_BINS: usize = 256;

/// Minimum log2 luminance covered by bin 0 (matches `exposure_meter.wgsl` `MIN_LOG_LUM`).
pub const TELEMETRY_MIN_LOG2_LUMA: f32 = -16.609_64;

/// Maximum log2 luminance covered by bin 255 (matches `exposure_meter.wgsl` `MAX_LOG_LUM`).
pub const TELEMETRY_MAX_LOG2_LUMA: f32 = 16.0;

/// 20-byte GPU-written header prepended to the 256-bin exposure histogram buffer.
///
/// Total readback size = `20 + 256 * 4 = 1,044` bytes.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct GpuTelemetryHeader {
    /// Total finite + non-finite pixels visited by the histogram pass.
    pub total_pixels: u32,
    /// Pixels where any RGB channel is IEEE-754 NaN (checked pre-tonemap HDR).
    pub nan_count: u32,
    /// Pixels where any RGB channel is +/-Inf or exceeds `f16::MAX` (`65504.0`).
    pub inf_count: u32,
    /// Pixels where tone-mapped `max(r, g, b) >= 0.995`.
    pub clipped_white_pixels: u32,
    /// Pixels where tone-mapped Rec.709 luminance `<= 0.002`.
    pub crushed_black_pixels: u32,
}

const _: () = assert!(core::mem::size_of::<GpuTelemetryHeader>() == 20);

/// Total byte length of the GPU telemetry buffer (`GpuTelemetryHeader` + 256 `u32` bins).
pub const TELEMETRY_BUFFER_BYTES: usize =
    core::mem::size_of::<GpuTelemetryHeader>() + TELEMETRY_HIST_BINS * 4;

const _: () = assert!(TELEMETRY_BUFFER_BYTES == 1044);

/// Luminance distribution percentiles derived from the 256-bin HDR histogram (linear luminance).
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LumaPercentiles {
    pub p05: f32,
    pub p25: f32,
    pub p50: f32,
    pub p75: f32,
    pub p95: f32,
    pub p99: f32,
}

/// Objective per-pass CPU and optional GPU timing fact.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PassTimingFact {
    pub name: String,
    pub cpu_ms: f32,
    pub gpu_ms: Option<f32>,
}

/// Query parameters for `og-probe` `frame_telemetry` RPC.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "schema",
    derive(og_core::reflect::source::schemars::JsonSchema)
)]
#[cfg_attr(
    feature = "schema",
    schemars(crate = "og_core::reflect::source::schemars")
)]
#[serde(rename_all = "camelCase")]
pub struct FrameTelemetryParams {
    #[serde(default)]
    pub include_passes: Option<bool>,
}

/// Pure factual visual & rendering telemetry returned by `og-probe frame_telemetry`
/// and optional offline capture manifests.
///
/// Zero taste judgments, zero pass/fail thresholds.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FrameTelemetry {
    /// Simulation tick attached by `og-runtime` / `og-probe` at read time (0 if standalone).
    pub tick: u64,
    pub width: u32,
    pub height: u32,
    pub total_pixels: u32,
    pub nan_count: u32,
    pub inf_count: u32,
    /// Percentage `[0.0..=100.0]` of clipped white pixels.
    pub clipped_white_pct: f32,
    /// Percentage `[0.0..=100.0]` of crushed black pixels.
    pub crushed_black_pct: f32,
    /// Luminance distribution derived from the 256-bin HDR histogram.
    pub luma_percentiles: LumaPercentiles,
    pub mean_log2_luma: f32,
    pub exposure_ev100: f32,
    /// Render pipeline & resource facts (from `FrameStats`).
    pub draw_calls: u32,
    pub triangles: u64,
    pub main_pass_splits: u16,
    pub bindless_draws: u32,
    pub bindless_fallback_draws: u32,
    pub oit_overflow_pixels: u32,
    pub upload_truncations: u32,
    pub pipelines_pending: u32,
    pub gpu_time_ms: Option<f32>,
    /// Populated when `FrameTelemetryParams { include_passes: Some(true) }`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub passes: Option<Vec<PassTimingFact>>,
}

impl FrameTelemetry {
    /// Decodes a raw 1,044-byte GPU readback buffer (`GpuTelemetryHeader` + 256 `u32` bins)
    /// into the luminance & pixel-health portion of [`FrameTelemetry`].
    pub fn from_gpu_bytes(
        bytes: &[u8],
        width: u32,
        height: u32,
        exposure_ev100: f32,
    ) -> Option<Self> {
        if bytes.len() < TELEMETRY_BUFFER_BYTES {
            return None;
        }
        let header: GpuTelemetryHeader = *bytemuck::from_bytes(&bytes[..20]);
        let mut bins = [0u32; TELEMETRY_HIST_BINS];
        for (i, &chunk) in bytes[20..TELEMETRY_BUFFER_BYTES]
            .as_chunks::<4>()
            .0
            .iter()
            .enumerate()
        {
            bins[i] = u32::from_le_bytes(chunk);
        }
        Some(Self::from_histogram(
            header,
            &bins,
            width,
            height,
            TELEMETRY_MIN_LOG2_LUMA,
            TELEMETRY_MAX_LOG2_LUMA,
            exposure_ev100,
        ))
    }

    /// Computes objective percentages, luminance percentiles, and mean log2 luminance
    /// from a [`GpuTelemetryHeader`] and 256-bin histogram.
    pub fn from_histogram(
        header: GpuTelemetryHeader,
        bins: &[u32; TELEMETRY_HIST_BINS],
        width: u32,
        height: u32,
        min_log2_luma: f32,
        max_log2_luma: f32,
        exposure_ev100: f32,
    ) -> Self {
        let denom = header.total_pixels.max(1) as f64;
        let clipped_white_pct = if header.total_pixels == 0 {
            0.0
        } else {
            ((header.clipped_white_pixels as f64 / denom) * 100.0).clamp(0.0, 100.0) as f32
        };
        let crushed_black_pct = if header.total_pixels == 0 {
            0.0
        } else {
            ((header.crushed_black_pixels as f64 / denom) * 100.0).clamp(0.0, 100.0) as f32
        };
        let (luma_percentiles, mean_log2_luma) =
            compute_histogram_stats(bins, min_log2_luma, max_log2_luma);
        Self {
            width,
            height,
            total_pixels: header.total_pixels,
            nan_count: header.nan_count,
            inf_count: header.inf_count,
            clipped_white_pct,
            crushed_black_pct,
            luma_percentiles,
            mean_log2_luma,
            exposure_ev100,
            ..Default::default()
        }
    }
}

/// Computes `(LumaPercentiles, mean_log2_luma)` from a 256-bin weighted log2-luminance histogram.
pub fn compute_histogram_stats(
    bins: &[u32; TELEMETRY_HIST_BINS],
    min_log2_luma: f32,
    max_log2_luma: f32,
) -> (LumaPercentiles, f32) {
    let total: u64 = bins.iter().map(|&c| u64::from(c)).sum();
    if total == 0 {
        return (LumaPercentiles::default(), min_log2_luma);
    }
    let range = f64::from(max_log2_luma - min_log2_luma);
    let min_l = f64::from(min_log2_luma);
    let bin_log2 = |i: usize| min_l + (i as f64 / 255.0) * range;

    let mut weighted_log2 = 0.0f64;
    for (i, &c) in bins.iter().enumerate() {
        if c != 0 {
            weighted_log2 += f64::from(c) * bin_log2(i);
        }
    }
    let mean_log2_luma = (weighted_log2 / total as f64) as f32;

    let percentile = |q: f64| -> f32 {
        let target = q * total as f64;
        let mut acc = 0.0f64;
        for (i, &c) in bins.iter().enumerate() {
            let next = acc + f64::from(c);
            if next >= target && c > 0 {
                let frac = ((target - acc) / f64::from(c)).clamp(0.0, 1.0);
                let lo = bin_log2(i);
                let hi = if i + 1 < TELEMETRY_HIST_BINS {
                    bin_log2(i + 1)
                } else {
                    lo
                };
                let log2_val = lo + (hi - lo) * frac;
                return og_core::math::pow(2.0, log2_val as f32);
            }
            acc = next;
        }
        og_core::math::pow(2.0, max_log2_luma)
    };

    let percentiles = LumaPercentiles {
        p05: percentile(0.05),
        p25: percentile(0.25),
        p50: percentile(0.50),
        p75: percentile(0.75),
        p95: percentile(0.95),
        p99: percentile(0.99),
    };
    (percentiles, mean_log2_luma)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gpu_header_and_buffer_sizes_match_contract() {
        assert_eq!(core::mem::size_of::<GpuTelemetryHeader>(), 20);
        assert_eq!(TELEMETRY_BUFFER_BYTES, 1044);
    }

    #[test]
    fn histogram_math_reports_exact_counts_and_percentiles() {
        let header = GpuTelemetryHeader {
            total_pixels: 1000,
            nan_count: 3,
            inf_count: 7,
            clipped_white_pixels: 50,
            crushed_black_pixels: 250,
        };
        let mut bins = [0u32; TELEMETRY_HIST_BINS];
        // Put all weight at log2(1.0) = 0.0 bin.
        let zero_bin = (((0.0 - TELEMETRY_MIN_LOG2_LUMA)
            / (TELEMETRY_MAX_LOG2_LUMA - TELEMETRY_MIN_LOG2_LUMA))
            * 255.0)
            .round() as usize;
        bins[zero_bin] = 1000;

        let t = FrameTelemetry::from_histogram(
            header,
            &bins,
            40,
            25,
            TELEMETRY_MIN_LOG2_LUMA,
            TELEMETRY_MAX_LOG2_LUMA,
            2.5,
        );
        assert_eq!(t.total_pixels, 1000);
        assert_eq!(t.nan_count, 3);
        assert_eq!(t.inf_count, 7);
        assert!((t.clipped_white_pct - 5.0).abs() < 1e-4);
        assert!((t.crushed_black_pct - 25.0).abs() < 1e-4);
        assert!((t.mean_log2_luma).abs() < 0.15);
        assert!((t.luma_percentiles.p50 - 1.0).abs() < 0.15);
        assert!(t.luma_percentiles.p05 <= t.luma_percentiles.p50);
        assert!(t.luma_percentiles.p50 <= t.luma_percentiles.p99);
        assert_eq!(t.exposure_ev100, 2.5);
    }

    #[test]
    fn from_gpu_bytes_round_trips_1044_byte_payload() {
        let header = GpuTelemetryHeader {
            total_pixels: 200,
            nan_count: 2,
            inf_count: 4,
            clipped_white_pixels: 20,
            crushed_black_pixels: 40,
        };
        let mut bytes = vec![0u8; TELEMETRY_BUFFER_BYTES];
        bytes[..20].copy_from_slice(bytemuck::bytes_of(&header));
        // Bin 100 = 100 votes, bin 200 = 100 votes.
        bytes[20 + 100 * 4..20 + 101 * 4].copy_from_slice(&100u32.to_le_bytes());
        bytes[20 + 200 * 4..20 + 201 * 4].copy_from_slice(&100u32.to_le_bytes());

        let t = FrameTelemetry::from_gpu_bytes(&bytes, 20, 10, 1.0).expect("valid payload");
        assert_eq!(t.nan_count, 2);
        assert_eq!(t.inf_count, 4);
        assert!((t.clipped_white_pct - 10.0).abs() < 1e-4);
        assert!((t.crushed_black_pct - 20.0).abs() < 1e-4);
        assert!(t.luma_percentiles.p25 < t.luma_percentiles.p75);
        assert!(FrameTelemetry::from_gpu_bytes(&bytes[..100], 20, 10, 1.0).is_none());
    }
}
