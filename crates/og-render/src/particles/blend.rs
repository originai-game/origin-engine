//! How effects blend over the HDR target: the one table particles, effect
//! meshes and strips draw with ([`FxBlend`], og_render_data's `FxLook`),
//! and the effect modules' shared WGSL (fx_look.wgsl, fx_light.wgsl).

use og_render_data::FxBlend;

/// fx_look.wgsl: the looks' numbers, `FxOut`, the air on an effect and
/// what it writes.
pub(crate) const FX_LOOK_WGSL: &str = wgsl!("fx_look.wgsl");
/// fx_light.wgsl: the scene's light on a medium or a surface (after the
/// lit prelude).
pub(crate) const FX_LIGHT_WGSL: &str = wgsl!("fx_light.wgsl");

/// Leaves the HDR target's alpha (its `tonemapped` mask) as it is.
pub(crate) const KEEP_ALPHA: wgpu::BlendComponent = wgpu::BlendComponent {
    src_factor: wgpu::BlendFactor::Zero,
    dst_factor: wgpu::BlendFactor::One,
    operation: wgpu::BlendOperation::Add,
};

/// A composite's second draw where the scene behind it kept its authored
/// colour (an LDR sky, a plate): the HDR target's alpha, the share of the
/// pixel the tone curve takes, moved towards 1 by the fragment's
/// (color.wgsl `tone_share`), the colour kept. The share is not the
/// coverage its colour blends by: light added covers nothing.
pub(crate) const TONE_SHARE: wgpu::BlendState = wgpu::BlendState {
    color: KEEP_ALPHA,
    alpha: wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::One,
        dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
        operation: wgpu::BlendOperation::Add,
    },
};

/// What an effect of `blend` does to the HDR target, its alpha kept
/// (fx_look.wgsl `fx_target` writes for it): premultiplied light over
/// what it hides (the ordered looks and a distortion's shifted scene),
/// the target times its colour, or its colour taken away.
pub(crate) fn blend_state(blend: FxBlend) -> wgpu::BlendState {
    let color = match blend {
        FxBlend::Ordered | FxBlend::Distort => wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
            operation: wgpu::BlendOperation::Add,
        },
        FxBlend::Multiply => wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::Dst,
            dst_factor: wgpu::BlendFactor::Zero,
            operation: wgpu::BlendOperation::Add,
        },
        FxBlend::Subtract => wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::ReverseSubtract,
        },
    };
    wgpu::BlendState {
        color,
        alpha: KEEP_ALPHA,
    }
}

/// The half-resolution target's blend (half_res.rs): premultiplied light
/// added over what each fragment hides, and the transmittance left of the
/// scene behind multiplied in its alpha.
pub(crate) const HALF_RES_BLEND: wgpu::BlendState = wgpu::BlendState {
    color: wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::One,
        dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
        operation: wgpu::BlendOperation::Add,
    },
    alpha: wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::Zero,
        dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
        operation: wgpu::BlendOperation::Add,
    },
};
