//! Persistent targets and texture creation.

use super::*;

/// The size-dependent targets that outlive a frame (imported into the
/// graph): the offscreen output and the TAA history.
pub(crate) struct Persistent {
    pub offscreen: wgpu::Texture,
    pub offscreen_view: wgpu::TextureView,
    /// The offscreen target seen as sRGB when its format is not
    /// ([`crate::linear_view_format`]): where the overlay blends.
    pub offscreen_linear: Option<wgpu::TextureView>,
    /// The offscreen target seen as plain when its format is sRGB
    /// ([`crate::encoded_view_format`]): where the paint pass blends.
    pub offscreen_encoded: Option<wgpu::TextureView>,
    /// TAA history ping-pong: frame `n` writes `history[n % 2]`.
    pub history: Option<[wgpu::TextureView; 2]>,
    /// Whether `history` was created with `STORAGE_BINDING` (needed only when
    /// FSR 3.1 compute resolves into it; omitted on standard TAA to keep
    /// hardware DCC and read-only texture layouts).
    history_storage: bool,
    /// The previous resolved frame's scene depth, copied after the
    /// resolve has finished reading it. Sized to the scene, not output.
    pub taa_depth: Option<((u32, u32), wgpu::TextureView)>,
    /// The previous frame's resolve of the view depth (`depth.resolved`,
    /// copied after the passes after TAA have read it). Sized to the
    /// post chain's frame, the output's under TAAU.
    pub resolved_depth: Option<((u32, u32), wgpu::TextureView)>,
    /// T2x stores the two raw, spatially filtered display frames, never
    /// the temporal resolve. sRGB in SDR; float for resolved HDR output.
    pub smaa_history: Option<[wgpu::TextureView; 2]>,
    /// Screen-space GI's copy of the lit image without TAA (`ssgi.rs`),
    /// with its size: frame `n` copies into `gi[n % 2]` and reads the
    /// other. Made by [`Persistent::ensure_gi`] on the first such frame.
    pub gi: Option<((u32, u32), [wgpu::TextureView; 2])>,
}

impl Persistent {
    /// A target like the offscreen one, for a frame the display is not to show
    /// (`SceneFrame::unseen`).
    pub fn beside(&self, device: &wgpu::Device) -> wgpu::TextureView {
        let like = &self.offscreen;
        let target = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("unseen"),
            size: like.size(),
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: like.format(),
            usage: like.usage(),
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        target.create_view(&Default::default())
    }

    pub fn new(
        device: &wgpu::Device,
        width: u32,
        height: u32,
        output_format: wgpu::TextureFormat,
        twin_format: Option<wgpu::TextureFormat>,
        resolve: TemporalResolve,
    ) -> Persistent {
        let attach_bind =
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING;
        let offscreen = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("offscreen"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: output_format,
            usage: attach_bind | wgpu::TextureUsages::COPY_SRC | wgpu::TextureUsages::COPY_DST,
            view_formats: twin_format.as_slice(),
            texture_binding_view_dimension: None,
        });
        let offscreen_view = offscreen.create_view(&Default::default());
        let view_as = |format| {
            offscreen.create_view(&wgpu::TextureViewDescriptor {
                format: Some(format),
                ..Default::default()
            })
        };
        // The output in its other encoding: sRGB of a plain one, plain of
        // an sRGB one.
        let offscreen_linear = twin_format.filter(|f| f.has_srgb_suffix()).map(view_as);
        let offscreen_encoded = twin_format.filter(|f| !f.has_srgb_suffix()).map(view_as);
        let history = make_taa_history(device, width, height, resolve, false);
        Persistent {
            offscreen,
            offscreen_view,
            offscreen_linear,
            offscreen_encoded,
            history,
            history_storage: false,
            taa_depth: None,
            resolved_depth: None,
            smaa_history: smaa_history(device, width, height, resolve),
            gi: None,
        }
    }

    /// The depth beside the TAA colour history; true when made anew.
    pub fn ensure_taa_depth(&mut self, device: &wgpu::Device, width: u32, height: u32) -> bool {
        if self
            .taa_depth
            .as_ref()
            .is_some_and(|(size, _)| *size == (width, height))
        {
            return false;
        }
        let view = target_texture(
            device,
            "taa previous depth",
            width,
            height,
            DEPTH_FORMAT,
            wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_DST
                | wgpu::TextureUsages::COPY_SRC,
        )
        .create_view(&Default::default());
        self.taa_depth = Some(((width, height), view));
        true
    }

    /// The view depth's resolve history at `size`, the post chain's; true
    /// when made anew (the bindings that read it are made again).
    pub fn ensure_resolved_depth(&mut self, device: &wgpu::Device, size: (u32, u32)) -> bool {
        if self
            .resolved_depth
            .as_ref()
            .is_some_and(|(made, _)| *made == size)
        {
            return false;
        }
        let view = target_texture(
            device,
            "taa resolved depth",
            size.0,
            size.1,
            LINDEPTH_FORMAT,
            wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_DST
                | wgpu::TextureUsages::COPY_SRC,
        )
        .create_view(&Default::default());
        self.resolved_depth = Some((size, view));
        true
    }

    /// The GI's copies at the scene's size; true when they were made anew
    /// (what they hold is not the previous frame's).
    pub fn ensure_gi(&mut self, device: &wgpu::Device, width: u32, height: u32) -> bool {
        if self
            .gi
            .as_ref()
            .is_some_and(|(size, _)| *size == (width, height))
        {
            return false;
        }
        let usage = wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_SRC
            | wgpu::TextureUsages::COPY_DST;
        self.gi = Some((
            (width, height),
            [0, 1].map(|_| {
                target_texture(device, "gi history", width, height, HDR_FORMAT, usage)
                    .create_view(&Default::default())
            }),
        ));
        true
    }
}

