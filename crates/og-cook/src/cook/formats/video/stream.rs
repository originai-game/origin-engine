use super::frames::{keyed, reading};
use super::*;

/// The rows' height a stream's units hold: twice the frame's with packed
/// alpha (the alpha below the colour).
pub fn coded_height(plan: &VideoPlan) -> u32 {
    if plan.decl.alpha {
        plan.size.1 * 2
    } else {
        plan.size.1
    }
}

/// Encodes a keyed stream: one ffmpeg reads the source's frames as RGBA,
/// each is filled under its matte ([`keyed`]) and piped, frame by frame,
/// into `encoder` (raw RGBA on its stdin), so no stream is held whole.
fn encode_keyed(
    path: &Path,
    plan: &VideoPlan,
    seconds: f64,
    encoder: &mut Command,
) -> Result<std::process::Output, String> {
    use std::io::{Read, Write};
    use std::process::Stdio;
    let (w, h) = plan.size;
    let mut reader = reading(path, plan)
        .args(["-t", &format!("{seconds}"), "-an"])
        .args([
            "-vf",
            &format!(
                "fps={}:start_time=0,scale={w}:{h}:flags=bicubic",
                plan.decl.fps
            ),
        ])
        .args(["-f", "rawvideo", "-pix_fmt", "rgba", "-"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("{NO_FFMPEG} ({e})"))?;
    let mut enc = encoder
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("{NO_FFMPEG} ({e})"))?;
    let mut src = reader.stdout.take().expect("piped");
    let mut reader_err = reader.stderr.take().expect("piped");
    let err_thread = std::thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = reader_err.read_to_end(&mut buf);
        buf
    });
    let mut sink = enc.stdin.take().expect("piped");
    let per = (w * h * 4) as usize;
    let mut failed = None;
    loop {
        let mut frame = vec![0u8; per];
        match src.read_exact(&mut frame) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => break,
            Err(e) => {
                failed = Some(format!("reading {}: {e}", path.display()));
                break;
            }
        }
        // The encoder stops reading once it has its frames.
        if sink.write_all(&keyed(w, h, frame)).is_err() {
            break;
        }
    }
    drop(sink);
    drop(src);
    let rstatus = reader.wait().ok();
    let rstderr = err_thread.join().unwrap_or_default();
    let mut out = enc
        .wait_with_output()
        .map_err(|e| format!("{NO_FFMPEG} ({e})"))?;
    if !rstderr.is_empty() && (!out.status.success() || rstatus.is_some_and(|s| !s.success())) {
        if !out.stderr.is_empty() {
            out.stderr.extend_from_slice(b"\nreader: ");
        }
        out.stderr.extend_from_slice(&rstderr);
    }
    match failed {
        Some(e) => Err(e),
        None => Ok(out),
    }
}

/// Whether this ffmpeg has the encoder `name` (false without ffmpeg).
pub fn has_encoder(name: &str) -> bool {
    static LIST: OnceLock<String> = OnceLock::new();
    LIST.get_or_init(|| {
        Command::new(ffmpeg_bin())
            .args(["-hide_banner", "-encoders"])
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
            .unwrap_or_default()
    })
    .lines()
    .any(|l| l.split_whitespace().nth(1) == Some(name))
}

/// The AV1 encoder this ffmpeg has: `libsvtav1`, else `libaom-av1`
/// (`None` without either, or without ffmpeg).
pub fn av1_encoder() -> Option<&'static str> {
    ["libsvtav1", "libaom-av1"]
        .into_iter()
        .find(|e| has_encoder(e))
}

/// What a stream needs of its encoder: refused without one.
pub fn stream_encoder() -> Result<&'static str, String> {
    av1_encoder().ok_or_else(|| {
        "a streamed video is encoded to AV1 by ffmpeg's libsvtav1 or libaom-av1, and this ffmpeg has neither (og doctor says what it finds; brew install ffmpeg, or apt install ffmpeg with libsvtav1)".to_string()
    })
}

