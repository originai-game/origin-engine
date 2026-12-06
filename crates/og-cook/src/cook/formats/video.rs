//! Footage: a checked `file.video` TS declaration naming an `.mp4`, `.webm` or `.mov`,
//! cooked by `ffmpeg` (docs/design.md §2.9). A clip (the default, for
//! short loops) cooks to
//!
//! - `<id>`: an `og.Video` blob ([`format::VideoMeta`]: size, frames, fps,
//!   seconds, whether it has sound, `streamed` 0);
//! - `<id>#frames`: an `og.TextureArray` of its frames, one layer per frame
//!   (`<id>#frames#layer<n>`, each a KTX2 texture of the video's `kind`, one
//!   mip level), which `og.load.video` uploads as one 2D-array texture;
//! - `<id>#audio`: its sound track as an `og.Sound` (QOA, 48 kHz stereo),
//!   when it has one and `audio` is not `false`.
//!
//! ```ts
//! import {file} from '@origingame/engine/author';
//! export default file.video({
//!   source: 'assets/clips/intro.mp4', fps: 30, maxSeconds: 8,
//!   size: [320, 180], kind: 'color', audio: true, loudness: -16,
//!   aiGenerated: true, placeholder: true, alpha: true,
//! });
//! ```
//!
//! `alpha: true` keeps the source's alpha channel (refused for a source
//! without one); without it every frame is opaque. A clip's layers hold
//! it. A stream's codecs carry no alpha, so each unit is a picture twice
//! the frame's height (packed alpha): the colour above, the alpha below as
//! luma (limited range, neutral chroma), its 4:2:0 chroma rows split
//! cleanly at the even height. rav1d folds the lower half into the frame's
//! alpha natively and for the poster (og-video's `Decoder::packed_alpha`);
//! on the web og-render does it on the GPU after the browser's copy.
//!
//! A stream (`stream: true`: long footage, decoded as it plays) cooks to
//!
//! - `<id>`: the `og.Video` blob, `streamed` 1, `codec` AV1;
//! - `<id>#stream`: an `og.VideoStream` ([`format::VideoStreamMeta`]): the
//!   index of the source encoded by ffmpeg to AV1 (8-bit 4:2:0, BT.709
//!   limited range, one temporal unit per frame, a key frame every
//!   `keyframe` seconds), read from the IVF ffmpeg writes
//!   ([`og_video::ivf`]) into the engine's own blobs, so no container is
//!   read at run time: each frame's place in its chunk and the codec's
//!   configuration. Its units are in its chunks `<id>#stream.<n>`
//!   (`og.VideoChunk`, [`format::VideoChunkMeta`]), each `chunk` seconds
//!   from a key frame on. Neither is in the startup bundle: the runtime
//!   fetches the index when a player first wants a frame, and each chunk
//!   ahead of the players that need it;
//! - `<id>#stream720`, beside a stream larger than 1280x720 (720x1280 portrait), with its chunks: the same at
//!   that size or less (its aspect kept), which the web's software
//!   fallback decoder plays instead (it holds 30 fps at 720p, not 1080p);
//! - `<id>#streamhevc` and `<id>#streamh264` with their chunks, as
//!   `renditions` names them (HEVC by default): the same frames and chunks in HEVC (ffmpeg's `libx265`) or
//!   H.264 (`libx264`), with no B-frames, read from the MP4 ffmpeg writes
//!   ([`og_video::mp4`]), for a browser whose WebCodecs decodes no AV1 but
//!   decodes these (Safari on devices without AV1 hardware). Only the web
//!   host reads them; an executor always decodes the AV1;
//! - `<id>#poster`: frame 0 as rav1d decodes it, a texture of the video's
//!   kind, shown until the stream's first frame and on a host with no AV1
//!   decoder;
//! - `<id>#audio`: its sound track as an Opus `og.Sound` (48 kHz).
//!
//! ```ts
//! import {file} from '@origingame/engine/author';
//! export default file.video({
//!   source: 'assets/clips/film.mp4', stream: true, maxSeconds: 600,
//!   size: [1280, 720], keyframe: 1, chunk: 6, crf: 32, crf720: 38,
//!   renditions: ['hevc', 'h264'], loudness: -16, aiGenerated: true,
//! });
//! ```
//!
//! `loudness` runs ffmpeg's `loudnorm` on the sound so AI-generated clips,
//! whose levels vary, all play at one target (−16 LUFS for streaming, −14
//! louder). `aiGenerated` sets VideoInfo.aiGenerated, which a game or store
//! reads to label the footage.
//!
//! The encoder is ffmpeg's `libsvtav1`, else `libaom-av1` (`og doctor`
//! names the one it finds); the stamp covers which, as they write different
//! bytes. A rendition's quality follows `crf` ([`Rendition::crf`]: x264's
//! 23 and x265's 26 at AV1's 32). An ffmpeg without `libx265` cooks no
//! HEVC rendition by default and says so; one a file names is refused.
//!
//! The frame count is `ceil(min(duration, maxSeconds) · fps)`, at most 256
//! (a texture array's layers): frame n is the source at `n / fps` seconds
//! (ffmpeg's `fps` filter), resized with bicubic filtering. The cook reads
//! the source's duration, size and streams with `ffprobe` when it plans and
//! decodes once per source when it cooks (`OG_FFMPEG`, `OG_FFPROBE`, else
//! PATH; `og doctor` reports them). The frames are what this ffmpeg decodes:
//! another ffmpeg version may round a pixel differently, so a reference
//! frame is recorded with the cook it was made with.

