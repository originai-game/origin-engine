//! A texture that shows one frame of footage at a time (og.VideoPlayer,
//! docs/design.md §2.9): the frames are a texture array's layers, held here
//! as the device encodes them, and the scene holds one texture of a frame's
//! size whose contents become the frame shown when it changes. Materials,
//! sprites, the overlay and UI images sample it as any texture, so footage
//! needs no shader of its own and takes one frame of GPU memory, not the
//! whole clip's. Several players of one video each have a texture of their
//! own ([`FrameTexture::view`]): the decoded frames are shared, each view
//! uploads the frame its player shows.
//!
//! A streamed video (decoded as it plays, G3-2) draws into a stream
//! texture instead ([`RenderScene::add_stream_texture`]): a GPU texture of
//! the frame's size, allocated as a render target is (transparent black
//! until its first frame) and written in place as frames are decoded, so a
//! new frame rebinds no material. Natively the host hands each decoded
//! picture's 8-bit 4:2:0 planes to [`RenderScene::write_stream_planes`]:
//! before the next frame draws they are uploaded as three R8 textures (1.5
//! bytes a pixel) and converted into the stream texture by a full-screen
//! draw (`video_yuv.wgsl`), a packed-alpha picture's matte folded in by
//! the same draw, as the web's copy and fold do.

use crate::scene::{RenderScene, TextureFilter, TextureHandle, TextureSource};
use crate::targets::{TargetKind, TargetTexture};
use std::sync::Arc;

/// WGSL module that folds a browser's packed-alpha video frame (colour above,
/// matte below) into an RGBA8 sRGB stream texture.
pub(crate) fn fold_source() -> String {
    concat!(
        wgsl!("common.wgsl"),
        wgsl!("color.wgsl"),
        wgsl!("video_fold.wgsl")
    )
    .to_string()
}

/// WGSL module that converts a decoded picture's 4:2:0 planes (packed
/// alpha folded) into an RGBA8 sRGB stream texture.
pub(crate) fn yuv_source() -> String {
    concat!(
        wgsl!("common.wgsl"),
        wgsl!("color.wgsl"),
        wgsl!("video_yuv.wgsl")
    )
    .to_string()
}

/// A decoded video picture for a stream texture
/// ([`RenderScene::write_stream_planes`]): its 8-bit 4:2:0 planes packed
/// row after row, Y (`width` x `height`), then U and V (each half the
/// size, rounded up), limited range.
#[derive(Clone)]
pub struct StreamPlanes {
    /// The picture's size: the texture's, or twice its height for packed
    /// alpha (the matte as luma below the colour).
    pub width: u32,
    pub height: u32,
    /// BT.601 YCbCr; otherwise BT.709 (what the cook encodes).
    pub bt601: bool,
    pub packed_alpha: bool,
    /// The planes' bytes, shared with the decoder, never copied.
    pub bytes: Arc<dyn AsRef<[u8]> + Send + Sync>,
}

impl std::fmt::Debug for StreamPlanes {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StreamPlanes")
            .field("width", &self.width)
            .field("height", &self.height)
            .field("bt601", &self.bt601)
            .field("packed_alpha", &self.packed_alpha)
            .finish_non_exhaustive()
    }
}

impl StreamPlanes {
    /// The planes' bytes: Y's, then U's and V's.
    pub(crate) fn planes(&self) -> Option<[&[u8]; 3]> {
        let (w, h) = (self.width as usize, self.height as usize);
        let (cw, ch) = (w.div_ceil(2), h.div_ceil(2));
        let b = (*self.bytes).as_ref();
        if b.len() != w * h + 2 * cw * ch {
            return None;
        }
        let (y, uv) = b.split_at(w * h);
        let (u, v) = uv.split_at(cw * ch);
        Some([y, u, v])
    }
}

impl RenderScene {
    /// Adds a streamed video's texture, `width` x `height` 8-bit sRGB,
    /// sampled as any texture; `nearest` samples it texel by texel.
    /// `packed_alpha`: the web's decoded frames are packed alpha (`alpha
    /// true`), twice `height` tall with the matte below the colour, folded
    /// into the texture's alpha on the GPU as they are copied. Natively the
    /// planes say so themselves ([`StreamPlanes::packed_alpha`]).
    pub fn add_stream_texture(
        &mut self,
        width: u32,
        height: u32,
        nearest: bool,
        packed_alpha: bool,
    ) -> TextureHandle {
        let t = self.add_texture_source(TextureSource::Target(TargetTexture {
            width: width.max(1),
            height: height.max(1),
            kind: TargetKind::Stream,
        }));
        if nearest {
            self.set_texture_filter(t, TextureFilter::Nearest);
        }
        #[cfg(target_arch = "wasm32")]
        if packed_alpha {
            self.stream_packed.insert(t.index());
        }
        #[cfg(not(target_arch = "wasm32"))]
        let _ = packed_alpha;
        t
    }