/// A stream encoded: its IVF (AV1) or MP4 (a rendition) read into units.
pub struct Encoded {
    /// Its [`format::video_codec`].
    pub codec: u32,
    pub units: Vec<og_video::ivf::Unit>,
    /// The decoder's configuration: AV1's sequence header OBU, or the
    /// `avcC` or `hvcC` record.
    pub config: Vec<u8>,
}

type EncodedSlot = Arc<OnceLock<Result<Arc<Encoded>, String>>>;

/// Each stream encoded once per process (its meta, units and poster are
/// cooked on several threads), by its path, hash and plan.
pub(super) fn encoded(path: &Path, hash: u64, plan: &VideoPlan) -> Result<Arc<Encoded>, CookError> {
    const MAX_CACHED_VIDEOS: usize = 8;
    static CACHE: OnceLock<Mutex<BTreeMap<String, EncodedSlot>>> = OnceLock::new();
    let key = format!("{}|{hash:016x}|{}", path.display(), plan.describe());
    let slot = {
        let mut map = CACHE
            .get_or_init(Default::default)
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        if !map.contains_key(&key) && map.len() >= MAX_CACHED_VIDEOS {
            map.clear();
        }
        map.entry(key).or_default().clone()
    };
    slot.get_or_init(|| encode(path, plan).map(Arc::new))
        .clone()
        .map_err(CookError)
}

