//! What the Worker hands the engine: cooked files, the textures its
//! transcoders prepared, inflated and decoded bytes, video frames, and the
//! bundle the integrity call reads.

use crate::{
    DECODED_IMAGES, FETCHER, FILES, IMAGE_DECODER, INFLATED, INFLATER, NORMAL_XYRA, ORPHANED,
    REQUESTED, TEXTURES, TRANSCODER, TRANSCODING, UNTRANSCODED, VIDEO,
};
use og_api::wire::{self, VideoCapabilities};
use og_runtime::Fetch;
use wasm_bindgen::prelude::*;

/// `cooked/stream/<name>.ogb`, as the Worker's fetcher tells a pack
/// (`/\/stream\/[^/]+\.ogb$/`).
pub(crate) fn is_stream_pack(path: &str) -> bool {
    path.rsplit_once('/').is_some_and(|(dir, name)| {
        dir.ends_with("/stream") && name.len() > ".ogb".len() && name.ends_with(".ogb")
    })
}

/// `cooked/<sound>.chunk<n>.ogb` or `cooked/<video>.audio#chunk<n>.ogb`:
/// a chunk of a sound cooked in chunks, read once each time its playhead
/// nears it (taken, so the Worker never holds a long track whole).
pub(crate) fn is_sound_chunk(path: &str) -> bool {
    path.strip_suffix(".ogb")
        .and_then(|p| p.rsplit_once(".chunk").or_else(|| p.rsplit_once("#chunk")))
        .is_some_and(|(_, n)| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

/// A streamed video's index (`<id>.stream[720|480|hevc|h264].ogb`), read once.
pub(crate) fn is_video_stream(path: &str) -> bool {
    path.strip_suffix(".ogb").is_some_and(|p| {
        p.ends_with(".stream")
            || p.ends_with(".stream720")
            || p.ends_with(".stream480")
            || p.ends_with(".streamhevc")
            || p.ends_with(".streamh264")
    })
}

/// A streamed video's chunk (`<id>.stream[...].<n>.ogb`), read once and
/// never retained in the wasm heap beside the decoder's copy.
pub(crate) fn is_video_chunk(path: &str) -> bool {
    path.strip_suffix(".ogb")
        .and_then(|p| p.rsplit_once('.'))
        .is_some_and(|(stem, n)| {
            !n.is_empty()
                && n.bytes().all(|b| b.is_ascii_digit())
                && (stem.ends_with(".stream")
                    || stem.ends_with(".stream720")
                    || stem.ends_with(".stream480")
                    || stem.ends_with(".streamhevc")
                    || stem.ends_with(".streamh264"))
        })
}

/// A cooked glTF model's own blob (`<asset>.gltf.ogb`, `<asset>.glb.ogb`).
pub(crate) fn is_model(path: &str) -> bool {
    path.ends_with(".gltf.ogb") || path.ends_with(".glb.ogb")
}

/// A prepared texture's key: its id and og-bundle's
/// `CookedTexture::prepared_key` for the encodings asked for, the key the
/// native cache keeps it under too.
pub(crate) type TextureKey = (String, u64);

/// The key as the Worker's transcoder carries it: `<hash, 16 hex>:<id>`.
fn job_name(key: &TextureKey) -> String {
    format!("{:016x}:{}", key.1, key.0)
}

fn job_key(name: &str) -> Option<TextureKey> {
    let (hash, id) = name.split_once(':')?;
    Some((id.to_string(), u64::from_str_radix(hash, 16).ok()?))
}

/// Whether `texture` is decoded at once rather than by the Worker's
/// transcoders: an RGBA8-coded one.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
fn decoded_at_once(texture: &og_bundle::runtime::CookedTexture) -> bool {
    texture.meta.codec == og_bundle::format::codec::RGBA8 || texture.ktx2.is_empty()
}

/// The texture hook (`Hooks::texture`): the one way a cooked texture is
/// prepared on the web, as the native cache prepares one. An RGBA8-coded
/// texture is decoded at once. A Basis one is answered from what the
/// Worker's transcoders prepared for its key, or handed to them
/// (`og_web_set_transcoder`, a pool of Workers) and `Pending` until they
/// answer. Whichever bundle the runtime read it from, the key is its own.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
pub(crate) fn texture(
    texture: &og_bundle::runtime::CookedTexture,
    formats: Option<&og_render::TextureFormats>,
) -> Fetch<og_render::TextureSource> {
    if decoded_at_once(texture) {
        return match texture.to_texture_data() {
            Ok(t) => Fetch::Ready(og_render::TextureSource::Rgba(t)),
            Err(e) => Fetch::Failed(format!("{}: {e}", texture.id)),
        };
    }
    let key = (texture.id.clone(), texture.prepared_key(formats));
    if TRANSCODING.with(|t| t.borrow().contains(&key)) {
        return Fetch::Pending;
    }
    // A failure is kept, as natively: asking again does not transcode again.
    if let Some(e) = UNTRANSCODED.with(|u| u.borrow().get(&key).cloned()) {
        return Fetch::Failed(e);
    }
    if let Some(mut t) = TEXTURES.with(|t| t.borrow().get(&key).cloned()) {
        if let og_render::TextureSource::Encoded(ref mut u) = t {
            u.opaque =
                texture.meta.kind == og_bundle::format::kind::COLOR && texture.meta.has_alpha == 0;
            u.mean_linear_rgb = Some([
                texture.meta.mean_r,
                texture.meta.mean_g,
                texture.meta.mean_b,
            ]);
            if let Some(chain) = texture.mips
                && chain.width == texture.meta.width
                && chain.height == texture.meta.height
            {
                u.desc.total_mip_levels = chain.levels.max(u.desc.mip_levels);
            }
        }
        return Fetch::Ready(t);
    }
    transcode(texture, formats, key)
}

/// The pending query (`Hooks::texture_pending`): whether [`texture`] would
/// answer `Pending`, the transcode started if it had none, without copying
/// a prepared texture or decoding an RGBA8 one. A texture already handed
/// to the transcoders is asked about by its key alone: the boot's cache
/// fill keeps its record without the KTX2 bytes it handed over
/// (og-runtime `prepare_textures`).
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
pub(crate) fn texture_pending(
    texture: &og_bundle::runtime::CookedTexture,
    formats: Option<&og_render::TextureFormats>,
) -> bool {
    let key = (texture.id.clone(), texture.prepared_key(formats));
    if TRANSCODING.with(|t| t.borrow().contains(&key)) {
        return true;
    }
    if decoded_at_once(texture) {
        return false;
    }
    if UNTRANSCODED.with(|u| u.borrow().contains_key(&key))
        || TEXTURES.with(|t| t.borrow().contains_key(&key))
    {
        return false;
    }
    matches!(transcode(texture, formats, key), Fetch::Pending)
}

/// `texture` handed to the Worker's transcoders under `key`: `Pending`, or
/// why it could not be.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
fn transcode(
    texture: &og_bundle::runtime::CookedTexture,
    formats: Option<&og_render::TextureFormats>,
    key: TextureKey,
) -> Fetch<og_render::TextureSource> {
    TRANSCODER.with(|f| {
        let Some(transcode) = f.borrow().clone() else {
            return Fetch::Failed(format!(
                "{}: no Basis transcoder; the Worker installs one before the engine starts (src/web/boot.ts installTranscoder)",
                texture.id
            ));
        };
        NORMAL_XYRA.with(|set| {
            let mut set = set.borrow_mut();
            if texture.normal_xyra() {
                set.insert(key.clone());
            } else {
                set.remove(&key);
            }
        });
        let called = transcode.call3(
            &JsValue::NULL,
            &JsValue::from_str(&job_name(&key)),
            &js_sys::Uint8Array::from(texture.ktx2.as_slice()),
            &JsValue::from_str(texture.target_format(formats).name()),
        );
        match called {
            Ok(_) => {
                TRANSCODING.with(|t| t.borrow_mut().insert(key));
                Fetch::Pending
            }
            Err(e) => Fetch::Failed(format!("{}: the transcoder threw {e:?}", texture.id)),
        }
    })
}

/// The Worker's `transcode(key, ktx2, target)` (see [`TRANSCODER`]).
#[wasm_bindgen]
pub fn og_web_set_transcoder(transcode: js_sys::Function) {
    TRANSCODER.with(|f| *f.borrow_mut() = Some(transcode));
}

/// A texture the transcoder could not transcode, with the reason (`key` as
/// the transcoder was given it).
#[wasm_bindgen]
pub fn og_web_fail_texture(key: String, reason: String) {
    let Some(key) = job_key(&key) else { return };
    if TRANSCODING.with(|t| t.borrow_mut().remove(&key)) {
        UNTRANSCODED.with(|u| u.borrow_mut().insert(key, reason));
    }
}

thread_local! {
    /// A transcode was lost since the boot's cache fill last asked
    /// ([`og_web_retry_texture`]).
    static LOST: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// A job the transcoder lost before answering it (`key` as the transcoder
/// was given it; its bytes went with a Worker that broke): no longer being
/// transcoded, so the next ask for the texture hands it over again. The
/// boot's cache fill, whose records keep no bytes, reads its textures again
/// to do so.
#[wasm_bindgen]
pub fn og_web_retry_texture(key: String) {
    if let Some(key) = job_key(&key) {
        TRANSCODING.with(|t| t.borrow_mut().remove(&key));
        LOST.with(|l| l.set(true));
    }
}

/// Every prepared copy of the textures `ids`, and any still being prepared
/// (its answer is then dropped).
pub(crate) fn drop_textures(ids: &[String]) {
    NORMAL_XYRA.with(|t| t.borrow_mut().retain(|(id, _)| !ids.contains(id)));
    TEXTURES.with(|t| t.borrow_mut().retain(|(id, _), _| !ids.contains(id)));
    TRANSCODING.with(|t| t.borrow_mut().retain(|(id, _)| !ids.contains(id)));
    UNTRANSCODED.with(|t| t.borrow_mut().retain(|(id, _), _| !ids.contains(id)));
}

/// Drops specific `(id, prepared_key)` entries from the host transcoder cache.
pub(crate) fn drop_texture_keys(keys: &[(String, u64)]) {
    NORMAL_XYRA.with(|t| t.borrow_mut().retain(|k| !keys.contains(k)));
    TEXTURES.with(|t| t.borrow_mut().retain(|k, _| !keys.contains(k)));
    TRANSCODING.with(|t| t.borrow_mut().retain(|k| !keys.contains(k)));
    UNTRANSCODED.with(|t| t.borrow_mut().retain(|k, _| !keys.contains(k)));
}

/// A fetch landed: kept for the engine with the SRI integrity pin it was
/// verified against, or dropped with its textures when its group let go of it
/// meanwhile.
fn land(path: String, file: Result<Vec<u8>, String>, integrity: Option<String>) {
    let pin = integrity.filter(|s| !s.is_empty());
    let matches_request = REQUESTED.with(|r| {
        let mut map = r.borrow_mut();
        match map.get(&path) {
            Some(Some(want)) if file.is_ok() && pin.as_deref() != Some(want.as_str()) => false,
            _ => {
                map.remove(&path);
                true
            }
        }
    });
    if !matches_request {
        return;
    }
    crate::PROGRESS.with(|p| p.borrow_mut().remove(&path));
    if let Some(textures) = ORPHANED.with(|o| o.borrow_mut().remove(&path)) {
        drop_textures(&textures);
        return;
    }
    FILES.with(|f| f.borrow_mut().insert(path, (pin, file)));
}

/// A cooked file the Worker fetched (`path` as the runtime asks for it:
/// `<root>/cooked/<file>`), with the SRI `integrity` pin it was fetched
/// against when pinned.
#[wasm_bindgen]
pub fn og_web_put_file(path: String, bytes: Vec<u8>, integrity: Option<String>) {
    land(path, Ok(bytes), integrity);
}

/// How much of a file the Worker is fetching has arrived: `received`
/// bytes of `total` (0 until the response names its length). Only what
/// the engine asked for counts; a progress for a file that landed or was
/// never asked for is dropped.
#[wasm_bindgen]
pub fn og_web_file_progress(path: String, received: f64, total: f64) {
    if REQUESTED.with(|r| r.borrow().contains_key(&path)) {
        crate::PROGRESS.with(|p| p.borrow_mut().insert(path, (received, total)));
    }
}

/// The Worker's loading screen: `report(engine, stage, fraction, label)`
/// for og.loading.stage and og.loading.done (stage `done`), and
/// `idle(engine)`, true while the renderer has nothing waiting.
#[wasm_bindgen]
pub fn og_web_set_loading(report: js_sys::Function, idle: js_sys::Function) {
    crate::LOADING.with(|l| *l.borrow_mut() = Some((report, idle)));
}

/// A cooked file that could not be fetched, with the reason.
#[wasm_bindgen]
pub fn og_web_fail_file(path: String, reason: String) {
    land(path, Err(reason), None);
}

/// A texture the Worker transcoded to RGBA8 (level 0, rows top to bottom),
/// for `key` as the transcoder was given it. Answers OGWire Result<void>.
/// One nobody waits for any more (its pack was let go of) is
/// dropped.
#[wasm_bindgen]
pub fn og_web_put_texture(
    key: String,
    width: u32,
    height: u32,
    mut rgba: Vec<u8>,
    srgb: bool,
) -> Vec<u8> {
    let Some(key) = job_key(&key) else {
        return wire::encode_result::<()>(Err(format!("{key}: not a transcoder job's key")));
    };
    if !TRANSCODING.with(|t| t.borrow_mut().remove(&key)) {
        return wire::encode_result(Ok(()));
    }
    if NORMAL_XYRA.with(|t| t.borrow().contains(&key)) {
        og_bundle::runtime::decode_normal_xyra(&mut rgba);
    }
    let data = og_render::TextureData {
        width,
        height,
        rgba,
        color_space: if srgb {
            og_render::ColorSpace::Srgb
        } else {
            og_render::ColorSpace::Linear
        },
        mips: og_render::Mips::Generate,
    };
    TEXTURES.with(|t| {
        t.borrow_mut()
            .insert(key, og_render::TextureSource::Rgba(data))
    });
    wire::encode_result(Ok(()))
}

/// A texture the Worker transcoded to the block format `format` (the
/// target the transcoder was given with `key`): every mip level, level 0
/// first, back to back in `levels`. Two-channel formats are linear
/// whatever `srgb` says. Answers OGWire Result<void>, with why the levels were
/// refused (the texture then fails). One nobody waits for any more is
/// dropped.
#[wasm_bindgen]
pub fn og_web_put_texture_encoded(
    key: String,
    format: String,
    width: u32,
    height: u32,
    srgb: bool,
    levels: Vec<u8>,
) -> Vec<u8> {
    let Some(key) = job_key(&key) else {
        return wire::encode_result::<()>(Err(format!("{key}: not a transcoder job's key")));
    };
    if !TRANSCODING.with(|t| t.borrow_mut().remove(&key)) {
        return wire::encode_result(Ok(()));
    }
    let id = key.0.clone();
    let Some(format) = og_render::TextureFormat::from_name(&format) else {
        let reason = format!("{id}: {format} is not a texture format");
        UNTRANSCODED.with(|u| u.borrow_mut().insert(key, reason.clone()));
        return wire::encode_result::<()>(Err(reason));
    };
    let mut split = Vec::new();
    let mut at = 0;
    let mut level = 0;
    while at < levels.len() && level < 32 {
        let n = format.level_bytes(width, height, level);
        let end = (at + n).min(levels.len());
        split.push(levels[at..end].to_vec());
        at = end;
        level += 1;
    }
    let is_xyra = NORMAL_XYRA.with(|t| t.borrow().contains(&key));
    if format == og_render::TextureFormat::Rgba8 && is_xyra {
        for mip in &mut split {
            og_bundle::runtime::decode_normal_xyra(mip);
        }
    }
    let color_space = if srgb && !format.two_channel() {
        og_render::ColorSpace::Srgb
    } else {
        og_render::ColorSpace::Linear
    };
    let mip_levels = split.len() as u32;
    let upload = og_render::TextureUpload {
        desc: og_render::TextureDesc {
            width,
            height,
            format,
            mip_levels,
            total_mip_levels: mip_levels,
            color_space,
            normal_ra: is_xyra
                && format != og_render::TextureFormat::Rgba8
                && !format.two_channel(),
        },
        levels: split,
        opaque: false,
        mean_linear_rgb: None,
    };
    if let Err(e) = upload.desc.validate(&upload.levels) {
        let reason = format!("{id}: {e}");
        UNTRANSCODED.with(|u| u.borrow_mut().insert(key, reason.clone()));
        return wire::encode_result::<()>(Err(reason));
    }
    TEXTURES.with(|t| {
        t.borrow_mut()
            .insert(key, og_render::TextureSource::Encoded(upload))
    });
    wire::encode_result(Ok(()))
}

/// The Worker's `inflate(key, zlibBytes)`, called to inflate a terrain
/// tile away from the engine (a DecompressionStream); it answers later with
/// `og_web_put_inflated` or `og_web_fail_inflated`.
#[wasm_bindgen]
pub fn og_web_set_inflater(inflate: js_sys::Function) {
    INFLATER.with(|f| *f.borrow_mut() = Some(inflate));
}

/// What an inflate the engine started answered.
#[wasm_bindgen]
pub fn og_web_put_inflated(key: f64, bytes: Vec<u8>) {
    INFLATED.with(|m| m.borrow_mut().insert(key as u64, Ok(bytes)));
}

/// An inflate that failed (the engine inflates that tile itself).
#[wasm_bindgen]
pub fn og_web_fail_inflated(key: f64, reason: String) {
    INFLATED.with(|m| m.borrow_mut().insert(key as u64, Err(reason)));
}

/// The Worker's streamed-video decoders and the decoder it chose (read by
/// the wasm32 hooks only).
#[derive(Clone)]
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
pub(crate) struct VideoHost {
    pub stream: js_sys::Function,
    pub frame: js_sys::Function,
    pub chunk: js_sys::Function,
    pub close: js_sys::Function,
    pub error: js_sys::Function,
    pub decoder: og_runtime::VideoDecoder,
}

/// The Worker's streamed-video decoders (packages/engine/src/web/video.ts):
/// `stream(OGWire WebVideoStreamIndex)` takes a stream's index once
/// (`codec` and `config` empty for AV1, else an H.264
/// or HEVC rendition's codec string and record; `table` each frame's
/// offset in its chunk, size and key), `chunk(stream, n, data)` a chunk's
/// units as they land (`data` null: let go), `frame(stream, player, frame,
/// looped)` answers the VideoFrame a player shows now or null, `close(player)`
/// frees an idle decoder, `error(stream, player)` reports a fatal decoder error;
/// `capabilities` is OGWire VideoCapabilities, including codecs in preference
/// order. Returns OGWire Result<Void>; malformed metadata refuses installation.
#[wasm_bindgen]
pub fn og_web_install_video(
    stream: js_sys::Function,
    frame: js_sys::Function,
    chunk: js_sys::Function,
    close: js_sys::Function,
    error: js_sys::Function,
    capabilities: &[u8],
) -> Vec<u8> {
    let capabilities: VideoCapabilities = match wire::decode(Some(capabilities), "capabilities") {
        Ok(value) => value,
        Err(reason) => return wire::encode_result(Err::<(), _>(reason)),
    };
    let decoder = og_runtime::VideoDecoder {
        name: if capabilities.streamed {
            capabilities.decoder
        } else {
            "none".to_string()
        },
        hardware: capabilities.hardware,
        max_width: capabilities.max_width,
        max_height: capabilities.max_height,
        // The runtime adds AV1 itself according to the decoder's cost.
        codecs: capabilities
            .codecs
            .into_iter()
            .filter(|c| c != "av1")
            .collect(),
    };
    VIDEO.with(|v| {
        *v.borrow_mut() = Some(VideoHost {
            stream,
            frame,
            chunk,
            close,
            error,
            decoder,
        });
    });
    wire::encode_result(Ok(()))
}

/// The Worker's `decodeImage(key, bytes)`, called to decode an uncooked
/// image (og.load.imageData) away from the engine with the browser's own
/// decoders; it answers later with `og_web_put_image` or `og_web_fail_image`.
#[wasm_bindgen]
pub fn og_web_set_image_decoder(decode: js_sys::Function) {
    IMAGE_DECODER.with(|f| *f.borrow_mut() = Some(decode));
}

/// What an image decode answered: RGBA8 rows top to bottom.
#[wasm_bindgen]
pub fn og_web_put_image(key: f64, width: u32, height: u32, rgba: Vec<u8>) {
    DECODED_IMAGES.with(|m| {
        m.borrow_mut().insert(
            key as u64,
            Ok(og_runtime::Decoded {
                width,
                height,
                rgba,
            }),
        )
    });
}

/// An image the browser could not decode, and why.
#[wasm_bindgen]
pub fn og_web_fail_image(key: f64, reason: String) {
    DECODED_IMAGES.with(|m| m.borrow_mut().insert(key as u64, Err(reason)));
}

/// The Worker's `fetch(path)`, called for a file nobody fetched yet; it
/// answers later with `og_web_put_file` (a load then completes at a tick
/// boundary).
#[wasm_bindgen]
pub fn og_web_set_fetcher(fetch: js_sys::Function) {
    FETCHER.with(|f| *f.borrow_mut() = Some(fetch));
}

/// The boot's cache fill (og-runtime's `prepare_textures`): the game's
/// bundle's Basis textures asked for through the texture hook, as the
/// engine asks for them later. OGWire WebPreparedTextures; the
/// Worker asks again until none is pending.
#[wasm_bindgen]
pub fn og_web_prepare_textures(engine: u32) -> Vec<u8> {
    if LOST.with(|l| l.replace(false)) {
        og_runtime::reprepare_textures(engine);
    }
    og_api::wire::encode_value(&og_runtime::prepare_textures(engine))
}