    /// Adds a stream texture handle backed by a 1×1 transparent placeholder
    /// until [`RenderScene::activate_stream_texture`] promotes it when a
    /// player actually needs frames. Keeps hundreds of loaded video assets at
    /// negligible VRAM while preserving stable `TextureHandle`s for snapshots.
    pub fn add_stream_texture_parked(
        &mut self,
        nearest: bool,
        packed_alpha: bool,
    ) -> TextureHandle {
        let t = self.add_texture_source(TextureSource::Rgba(crate::TextureData {
            width: 1,
            height: 1,
            rgba: vec![0, 0, 0, 0],
            color_space: crate::ColorSpace::Srgb,
            mips: crate::Mips::None,
        }));
        if nearest {
            self.set_texture_filter(t, TextureFilter::Nearest);
        }
        #[cfg(target_arch = "wasm32")]
        if packed_alpha {
            self.stream_packed.insert(t.index());
        }
        #[cfg(not(target_arch = "wasm32"))]
        let _ = packed_alpha;
        t
    }

    /// Ensures `handle` is backed by a `width` × `height` `TargetKind::Stream`
    /// GPU texture (promoting from parked or resizing on ABR quality switches).
    /// Returns `true` if the backing was newly allocated or resized.
    pub fn activate_stream_texture(
        &mut self,
        handle: TextureHandle,
        width: u32,
        height: u32,
        nearest: bool,
        packed_alpha: bool,
    ) -> bool {
        let i = handle.index();
        let (w, h) = (width.max(1), height.max(1));
        if matches!(
            self.texture_source(i),
            Ok(TextureSource::Target(t)) if t.kind == TargetKind::Stream && t.width == w && t.height == h
        ) && self.texture_live(i)
        {
            return false;
        }
        self.stream_frames.remove(&i);
        #[cfg(target_arch = "wasm32")]
        if let Some(old) = self.stream_external.get_mut().remove(&i) {
            old.close();
        }
        if !self.replace_texture(
            handle,
            TextureSource::Target(TargetTexture {
                width: w,
                height: h,
                kind: TargetKind::Stream,
            }),
        ) {
            return false;
        }
        self.set_texture_filter(
            handle,
            if nearest {
                TextureFilter::Nearest
            } else {
                TextureFilter::Linear
            },
        );
        #[cfg(target_arch = "wasm32")]
        if packed_alpha {
            self.stream_packed.insert(i);
        } else {
            self.stream_packed.remove(&i);
        }
        #[cfg(not(target_arch = "wasm32"))]
        let _ = packed_alpha;
        true
    }

    /// Releases the full-resolution stream GPU texture behind `handle`,
    /// replacing it with a 1×1 transparent placeholder and dropping any staged
    /// CPU/VideoFrame buffers while keeping the handle live.
    pub fn park_stream_texture(&mut self, handle: TextureHandle) -> bool {
        let i = handle.index();
        let is_stream = matches!(
            self.texture_source(i),
            Ok(TextureSource::Target(t)) if t.kind == TargetKind::Stream
        );
        if !is_stream {
            return false;
        }
        self.stream_frames.remove(&i);
        #[cfg(target_arch = "wasm32")]
        if let Some(old) = self.stream_external.get_mut().remove(&i) {
            old.close();
        }
        self.replace_texture(
            handle,
            TextureSource::Rgba(crate::TextureData {
                width: 1,
                height: 1,
                rgba: vec![0, 0, 0, 0],
                color_space: crate::ColorSpace::Srgb,
                mips: crate::Mips::None,
            }),
        )
    }

