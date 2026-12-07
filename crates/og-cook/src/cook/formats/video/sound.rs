use super::*;

/// The id of a video's sound.
pub fn audio_id(id: &str) -> String {
    format!("{id}#audio")
}

/// The id of a video's alternate localized sound (`audioLocale`).
pub fn audio_locale_id(id: &str, locale: &str) -> String {
    format!("{id}#audio.{locale}")
}

/// Opus blocks per audio chunk for streamed videos (4 blocks = 1.92 s, ~22 KB).
pub const STREAM_AUDIO_CHUNK_BLOCKS: u32 = 4;

/// Exact 48 kHz sample frame count matching a video plan's picture duration.
pub fn expected_audio_frames(plan: &VideoPlan) -> u64 {
    (f64::from(plan.frames) * f64::from(crate::opus::RATE) / f64::from(plan.decl.fps))
        .round()
        .max(1.0) as u64
}

/// Chunking `(blocks_per_chunk, chunk_count)` for a streamed video's Opus
/// audio (`None` for clips or very short streams that fit in 1 chunk).
pub fn stream_audio_chunking(plan: &VideoPlan) -> Option<(u32, u32)> {
    if !plan.decl.stream {
        return None;
    }
    let blocks = crate::opus::block_count(expected_audio_frames(plan)) as u64;
    let per = u64::from(STREAM_AUDIO_CHUNK_BLOCKS);
    let count = blocks.div_ceil(per).max(1) as u32;
    (count > 1).then_some((STREAM_AUDIO_CHUNK_BLOCKS, count))
}

/// Builds the ffmpeg audio filter chain: two-pass linear EBU R128 `loudnorm`
/// when `loudness` is set (measuring integrated loudness, true peak, LRA and
/// threshold in pass 1 before applying exact linear gain in pass 2), followed
/// by `apad`. Falls back cleanly to `apad` on completely silent tracks.
fn loudnorm_filter(path: &Path, seconds: f64, loudness: Option<f64>) -> Result<String, CookError> {
    let Some(target) = loudness else {
        return Ok("apad".into());
    };
    let pass1 = Command::new(ffmpeg_bin())
        .args(["-v", "info", "-nostdin", "-threads", "1", "-i"])
        .arg(path)
        .args([
            "-t",
            &seconds.to_string(),
            "-vn",
            "-af",
            &format!("loudnorm=I={target}:TP=-1.5:LRA=11:print_format=json"),
            "-f",
            "null",
            "-",
        ])
        .output()
        .map_err(|e| CookError(format!("{NO_FFMPEG} ({e})")))?;
    if !pass1.status.success() {
        return Err(CookError(format!(
            "ffmpeg loudness analysis failed on {}: {}",
            path.display(),
            String::from_utf8_lossy(&pass1.stderr).trim()
        )));
    }
    let stderr = String::from_utf8_lossy(&pass1.stderr);
    let parsed = stderr.rfind('{').and_then(|start| {
        let end = stderr[start..].find('}')?;
        serde_json::from_str::<serde_json::Value>(&stderr[start..=start + end]).ok()
    });
    let num = |v: &serde_json::Value, key: &str| -> Option<f64> {
        v[key]
            .as_str()
            .and_then(|s| s.parse::<f64>().ok())
            .or_else(|| v[key].as_f64())
            .filter(|x| x.is_finite())
    };
    if let Some(v) = parsed
        && let (Some(ii), Some(tp), Some(lra), Some(thresh), Some(off)) = (
            num(&v, "input_i"),
            num(&v, "input_tp"),
            num(&v, "input_lra"),
            num(&v, "input_thresh"),
            num(&v, "target_offset"),
        )
    {
        return Ok(format!(
            "loudnorm=I={target}:TP=-1.5:LRA=11:measured_I={ii}:measured_TP={tp}:measured_LRA={lra}:measured_thresh={thresh}:offset={off}:linear=true,apad"
        ));
    }
    Ok("apad".into())
}

/// The sound track as 48 kHz 16-bit stereo WAV bytes (used for short clips),
/// cut at maxSeconds, padded with silence where it ends first.
pub fn audio_wav(path: &Path, plan: &VideoPlan) -> Result<Vec<u8>, CookError> {
    static CALLS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let tmp = std::env::temp_dir().join(format!(
        "og-video-{}-{:016x}-{}.wav",
        std::process::id(),
        og_core::hash::hash_bytes(path.display().to_string().as_bytes()),
        CALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    ));
    let seconds = f64::from(plan.frames) / f64::from(plan.decl.fps);
    let filter = loudnorm_filter(path, seconds, plan.decl.loudness)?;
    let out = Command::new(ffmpeg_bin())
        .args(["-v", "error", "-nostdin", "-y", "-threads", "1", "-i"])
        .arg(path)
        .args(["-t", &seconds.to_string(), "-vn", "-af", &filter])
        .args(["-ac", "2", "-ar", "48000"])
        .args(["-c:a", "pcm_s16le", "-bitexact"])
        .arg(&tmp)
        .output()
        .map_err(|e| CookError(format!("{NO_FFMPEG} ({e})")))?;
    if !out.status.success() {
        return Err(CookError(format!(
            "ffmpeg cannot read the sound of {}: {}",
            path.display(),
            String::from_utf8_lossy(&out.stderr).trim()
        )));
    }
    let bytes = std::fs::read(&tmp).map_err(|e| CookError(format!("{}: {e}", tmp.display())));
    let _ = std::fs::remove_file(&tmp);
    bytes
}