/// Runs ffmpeg for the AV1 (or a rendition's H.264 or HEVC): the `fps`
/// filter, bicubic scale to BT.709 limited range 4:2:0, the last frame held
/// so the count is exactly the plan's, one unit per frame in presentation
/// order (no B-frames), a key frame every key interval and nowhere else.
fn encode(path: &Path, plan: &VideoPlan) -> Result<Encoded, String> {
    let (w, h) = plan.size;
    let tmp = std::env::temp_dir().join(format!(
        "og-video-{}-{:016x}.{}",
        std::process::id(),
        og_core::hash::hash_bytes(format!("{}|{}", path.display(), plan.describe()).as_bytes()),
        if plan.rendition.is_some() {
            "mp4"
        } else {
            "ivf"
        }
    ));
    let seconds = f64::from(plan.frames) / f64::from(plan.decl.fps);
    let key = plan.key_interval().to_string();
    let crf = plan.decl.crf.to_string();
    let fps = plan.decl.fps;
    // Packed alpha: keyed frames ([`encode_keyed`]) on stdin; the colour
    // above, the alpha as limited-range luma with neutral chroma below.
    let (mut cmd, filter) = if plan.decl.alpha {
        let mut c = Command::new(ffmpeg_bin());
        c.args([
            "-v", "error", "-y", "-threads", "1", "-f", "rawvideo", "-pix_fmt", "rgba",
        ])
        .args(["-s", &format!("{w}x{h}"), "-framerate", &fps.to_string()])
        .args(["-i", "-"]);
        (
            c,
            "split[c][m];[c]scale=out_color_matrix=bt709:out_range=tv,format=yuv420p[top];[m]alphaextract,scale=out_range=tv,format=yuv420p[bottom];[top][bottom]vstack,tpad=stop_mode=clone:stop=-1".to_string(),
        )
    } else {
        let mut c = reading(path, plan);
        c.arg("-an");
        // The frames start at the file's start, as its sound does: a video
        // stream that starts later (a concatenation's, a few hundredths of a
        // second in) has its first frame held over the gap. The count is
        // `-frames:v`'s alone; an output `-t` cut the held frames at the end.
        (
            c,
            format!(
                "fps={fps}:start_time=0,scale={w}:{h}:flags=bicubic:out_color_matrix=bt709:out_range=tv,format=yuv420p,tpad=stop_mode=clone:stop=-1"
            ),
        )
    };
    cmd.args(["-vf", &filter])
        .args(["-frames:v", &plan.frames.to_string()]);
    let crf = plan
        .rendition
        .map_or(crf, |r| r.crf(plan.decl.crf).to_string());
    cmd.args(["-c:v", &plan.encoder, "-crf", &crf, "-g", &key]);
    match plan.encoder.as_str() {
        // No scene-cut key frames: one every key interval, no more.
        "libsvtav1" => cmd.args(["-preset", "8", "-svtav1-params", "scd=0"]),
        "libx264" => cmd.args([
            "-preset",
            "medium",
            "-profile:v",
            "high",
            "-bf",
            "0",
            "-keyint_min",
            &key,
            "-sc_threshold",
            "0",
        ]),
        // `hvc1`: the parameter sets in the hvcC record, as Safari wants;
        // no encoder settings SEI in it.
        "libx265" => cmd.args([
            "-preset",
            "fast",
            "-tag:v",
            "hvc1",
            "-x265-params",
            &format!(
                "keyint={key}:min-keyint={key}:scenecut=0:bframes=0:open-gop=0:info=0:log-level=error"
            ),
        ]),
        // The key interval through ffmpeg's own `-keyint_min` (and `-g`
        // above): libaom takes no `kf-min-dist` in `-aom-params`.
        _ => cmd.args([
            "-b:v",
            "0",
            "-cpu-used",
            "6",
            "-row-mt",
            "1",
            "-keyint_min",
            &key,
            "-aom-params",
            "enable-keyframe-filtering=0",
        ]),
    };
    cmd.args([
        "-colorspace",
        "bt709",
        "-color_primaries",
        "bt709",
        "-color_trc",
        "bt709",
        "-color_range",
        "tv",
        "-f",
        if plan.rendition.is_some() {
            "mp4"
        } else {
            "ivf"
        },
    ])
    .arg(&tmp);
    let out = if plan.decl.alpha {
        encode_keyed(path, plan, seconds, &mut cmd)
    } else {
        cmd.output().map_err(|e| format!("{NO_FFMPEG} ({e})"))
    };
    let out = out.inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })?;
    let bytes = std::fs::read(&tmp);
    let _ = std::fs::remove_file(&tmp);
    if !out.status.success() {
        return Err(format!(
            "ffmpeg ({}) cannot encode {}: {}",
            plan.encoder,
            path.display(),
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    let bytes = bytes.map_err(|e| format!("{}: {e}", tmp.display()))?;
    let (e, size) = if let Some(r) = plan.rendition {
        let m = og_video::mp4::read(&bytes)
            .map_err(|e| format!("{}'s {}: {e}", path.display(), r.word()))?;
        (
            Encoded {
                codec: r.codec(),
                units: m.units,
                config: m.config,
            },
            (m.width, m.height),
        )
    } else {
        let ivf =
            og_video::ivf::read(&bytes).map_err(|e| format!("{}'s AV1: {e}", path.display()))?;
        (
            Encoded {
                codec: format::video_codec::AV1,
                units: ivf.units,
                config: ivf.sequence_header,
            },
            (ivf.width, ivf.height),
        )
    };
    let ch = coded_height(plan);
    if e.units.len() != plan.frames as usize || size != (w, ch) {
        return Err(format!(
            "ffmpeg encoded {} frames of {}x{} from {}, not the {} of {w}x{ch} planned",
            e.units.len(),
            size.0,
            size.1,
            path.display(),
            plan.frames
        ));
    }
    Ok(e)
}

/// The `og.VideoStream` blob of a stream's units.
pub fn cook_stream(
    path: &Path,
    hash: u64,
    plan: &VideoPlan,
    stamp: u64,
) -> Result<(Vec<u8>, Vec<String>), CookError> {
    let e = encoded(path, hash, plan)?;
    let chunk_frames = plan.chunk_frames();
    if e.units.len() != plan.frames as usize {
        return Err(CookError(format!(
            "{}: ffmpeg wrote {} frames of {}, not the {} planned",
            path.display(),
            e.units.len(),
            codec_name(e.codec),
            plan.frames
        )));
    }
    let mut rows = Vec::with_capacity(e.units.len());
    let mut offset = 0u32;
    let mut bytes = 0u64;
    for (i, u) in e.units.iter().enumerate() {
        if (i as u32).is_multiple_of(chunk_frames) {
            if !u.key {
                return Err(CookError(format!(
                    "{}: ffmpeg's {} has no key frame at frame {i}, where chunk {} starts",
                    path.display(),
                    codec_name(e.codec),
                    i as u32 / chunk_frames
                )));
            }
            offset = 0;
        }
        rows.push(format::VideoUnitRow {
            offset,
            size: u.data.len() as u32,
            key: u32::from(u.key),
        });
        offset += u.data.len() as u32;
        bytes += u.data.len() as u64;
    }
    let keys = rows.iter().filter(|r| r.key != 0).count();
    let longest = {
        let mut gap = 0u32;
        let mut last = 0u32;
        for (i, r) in rows.iter().enumerate().skip(1) {
            if r.key != 0 {
                gap = gap.max(i as u32 - last);
                last = i as u32;
            }
        }
        gap.max(rows.len() as u32 - last)
    };
    let meta = format::VideoStreamMeta {
        codec: e.codec,
        width: plan.size.0,
        height: coded_height(plan),
        frames: rows.len() as u32,
        fps: plan.decl.fps,
        key_interval: longest,
        chunk_frames,
        chunks: plan.chunks(),
    };
    let mut w = BlobWriter::new(format::VideoStream::type_hash(), stamp);
    w.table("meta", &[meta], row_hash::<format::VideoStreamMeta>());
    w.table("units", &rows, row_hash::<format::VideoUnitRow>());
    w.raw("config", e.config.clone(), 4);
    let kbps = bytes as f64 * 8.0 / 1000.0 / (f64::from(plan.frames) / f64::from(plan.decl.fps));
    let note = format!(
        "the video's {}: {:.1} MiB ({kbps:.0} kb/s) in {} chunk(s) of up to {chunk_frames} frames, {keys} key frame(s)",
        codec_name(e.codec),
        bytes as f64 / f64::from(1u32 << 20),
        plan.chunks()
    );
    Ok((w.finish(), vec![note]))
}

/// Chunk `n` of a stream: the units of its frames, from the key frame
/// `n · chunk_frames` on, in the order its index places them.
pub fn cook_chunk(
    path: &Path,
    hash: u64,
    plan: &VideoPlan,
    n: u32,
    stamp: u64,
) -> Result<(Vec<u8>, Vec<String>), CookError> {
    let e = encoded(path, hash, plan)?;
    let cf = plan.chunk_frames() as usize;
    let first = n as usize * cf;
    let units = e
        .units
        .get(first..(first + cf).min(e.units.len()))
        .unwrap_or_default();
    if units.is_empty() {
        return Err(CookError(format!(
            "{}: chunk {n} is past the {} frames ffmpeg wrote",
            path.display(),
            e.units.len()
        )));
    }
    let mut data = Vec::new();
    for u in units {
        data.extend_from_slice(&u.data);
    }
    let mut w = BlobWriter::new(format::VideoChunk::type_hash(), stamp);
    let meta = format::VideoChunkMeta {
        chunk: n,
        first: first as u32,
        frames: units.len() as u32,
    };
    w.table("meta", &[meta], row_hash::<format::VideoChunkMeta>());
    w.raw("data", data, 16);
    Ok((w.finish(), Vec::new()))
}

/// A [`format::video_codec`]'s name in notes and errors.
pub(super) fn codec_name(codec: u32) -> &'static str {
    match codec {
        format::video_codec::H264 => "H.264",
        format::video_codec::HEVC => "HEVC",
        _ => "AV1",
    }
}