    /// Shows `planes` (a picture of the texture's width and height, twice
    /// its height when packed alpha) in a stream texture from the next
    /// frame on. False for a handle that is not a live stream texture or a
    /// picture of another size.
    pub fn write_stream_planes(&mut self, handle: TextureHandle, planes: StreamPlanes) -> bool {
        let i = handle.index();
        let Ok(TextureSource::Target(t)) = self.texture_source(i) else {
            return false;
        };
        let tall = if planes.packed_alpha {
            t.height * 2
        } else {
            t.height
        };
        if t.kind != TargetKind::Stream
            || !self.texture_live(i)
            || planes.width != t.width
            || planes.height != tall
            || planes.planes().is_none()
        {
            return false;
        }
        self.stream_serial += 1;
        let serial = self.stream_serial;
        self.stream_frames.insert(i, (serial, planes));
        true
    }

    /// On the web: shows a decoded VideoFrame (its display size the
    /// texture's) in a stream texture from the next frame on; the renderer
    /// copies it on the GPU and closes it, as it closes a frame this one
    /// replaces before it was drawn. False (the frame closed) for a handle
    /// that is not a live stream texture.
    #[cfg(target_arch = "wasm32")]
    pub fn write_stream_frame(
        &mut self,
        handle: TextureHandle,
        frame: wgpu::web_sys::VideoFrame,
    ) -> bool {
        let i = handle.index();
        let ok = matches!(self.texture_source(i), Ok(TextureSource::Target(t)) if t.kind == TargetKind::Stream)
            && self.texture_live(i);
        if !ok {
            frame.close();
            return false;
        }
        if let Some(old) = self.stream_external.get_mut().insert(i, frame) {
            old.close();
        }
        true
    }

    /// The web's VideoFrames waiting for their copy (the renderer takes them).
    #[cfg(target_arch = "wasm32")]
    pub(crate) fn stream_external_cell(
        &self,
    ) -> &std::cell::RefCell<std::collections::BTreeMap<usize, wgpu::web_sys::VideoFrame>> {
        &self.stream_external
    }

    /// Each stream texture's newest picture and its serial.
    pub(crate) fn stream_frames(&self) -> &std::collections::BTreeMap<usize, (u64, StreamPlanes)> {
        &self.stream_frames
    }
}
use crate::texture_array::{TextureArrayData, TextureArrayInfo};

/// The frames and the texture that shows one of them.
pub struct FrameTexture {
    /// Shared by every view of the video.
    layers: std::rc::Rc<Vec<TextureSource>>,
    texture: TextureHandle,
    shown: usize,
    info: TextureArrayInfo,
}

impl FrameTexture {
    /// Adds the texture to `scene`, showing frame 0; `nearest` samples it
    /// texel by texel (pixel-art footage). Refused when the frames disagree.
    pub fn new(
        scene: &mut RenderScene,
        frames: TextureArrayData,
        nearest: bool,
    ) -> Result<FrameTexture, String> {
        let info = frames.info()?;
        let texture = scene.add_texture_source(frames.layers[0].clone());
        if nearest {
            scene.set_texture_filter(texture, TextureFilter::Nearest);
        }
        Ok(FrameTexture {
            layers: std::rc::Rc::new(frames.layers),
            texture,
            shown: 0,
            info,
        })
    }

    /// Another texture of the same frames, showing frame 0 (a second
    /// player of the video): its own upload, the frames not copied.
    pub fn view(&self, scene: &mut RenderScene) -> FrameTexture {
        let texture = scene.add_texture_source(self.layers[0].clone());
        let filter = scene.texture_filter(self.texture);
        scene.set_texture_filter(texture, filter);
        FrameTexture {
            layers: self.layers.clone(),
            texture,
            shown: 0,
            info: self.info,
        }
    }

    /// The texture that shows the frame.
    pub fn texture(&self) -> TextureHandle {
        self.texture
    }

    /// The frames' shape and the bytes they take as encoded.
    pub fn info(&self) -> TextureArrayInfo {
        self.info
    }

    /// The frame the texture shows.
    pub fn shown(&self) -> usize {
        self.shown
    }

    /// Shows `frame` (past the last, the last): the texture is uploaded
    /// again before the next frame only when it changed. Whether it did.
    pub fn show(&mut self, scene: &mut RenderScene, frame: usize) -> bool {
        let frame = frame.min(self.layers.len() - 1);
        if frame == self.shown {
            return false;
        }
        let replaced = match &self.layers[frame] {
            TextureSource::Rgba(t) => scene.set_texture(self.texture, t.clone()),
            TextureSource::Encoded(u) => scene.set_texture_upload(self.texture, u.clone()),
            TextureSource::Target(_) => false,
        };
        if replaced {
            self.shown = frame;
        }
        replaced
    }
}