type AudioSlot = Arc<OnceLock<Result<Arc<audio::Encoded>, String>>>;

/// Encodes a streamed video's sound track once per process by piping raw 48 kHz
/// stereo `s16le` PCM directly from ffmpeg into `og_bundle::opus::StreamEncoder`
/// with bounded memory (zero temp WAV, exact `expected_audio_frames(plan)` length).
pub(super) fn stream_audio_encoded(
    path: &Path,
    hash: u64,
    plan: &VideoPlan,
    chunking: Option<(u32, u32)>,
) -> Result<Arc<audio::Encoded>, CookError> {
    const MAX_CACHED_VIDEOS: usize = 8;
    static CACHE: OnceLock<Mutex<BTreeMap<String, AudioSlot>>> = OnceLock::new();
    let key = format!(
        "{}|{hash:016x}|{}|{:?}|{:?}",
        path.display(),
        expected_audio_frames(plan),
        plan.decl.loudness,
        chunking
    );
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
    slot.get_or_init(|| encode_stream_audio_pipe(path, plan, chunking).map(Arc::new))
        .clone()
        .map_err(CookError)
}

fn encode_stream_audio_pipe(
    path: &Path,
    plan: &VideoPlan,
    chunking: Option<(u32, u32)>,
) -> Result<audio::Encoded, String> {
    use std::io::Read;
    use std::process::Stdio;
    let want_frames = expected_audio_frames(plan);
    let seconds = f64::from(plan.frames) / f64::from(plan.decl.fps);
    let filter = loudnorm_filter(path, seconds, plan.decl.loudness).map_err(|e| e.0)?;
    let mut child = Command::new(ffmpeg_bin())
        .args(["-v", "error", "-nostdin", "-threads", "1", "-i"])
        .arg(path)
        .args(["-t", &seconds.to_string(), "-vn", "-af", &filter])
        .args([
            "-ac",
            "2",
            "-ar",
            "48000",
            "-f",
            "s16le",
            "-c:a",
            "pcm_s16le",
            "-bitexact",
            "-",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("{NO_FFMPEG} ({e})"))?;
    let mut stdout = child.stdout.take().expect("piped");
    let mut stderr = child.stderr.take().expect("piped");
    let err_thread = std::thread::spawn(move || {
        let mut b = Vec::new();
        let _ = stderr.read_to_end(&mut b);
        b
    });
    let bitrate = audio::SoundSettings::default().opus_bitrate(2);
    let mut enc = crate::opus::StreamEncoder::new(2, bitrate)?;
    let mut buf = vec![0u8; 65_536];
    let mut carry = Vec::new();
    let mut pushed = 0u64;
    let mut samples = Vec::new();
    loop {
        let n = stdout
            .read(&mut buf)
            .map_err(|e| format!("reading ffmpeg audio pipe for {}: {e}", path.display()))?;
        if n == 0 {
            break;
        }
        carry.extend_from_slice(&buf[..n]);
        let whole_frames = (carry.len() / 4) as u64;
        if whole_frames == 0 {
            continue;
        }
        let take_frames = whole_frames.min(want_frames.saturating_sub(pushed));
        if take_frames > 0 {
            let take_bytes = (take_frames * 4) as usize;
            samples.clear();
            samples.reserve((take_frames * 2) as usize);
            for &ch in carry[..take_bytes].as_chunks::<2>().0 {
                samples.push(i16::from_le_bytes(ch));
            }
            enc.push(&samples)?;
            pushed += take_frames;
        }
        let consumed = (whole_frames * 4) as usize;
        carry.drain(..consumed);
        if pushed >= want_frames {
            break;
        }
    }
    drop(stdout);
    let status = child.wait().map_err(|e| format!("{NO_FFMPEG} ({e})"))?;
    let err_bytes = err_thread.join().unwrap_or_default();
    if !status.success() && pushed == 0 {
        return Err(format!(
            "ffmpeg cannot read the sound of {}: {}",
            path.display(),
            String::from_utf8_lossy(&err_bytes).trim()
        ));
    }
    // Pad any trailing samples so total_frames matches the planned duration exactly.
    while pushed < want_frames {
        let pad = (want_frames - pushed).min(16_384);
        samples.clear();
        samples.resize((pad * 2) as usize, 0);
        enc.push(&samples)?;
        pushed += pad;
    }
    let (blocks, total_frames) = enc.finish()?;
    audio::encode_opus_blocks(
        &blocks,
        2,
        total_frames,
        bitrate,
        chunking.map(|c| c.0),
        "streamed 16-bit PCM",
    )
}