use super::texture;
use super::{
    ActionKey, CookError, Cx, Exec, Job, KindDef, Out, PlanState, Planned, Source, TextureOptions,
    audio, stamp, texture_array,
};
use crate::format::{self, Area, BlobKind, VideoMeta, row_hash};
use og_blob::BlobWriter;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex, OnceLock};

mod frames;
mod input;
mod jobs;
mod poster;
mod sound;
mod stream;
pub use frames::{Decoded, cook_array, cook_frame, frames_id};
pub use input::read;
pub(crate) use input::{Prepared, declaration};
pub(crate) use jobs::{KINDS, VIDEO};
pub use poster::cook_poster;
pub use sound::{
    STREAM_AUDIO_CHUNK_BLOCKS, audio_id, audio_locale_id, audio_wav, expected_audio_frames,
    stream_audio_chunking,
};
use stream::codec_name;
pub use stream::{
    Encoded, av1_encoder, coded_height, cook_chunk, cook_stream, has_encoder, stream_encoder,
};

/// The most frames a video keeps: a texture array's layers.
pub const MAX_FRAMES: u32 = super::texture_array::MAX_LAYERS as u32;

/// Past this many bytes of cooked frames the cook warns.
pub const BUDGET_BYTES: u64 = 64 << 20;

/// The widest frame a clip keeps unless `size` says otherwise.
const DEFAULT_MAX_WIDTH: u32 = 1024;

/// The widest frame a stream keeps unless `size` says otherwise.
const DEFAULT_STREAM_WIDTH: u32 = 1920;

/// A parsed video file.
#[derive(Clone, Debug, PartialEq)]
pub struct VideoDecl {
    /// Canonical source path under the owning module's assets/ or sources/.
    pub source: String,
    pub fps: u32,
    pub max_seconds: f64,
    /// `None`: the source's own (capped at [`DEFAULT_MAX_WIDTH`] wide).
    pub size: Option<(u32, u32)>,
    pub kind: u32,
    pub audio: bool,
    /// Streamed: AV1 decoded as it plays, not a texture array.
    pub stream: bool,
    /// A stream's seconds from one key frame to the next.
    pub keyframe: f64,
    /// A stream's seconds per chunk (`chunk`, rounded to whole key frame
    /// intervals): what a player fetches at a time.
    pub chunk: f64,
    /// A stream's AV1 constant rate factor, 0..=63.
    pub crf: u32,
    /// Its 720p rendition's (`crf720`); `None`: [`RENDITION_CRF`] more than
    /// `crf`, at most 63.
    pub crf720: Option<u32>,
    /// The renditions beside a stream's AV1 (`renditions`); `None`: HEVC
    /// where this ffmpeg encodes it.
    pub renditions: Option<Vec<Rendition>>,
    /// Integrated loudness target in LUFS (`loudness`), applied to the
    /// sound with ffmpeg's `loudnorm` (EBU R128) so every clip plays at
    /// the same level; `None`: the source's own. −16 to 0, typically −16
    /// (streaming) or −14.
    pub loudness: Option<f64>,
    /// `aiGenerated true`: the footage was made by a generative model.
    /// VideoInfo.aiGenerated carries it, so a game or store can label it.
    pub ai_generated: bool,
    /// `placeholder true`: stand-in footage to replace (the skeleton's
    /// clip). Cooked as any other; `og inspect flow` reports it.
    pub placeholder: bool,
    /// `alpha true`: the frames keep the source's alpha (a stream's units
    /// pack it below the colour); otherwise they are opaque.
    pub alpha: bool,
    /// Maximum longest side in pixels for a stream's `#poster` thumbnail
    /// (default 480; 0 keeps full resolution).
    pub poster_size: u32,
    /// Alternate localized audio tracks (`audioLocale "<tag>" "<path>"`).
    pub audio_locales: Vec<(String, String)>,
    /// `lowRendition true`: a stream also cooks its 480p rendition
    /// (`<id>#stream480`, og.video.setQuality's `low`). Off by default: it is
    /// one more AV1 encode of every stream, and `low` falls back to 720p.
    pub low_rendition: bool,
}

