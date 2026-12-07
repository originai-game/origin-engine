use super::*;

/// A source decoded: every frame as RGBA8 rows.
pub struct Decoded {
    pub frames: Vec<Vec<u8>>,
}

type Slot = Arc<OnceLock<Result<Arc<Decoded>, String>>>;

/// Each source decoded once per process, by its path, its bytes' hash and
/// the plan (the frames and the layers are cooked on several threads).
fn decoded(path: &Path, hash: u64, plan: &VideoPlan) -> Result<Arc<Decoded>, CookError> {
    const MAX_CACHED_VIDEOS: usize = 8;
    static CACHE: OnceLock<Mutex<BTreeMap<String, Slot>>> = OnceLock::new();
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
    slot.get_or_init(|| decode(path, plan).map(Arc::new))
        .clone()
        .map_err(CookError)
}

/// ffmpeg reading `path`: libvpx for a VP8 or VP9 source whose alpha is
/// kept (ffmpeg's own decoders drop the alpha WebM stores beside the
/// picture).
pub(super) fn reading(path: &Path, plan: &VideoPlan) -> Command {
    let mut cmd = Command::new(ffmpeg_bin());
    cmd.args([
        "-v",
        "error",
        "-nostdin",
        "-y",
        "-threads",
        "1",
        "-bitexact",
    ]);
    if plan.decl.alpha {
        match plan.probe.codec.as_str() {
            "vp9" => {
                cmd.args(["-c:v", "libvpx-vp9"]);
            }
            "vp8" => {
                cmd.args(["-c:v", "libvpx"]);
            }
            _ => {}
        }
    }
    cmd.arg("-i").arg(path);
    cmd
}

/// A keyed frame with its transparent texels' colour taken from their
/// visible neighbourhood (texture.rs `dilate_transparent`). A source keeps
/// whatever colour it likes under alpha 0 (the green of a screen, or
/// black), and that colour reaches the visible edge through 4:2:0 chroma
/// and the texture's bilinear sampling as a fringe; the matte is untouched.
pub(super) fn keyed(width: u32, height: u32, rgba: Vec<u8>) -> Vec<u8> {
    let img = texture::Image {
        width,
        height,
        rgba,
    };
    match texture::dilate_transparent(&img) {
        Some(d) => d.rgba,
        None => img.rgba,
    }
}

/// Runs ffmpeg for the frames: `fps` filter, bicubic scale, RGBA8 (opaque
/// unless `alpha true`); the count made exactly the plan's (the last frame
/// held, or the extra dropped).
fn decode(path: &Path, plan: &VideoPlan) -> Result<Decoded, String> {
    let (w, h) = plan.size;
    let out = reading(path, plan)
        .args(["-t", &plan.decl.max_seconds.to_string(), "-an"])
        .args([
            "-vf",
            &format!(
                "fps={}:start_time=0,scale={w}:{h}:flags=bicubic",
                plan.decl.fps
            ),
        ])
        .args(["-f", "rawvideo", "-pix_fmt", "rgba", "-"])
        .output()
        .map_err(|e| format!("{NO_FFMPEG} ({e})"))?;
    if !out.status.success() {
        return Err(format!(
            "ffmpeg cannot decode {}: {}",
            path.display(),
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    let per = (w * h * 4) as usize;
    let mut frames: Vec<Vec<u8>> = out.stdout.chunks_exact(per).map(<[u8]>::to_vec).collect();
    if frames.is_empty() {
        return Err(format!("ffmpeg decoded no frames from {}", path.display()));
    }
    for f in &mut frames {
        if plan.decl.alpha {
            *f = keyed(w, h, std::mem::take(f));
        } else {
            for a in f.iter_mut().skip(3).step_by(4) {
                *a = 255;
            }
        }
    }
    let want = plan.frames as usize;
    frames.truncate(want);
    while frames.len() < want {
        frames.push(frames.last().expect("one").clone());
    }
    Ok(Decoded { frames })
}

/// The id of a video's texture array.
pub fn frames_id(id: &str) -> String {
    format!("{id}#frames")
}

/// The texture options frames are cooked with: one level (a video frame
/// is drawn near its size; mips would add a third to every frame).
pub(super) fn frame_options(opts: &super::TextureOptions) -> super::TextureOptions {
    super::TextureOptions {
        mipmaps: false,
        ..opts.clone()
    }
}

/// The `og.TextureArray` of the frames.
pub fn cook_array(id: &str, plan: &VideoPlan, opts: &super::TextureOptions, stamp: u64) -> Vec<u8> {
    super::texture_array::array_blob(
        &frames_id(id),
        plan.size,
        plan.frames as usize,
        plan.decl.kind,
        &frame_options(opts),
        stamp,
    )
}

/// Frame `n` as a texture of the video's kind.
pub fn cook_frame(
    path: &Path,
    hash: u64,
    plan: &VideoPlan,
    n: usize,
    opts: &super::TextureOptions,
    stamp: u64,
) -> Result<Vec<u8>, CookError> {
    let d = decoded(path, hash, plan)?;
    let img = texture::Image {
        width: plan.size.0,
        height: plan.size.1,
        rgba: d.frames[n].clone(),
    };
    texture::cook(&img, plan.decl.kind, &frame_options(opts), stamp)
}