impl Persistent {
    /// The temporal history at a new size or resolve (the offscreen target
    /// keeps the output's).
    pub fn resize_history(
        &mut self,
        device: &wgpu::Device,
        width: u32,
        height: u32,
        resolve: TemporalResolve,
    ) {
        self.history = make_taa_history(device, width, height, resolve, self.history_storage);
        self.smaa_history = smaa_history(device, width, height, resolve);
    }

    /// Ensures TAA history textures carry `STORAGE_BINDING` if and only if
    /// `need_storage` (FSR 3.1 compute resolve) requires it; returns `true`
    /// when the history textures were recreated.
    pub fn ensure_history_storage(
        &mut self,
        device: &wgpu::Device,
        (width, height): (u32, u32),
        resolve: TemporalResolve,
        need_storage: bool,
    ) -> bool {
        if resolve != TemporalResolve::Taa {
            self.history_storage = false;
            return false;
        }
        if self.history_storage == need_storage {
            return false;
        }
        self.history_storage = need_storage;
        self.history = make_taa_history(device, width, height, resolve, need_storage);
        true
    }
}

fn make_taa_history(
    device: &wgpu::Device,
    width: u32,
    height: u32,
    resolve: TemporalResolve,
    storage: bool,
) -> Option<[wgpu::TextureView; 2]> {
    (resolve == TemporalResolve::Taa).then(|| {
        let mut usage = wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_SRC
            | wgpu::TextureUsages::COPY_DST;
        if storage {
            // Only needed when FSR 3.1 writes from compute (fsr.rs); omitting
            // it on fragment TAA preserves hardware DCC compression.
            usage |= wgpu::TextureUsages::STORAGE_BINDING;
        }
        [0, 1].map(|_| {
            target_texture(device, "taa history", width, height, HDR_FORMAT, usage)
                .create_view(&Default::default())
        })
    })
}

/// SMAA T2x's two blended frames, in the post chain's float format
/// ([`SMAA_HISTORY_FORMAT`]) whatever the frame's look.
fn smaa_history(
    device: &wgpu::Device,
    width: u32,
    height: u32,
    resolve: TemporalResolve,
) -> Option<[wgpu::TextureView; 2]> {
    (resolve == TemporalResolve::SmaaT2x).then(|| {
        [0, 1].map(|_| {
            target_texture(
                device,
                "smaa history",
                width,
                height,
                SMAA_HISTORY_FORMAT,
                // Copied for a presentation checkpoint (renderer/history.rs).
                wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING
                    | wgpu::TextureUsages::COPY_SRC
                    | wgpu::TextureUsages::COPY_DST,
            )
            .create_view(&Default::default())
        })
    })
}

/// A `width` × `height` texture of `format` from its RGBA8 texels.
pub(crate) fn texture_from_rgba8(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    label: &str,
    width: u32,
    height: u32,
    format: wgpu::TextureFormat,
    rgba: &[u8],
) -> wgpu::TextureView {
    use wgpu::util::DeviceExt;
    device
        .create_texture_with_data(
            queue,
            &wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
                texture_binding_view_dimension: None,
            },
            wgpu::util::TextureDataOrder::LayerMajor,
            rgba,
        )
        .create_view(&Default::default())
}

/// The bloom chain's length for a target size (the first level at half
/// resolution, each next one half the previous).
pub(crate) fn bloom_levels(width: u32, height: u32) -> u32 {
    let (bw, bh) = ((width / 2).max(1), (height / 2).max(1));
    (32 - bw.min(bh).max(1).leading_zeros())
        .saturating_sub(3)
        .clamp(1, MAX_BLOOM_LEVELS)
}

/// Tiled histogram, global bin counts and metered texel (luminance.wgsl).
pub(crate) fn meter_levels() -> u32 {
    3
}