/// A stream's copy in a codec other than AV1, for browsers whose WebCodecs
/// decodes no AV1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rendition {
    Hevc,
    H264,
}

impl Rendition {
    /// Its word in `renditions`, and its output's suffix (`<id>#stream<word>`).
    pub fn word(self) -> &'static str {
        match self {
            Rendition::Hevc => "hevc",
            Rendition::H264 => "h264",
        }
    }

    /// The ffmpeg encoder that writes it.
    pub fn encoder(self) -> &'static str {
        match self {
            Rendition::Hevc => "libx265",
            Rendition::H264 => "libx264",
        }
    }

    /// Its [`format::video_codec`].
    pub fn codec(self) -> u32 {
        match self {
            Rendition::Hevc => format::video_codec::HEVC,
            Rendition::H264 => format::video_codec::H264,
        }
    }

    /// Its encoder's crf for a stream of AV1 `crf`: linear, x264's 23 and
    /// x265's 26 (their defaults' look) at AV1's default 32, at most 51.
    pub fn crf(self, crf: u32) -> u32 {
        let at32 = match self {
            Rendition::Hevc => 26,
            Rendition::H264 => 23,
        };
        ((crf * at32 + 16) / 32).min(51)
    }
}

/// How much coarser the 720p rendition is encoded than its stream by
/// default: it is the web fallback's copy, fetched only where the browser
/// cannot decode AV1, so it is kept small (a 1080p stream's rendition at
/// the same crf was 70% of the stream's bytes).
pub const RENDITION_CRF: u32 = 6;

/// Default maximum longest side for a stream's `#poster` texture.
pub const DEFAULT_POSTER_SIZE: u32 = 480;

impl VideoDecl {
    /// The 720p rendition's crf.
    pub fn rendition_crf(&self) -> u32 {
        self.crf720
            .unwrap_or_else(|| (self.crf + RENDITION_CRF).min(63))
    }

    /// The 480p low-quality ABR rendition's crf.
    pub fn low_crf(&self) -> u32 {
        (self.rendition_crf() + 4).min(63)
    }
}

/// What `ffprobe` says of a source.
#[derive(Clone, Debug, PartialEq)]
pub struct Probe {
    pub duration: f64,
    pub width: u32,
    pub height: u32,
    pub has_audio: bool,
    /// The video stream's codec (`ffprobe`'s `codec_name`).
    pub codec: String,
    /// Whether its pixels carry alpha: an alpha pixel format, or a WebM's
    /// `alpha_mode` tag (VP8 and VP9 keep alpha beside the picture).
    pub has_alpha: bool,
}

/// What a video cooks to, decided when the cook plans.
#[derive(Clone, Debug, PartialEq)]
pub struct VideoPlan {
    pub decl: VideoDecl,
    pub probe: Probe,
    pub size: (u32, u32),
    pub frames: u32,
    /// Whether `<id>#audio` is cooked.
    pub audio: bool,
    /// A stream's AV1 encoder (`libsvtav1` or `libaom-av1`); empty for a clip.
    /// A rendition's plan: its encoder (`libx265` or `libx264`).
    pub encoder: String,
    /// A stream's renditions this ffmpeg encodes (set when the cook plans).
    pub renditions: Vec<Rendition>,
    /// The default renditions this ffmpeg cannot encode (said, not refused).
    pub missing: Vec<Rendition>,
    /// Set in a rendition's own plan ([`rendition_plan`]).
    pub rendition: Option<Rendition>,
}

