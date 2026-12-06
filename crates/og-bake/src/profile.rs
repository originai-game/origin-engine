//! Hard determinism boundary between [`BakeProfile::CanonicalCpu`] (used for
//! deterministic cook & release builds; zero wall-clock truncation, zero GPU
//! dependency) and [`BakeProfile::PreviewGpu`] (interactive preview only,
//! strictly rejected by `og build` / release pipelines).

use std::fmt;

/// Marker embedded in generated preview lightmap TS files so `og build`
/// deterministically detects and rejects non-canonical preview bakes.
pub const PREVIEW_MARKER: &str = "og-bake:profile=preview-gpu";

/// Execution profile for lightmap and irradiance volume baking.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BakeProfile {
    /// Canonical deterministic CPU backend:
    /// - Zero wall-clock truncation (always executes exact `samples`).
    /// - Fixed per-texel/per-probe seed stream independent of `threads`.
    /// - Deterministic `og_core::math` transcendentals (bit-identical across
    ///   thread counts and platforms).
    /// - Mandatory for `og build` & CAS cook caching.
    CanonicalCpu {
        /// Samples per texel (lightmaps) or rays per probe (volumes).
        samples: u32,
        /// Samples per progressive callback pass (lightmaps).
        pass: u32,
        /// Path vertices past the first.
        bounces: u32,
        /// Run the 4-pass Welford-guided à-trous wavelet denoiser.
        denoise: bool,
        /// Worker threads (`0`: available hardware parallelism).
        threads: usize,
        /// Deterministic base seed.
        seed: u64,
    },
    /// Interactive preview profile (may stop early at `max_seconds`).
    ///
    /// Output always carries `is_preview = true`; `og build` and release cook
    /// hard-reject preview artifacts via [`reject_preview_for_release`].
    PreviewGpu {
        target_samples: u32,
        max_seconds: f32,
        bounces: u32,
        seed: u64,
    },
}

impl Default for BakeProfile {
    fn default() -> Self {
        Self::CanonicalCpu {
            samples: 256,
            pass: 32,
            bounces: 3,
            denoise: true,
            threads: 0,
            seed: 1,
        }
    }
}

impl BakeProfile {
    /// Convenience constructor for a canonical CPU bake with `samples` samples.
    pub fn canonical(samples: u32) -> Self {
        Self::CanonicalCpu {
            samples,
            pass: 32,
            bounces: 3,
            denoise: true,
            threads: 0,
            seed: 1,
        }
    }

    /// Whether this profile produces non-canonical preview output that MUST be
    /// rejected by `og build`.
    #[inline]
    pub const fn is_preview(&self) -> bool {
        matches!(self, Self::PreviewGpu { .. })
    }

    /// Number of path bounces past the first vertex.
    #[inline]
    pub const fn bounces(&self) -> u32 {
        match *self {
            Self::CanonicalCpu { bounces, .. } | Self::PreviewGpu { bounces, .. } => bounces,
        }
    }

    /// Deterministic base RNG seed.
    #[inline]
    pub const fn seed(&self) -> u64 {
        match *self {
            Self::CanonicalCpu { seed, .. } | Self::PreviewGpu { seed, .. } => seed,
        }
    }

    /// Target sample count.
    #[inline]
    pub const fn target_samples(&self) -> u32 {
        match *self {
            Self::CanonicalCpu { samples, .. } => samples,
            Self::PreviewGpu { target_samples, .. } => target_samples,
        }
    }
}

/// Error raised when a non-canonical `PreviewGpu` bake attempts to enter a
/// release build or CAS cook bundle.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BakeOutputError {
    PreviewRejectedInRelease { artifact: String },
}

impl fmt::Display for BakeOutputError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::PreviewRejectedInRelease { artifact } => write!(
                f,
                "preview lightmap/volume '{artifact}' (BakeProfile::PreviewGpu) cannot be shipped by `og build`; re-bake with CanonicalCpu (`og bake lightmaps`)"
            ),
        }
    }
}

impl std::error::Error for BakeOutputError {}

/// Hard release-build gate rejecting any `PreviewGpu` lightmap or volume.
pub fn reject_preview_for_release(artifact: &str, is_preview: bool) -> Result<(), BakeOutputError> {
    if is_preview {
        Err(BakeOutputError::PreviewRejectedInRelease {
            artifact: artifact.to_string(),
        })
    } else {
        Ok(())
    }
}

/// Scans a generated lightmap source file (`content/lightmaps/*.ts`) and
/// rejects it if it carries the `PreviewGpu` marker.
pub fn reject_preview_source_for_release(
    artifact: &str,
    source_text: &str,
) -> Result<(), BakeOutputError> {
    let is_preview = source_text.contains(PREVIEW_MARKER)
        || source_text.contains("preview: true")
        || source_text.contains("\"preview\": true");
    reject_preview_for_release(artifact, is_preview)
}