impl VideoPlan {
    /// What the stamp covers besides the source's bytes.
    pub fn describe(&self) -> String {
        let mut d = format!(
            "video 3 fps {} max {} size {}x{} frames {} kind {} audio {}",
            self.decl.fps,
            self.decl.max_seconds,
            self.size.0,
            self.size.1,
            self.frames,
            self.decl.kind,
            self.audio
        );
        if let Some(r) = self.rendition {
            d.push_str(&format!(
                " stream {} {} keyframe {} crf {}",
                r.word(),
                self.encoder,
                self.decl.keyframe,
                r.crf(self.decl.crf)
            ));
        } else if self.decl.stream {
            d.push_str(&format!(
                " stream av1 {} keyframe {} crf {} crf720 {} poster {}",
                self.encoder,
                self.decl.keyframe,
                self.decl.crf,
                self.decl.rendition_crf(),
                self.decl.poster_size
            ));
        }
        if self.decl.stream {
            d.push_str(&format!(" chunk {}", self.chunk_frames()));
        }
        if let Some(i) = self.decl.loudness {
            d.push_str(&format!(" loudness {i}"));
        }
        if self.decl.ai_generated {
            d.push_str(" ai");
        }
        if self.decl.alpha {
            d.push_str(" alpha");
        }
        for (tag, path) in &self.decl.audio_locales {
            d.push_str(&format!(" audioLocale {tag}={path}"));
        }
        d
    }

    /// Frames from one key frame to the next.
    pub fn key_interval(&self) -> u32 {
        ((self.decl.keyframe * f64::from(self.decl.fps)).round() as u32).max(1)
    }

    /// Frames in each of a stream's chunks but the last: whole key
    /// intervals, about `chunk` seconds of footage.
    pub fn chunk_frames(&self) -> u32 {
        let k = self.key_interval();
        let per = (self.decl.chunk * f64::from(self.decl.fps) / f64::from(k)).round() as u32;
        k * per.max(1)
    }

    /// A stream's chunks (`<stream id>.<n>`).
    pub fn chunks(&self) -> u32 {
        self.frames.div_ceil(self.chunk_frames())
    }
}

/// Seconds of footage in a stream's chunk by default (`chunk`): what a
/// player fetches at a time, ahead of where it plays (og-video's
/// `stream::LEAD`).
pub const CHUNK_SECONDS: f64 = 6.0;

/// The `ffmpeg` the cook runs: `OG_FFMPEG`, else on PATH.
pub fn ffmpeg_bin() -> PathBuf {
    std::env::var_os("OG_FFMPEG")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("ffmpeg"))
}

/// The `ffprobe`: `OG_FFPROBE`, else beside `OG_FFMPEG`, else on PATH.
pub fn ffprobe_bin() -> PathBuf {
    if let Some(p) = std::env::var_os("OG_FFPROBE") {
        return PathBuf::from(p);
    }
    if let Some(f) = std::env::var_os("OG_FFMPEG") {
        let f = PathBuf::from(f);
        let name = f
            .file_name()
            .map(|n| n.to_string_lossy().replacen("ffmpeg", "ffprobe", 1))
            .unwrap_or_else(|| "ffprobe".into());
        return f.with_file_name(name);
    }
    PathBuf::from("ffprobe")
}

const NO_FFMPEG: &str = "a video is cooked by ffmpeg and ffprobe: install ffmpeg (apt install ffmpeg, brew install ffmpeg) or set OG_FFMPEG and OG_FFPROBE (og doctor says what it finds)";

/// The source's duration, size and whether it has sound.
pub fn probe(path: &Path) -> Result<Probe, String> {
    let out = Command::new(ffprobe_bin())
        .args([
            "-v",
            "error",
            "-print_format",
            "json",
            "-show_format",
            "-show_streams",
        ])
        .arg(path)
        .output()
        .map_err(|e| format!("{NO_FFMPEG} ({e})"))?;
    if !out.status.success() {
        return Err(format!(
            "ffprobe cannot read {}: {}",
            path.display(),
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    let v: serde_json::Value =
        serde_json::from_slice(&out.stdout).map_err(|e| format!("ffprobe's answer: {e}"))?;
    let streams = v["streams"].as_array().cloned().unwrap_or_default();
    let video = streams
        .iter()
        .find(|s| s["codec_type"] == "video")
        .ok_or_else(|| format!("{} has no video stream", path.display()))?;
    let num = |x: &serde_json::Value| {
        x.as_f64()
            .or_else(|| x.as_str().and_then(|s| s.parse().ok()))
    };
    let duration = num(&v["format"]["duration"])
        .or_else(|| num(&video["duration"]))
        .filter(|d| *d > 0.0)
        .ok_or_else(|| format!("{}: ffprobe gives no duration", path.display()))?;
    let pix = video["pix_fmt"].as_str().unwrap_or_default();
    let has_alpha = ["yuva", "gbrap", "ya8", "ya16", "pal8"]
        .iter()
        .any(|p| pix.starts_with(p))
        || ["rgba", "bgra", "argb", "abgr"]
            .iter()
            .any(|p| pix.contains(p))
        || video["tags"]["alpha_mode"].as_str() == Some("1")
        || video["tags"]["ALPHA_MODE"].as_str() == Some("1");
    Ok(Probe {
        duration,
        width: video["width"].as_u64().unwrap_or(0) as u32,
        height: video["height"].as_u64().unwrap_or(0) as u32,
        has_audio: streams.iter().any(|s| s["codec_type"] == "audio"),
        codec: video["codec_name"].as_str().unwrap_or_default().to_string(),
        has_alpha,
    })
}

/// What the video cooks to.
pub fn plan(decl: &VideoDecl, probe: Probe, encoder: &str) -> Result<VideoPlan, String> {
    let widest = if decl.stream {
        DEFAULT_STREAM_WIDTH
    } else {
        DEFAULT_MAX_WIDTH
    };
    let size = match decl.size {
        Some(s) => s,
        None => {
            if probe.width == 0 || probe.height == 0 {
                return Err(
                    "ffprobe gives no frame size: name one with `size: [width, height]`".into(),
                );
            }
            let w = probe.width.min(widest);
            // Even, as most codecs keep them.
            let h = ((u64::from(probe.height) * u64::from(w) / u64::from(probe.width)) as u32)
                .max(2)
                & !1;
            (w & !1, h)
        }
    };
    if decl.alpha && !probe.has_alpha {
        return Err(format!(
            "`alpha: true`, but {} carries no alpha ({}): export it with alpha (ProRes 4444, QuickTime Animation, PNG in .mov, or VP9 WebM with alpha), or leave alpha out",
            decl.source,
            if probe.codec.is_empty() {
                "its codec is unknown"
            } else {
                probe.codec.as_str()
            }
        ));
    }
    let seconds = probe.duration.min(decl.max_seconds);
    let frames = ((seconds * f64::from(decl.fps)) - 1e-6).ceil().max(1.0) as u32;
    if decl.stream && (size.0 % 2 != 0 || size.1 % 2 != 0 || size.0 < 64 || size.1 < 64) {
        return Err(format!(
            "a stream's size is even (4:2:0) and at least 64x64 (SVT-AV1's least): {}x{}; a smaller video is a clip",
            size.0, size.1
        ));
    }
    if frames > MAX_FRAMES && !decl.stream {
        return Err(format!(
            "{seconds:.2} s at {} fps is {frames} frames; a clip keeps at most {MAX_FRAMES} (a texture array's layers): stream it (`stream: true`), or lower fps or maxSeconds (at {} fps, maxSeconds {:.2})",
            decl.fps,
            decl.fps,
            f64::from(MAX_FRAMES) / f64::from(decl.fps)
        ));
    }
    Ok(VideoPlan {
        audio: decl.audio && probe.has_audio,
        decl: decl.clone(),
        probe,
        size,
        frames,
        encoder: if decl.stream {
            encoder.to_string()
        } else {
            String::new()
        },
        renditions: Vec::new(),
        missing: Vec::new(),
        rendition: None,
    })
}

/// The `og.Video` blob.
pub fn cook_meta(plan: &VideoPlan, stamp: u64) -> Result<(Vec<u8>, Vec<String>), CookError> {
    let meta = VideoMeta {
        width: plan.size.0,
        height: plan.size.1,
        frames: plan.frames,
        fps: plan.decl.fps,
        seconds: plan.frames as f32 / plan.decl.fps as f32,
        audio: u32::from(plan.audio),
        kind: plan.decl.kind,
        streamed: u32::from(plan.decl.stream),
        codec: if plan.decl.stream {
            format::video_codec::AV1
        } else {
            0
        },
        ai_generated: u32::from(plan.decl.ai_generated),
        alpha: u32::from(plan.decl.alpha),
    };
    let mut w = BlobWriter::new(format::Video::type_hash(), stamp);
    w.table("meta", &[meta], row_hash::<VideoMeta>());
    let raw = u64::from(plan.size.0) * u64::from(plan.size.1) * 4 * u64::from(plan.frames);
    if plan.decl.stream {
        return Ok((
            w.finish(),
            vec![format!(
                "video: streamed, {} frames of {}x{} at {} fps ({:.2} s of {:.2} s, {}), AV1 by {}{}, a key frame every {} frames{}{}",
                plan.frames,
                plan.size.0,
                plan.size.1,
                plan.decl.fps,
                meta.seconds,
                plan.probe.duration,
                plan.decl.source,
                plan.encoder,
                plan.renditions
                    .iter()
                    .map(|r| format!(", {} by {}", codec_name(r.codec()), r.encoder()))
                    .collect::<String>(),
                plan.key_interval(),
                if plan.audio {
                    ", with sound (Opus)"
                } else {
                    ""
                },
                plan.missing
                    .iter()
                    .map(|r| format!("; no {} rendition: this ffmpeg has no {}, so a browser without AV1 plays the slower software decoder", codec_name(r.codec()), r.encoder()))
                    .collect::<String>()
            )],
        ));
    }
    Ok((
        w.finish(),
        vec![format!(
            "video: {} frames of {}x{} at {} fps ({:.2} s of {:.2} s, {}), {:.1} MiB as RGBA8{}",
            plan.frames,
            plan.size.0,
            plan.size.1,
            plan.decl.fps,
            meta.seconds,
            plan.probe.duration,
            plan.decl.source,
            raw as f64 / f64::from(1u32 << 20),
            if plan.audio { ", with sound" } else { "" }
        )],
    ))
}

/// The id of a stream's units.
pub fn stream_id(id: &str) -> String {
    format!("{id}#stream")
}

/// The id of a stream's rendition for the web's software fallback (beside
/// a stream larger than 720p: `og_video::stream::fallback_size`).
pub fn stream_fallback_id(id: &str) -> String {
    format!("{id}#stream720")
}

/// The id of a stream's low-bitrate ABR rendition (`og_video::stream::low_size`).
pub fn stream_low_id(id: &str) -> String {
    format!("{id}#stream480")
}

/// The plan of a stream's fallback rendition: the same, at `size`.
pub fn fallback_plan(plan: &VideoPlan, size: (u32, u32)) -> VideoPlan {
    let mut decl = plan.decl.clone();
    decl.crf = decl.rendition_crf();
    VideoPlan {
        size,
        decl,
        ..plan.clone()
    }
}

/// The plan of a stream's 480p low-bitrate rendition: the same, at `size`.
pub fn low_plan(plan: &VideoPlan, size: (u32, u32)) -> VideoPlan {
    let mut decl = plan.decl.clone();
    decl.crf = decl.low_crf();
    VideoPlan {
        size,
        decl,
        ..plan.clone()
    }
}

/// The id of a stream's rendition in `r` (`<id>#streamhevc`, `<id>#streamh264`).
pub fn rendition_id(id: &str, r: Rendition) -> String {
    format!("{id}#stream{}", r.word())
}

/// The plan of a stream's rendition in `r`: the same frames by its encoder.
pub fn rendition_plan(plan: &VideoPlan, r: Rendition) -> VideoPlan {
    VideoPlan {
        encoder: r.encoder().to_string(),
        rendition: Some(r),
        renditions: Vec::new(),
        missing: Vec::new(),
        ..plan.clone()
    }
}

/// The renditions a stream cooks, and the default ones this ffmpeg cannot
/// encode; refused when one the file names cannot be encoded.
pub fn renditions(decl: &VideoDecl) -> Result<(Vec<Rendition>, Vec<Rendition>), String> {
    let has = |r: Rendition| has_encoder(r.encoder());
    match &decl.renditions {
        None => Ok(if has(Rendition::Hevc) {
            (vec![Rendition::Hevc], Vec::new())
        } else {
            (Vec::new(), vec![Rendition::Hevc])
        }),
        Some(list) => {
            if let Some(r) = list.iter().find(|r| !has(**r)) {
                return Err(format!(
                    "renditions {}: this ffmpeg has no {} (og doctor says what it finds; brew install ffmpeg, or apt install ffmpeg)",
                    r.word(),
                    r.encoder()
                ));
            }
            Ok((list.clone(), Vec::new()))
        }
    }
}

/// The id of a stream's poster frame.
pub fn poster_id(id: &str) -> String {
    format!("{id}#poster")
}
