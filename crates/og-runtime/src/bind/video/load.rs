use super::*;

fn has_output(eng: &Engine, id: &str) -> bool {
    let a = eng.assets.borrow();
    a.bundle_for(id).is_ok_and(|(b, _)| b.output(id).is_ok())
}

/// Picks the cooked stream rendition for `base_id` given the host's decoder
/// capabilities and the player's quality preference.
fn select_rendition(
    eng: &Engine,
    base_id: &str,
    base_size: (u32, u32),
    pref: VideoQuality,
) -> (
    String,
    (u32, u32),
    Option<og_video::mp4::Codec>,
    &'static str,
    VideoQuality,
) {
    let decoder = crate::engine::hooks()
        .map_or_else(crate::engine::VideoDecoder::default, |h| h.video_decoder());
    let stream_high = format!("{base_id}#stream");
    let stream_med = format!("{base_id}#stream720");
    let stream_low = format!("{base_id}#stream480");
    let has_med = has_output(eng, &stream_med);
    let has_low = has_output(eng, &stream_low);
    let med_size = og_video::stream::fallback_size(base_size).unwrap_or(base_size);
    let low_size = og_video::stream::low_size(base_size).unwrap_or(med_size);

    let pick_high = || -> (String, (u32, u32), Option<og_video::mp4::Codec>, &'static str, VideoQuality) {
        if !matches!(decoder.name.as_str(), "rav1d" | "webcodecs") {
            for c in &decoder.codecs {
                let kind = match c.as_str() {
                    "hevc" => og_video::mp4::Codec::Hevc,
                    "h264" => og_video::mp4::Codec::H264,
                    _ => continue,
                };
                let s = format!("{base_id}#stream{c}");
                if has_output(eng, &s) {
                    let word = if c == "hevc" { "hevc" } else { "h264" };
                    return (s, base_size, Some(kind), word, VideoQuality::High);
                }
            }
        }
        (stream_high.clone(), base_size, None, "av1", VideoQuality::High)
    };

    match pref {
        VideoQuality::Low => {
            if has_low {
                (stream_low, low_size, None, "av1", VideoQuality::Low)
            } else if has_med {
                (stream_med, med_size, None, "av1", VideoQuality::Medium)
            } else {
                pick_high()
            }
        }
        VideoQuality::Medium => {
            if has_med {
                (stream_med, med_size, None, "av1", VideoQuality::Medium)
            } else {
                pick_high()
            }
        }
        VideoQuality::High => pick_high(),
        VideoQuality::Auto => {
            let high = pick_high();
            if high.2.is_some() {
                return high;
            }
            if decoder.name == "rav1d-wasm"
                && has_med
                && og_video::stream::fallback_size(base_size).is_some()
            {
                (stream_med, med_size, None, "av1", VideoQuality::Medium)
            } else {
                high
            }
        }
    }
}

type StreamManifest = (String, u64, Vec<(String, u64)>);

fn read_stream_manifest(eng: &Engine, stream_id: &str) -> Result<StreamManifest, String> {
    let a = eng.assets.borrow();
    let (bundle, dir) = a.bundle_for(stream_id)?;
    let o = bundle.output(stream_id).map_err(|e| e.to_string())?;
    let mut chunks = Vec::new();
    while let Ok(c) = bundle.output(&og_bundle::runtime::video_chunk_id(
        stream_id,
        chunks.len() as u32,
    )) {
        chunks.push((format!("{dir}/{}", c.file), c.stamp));
    }
    if chunks.is_empty() {
        return Err(format!("{stream_id} has no chunks: cook it again"));
    }
    Ok((format!("{dir}/{}", o.file), o.stamp, chunks))
}

fn available_qualities(eng: &Engine, base_id: &str) -> Vec<String> {
    let mut out = Vec::new();
    if has_output(eng, &format!("{base_id}#stream"))
        || has_output(eng, &format!("{base_id}#streamhevc"))
        || has_output(eng, &format!("{base_id}#streamh264"))
    {
        out.push("high".to_string());
    }
    if has_output(eng, &format!("{base_id}#stream720")) {
        out.push("medium".to_string());
    }
    if has_output(eng, &format!("{base_id}#stream480")) {
        out.push("low".to_string());
    }
    out
}

fn discover_audio_locales(eng: &Engine, id: &str) -> Result<Vec<(String, u64)>, String> {
    let prefix = format!("{id}#audio.");
    let mut tags: Vec<String> = {
        let a = eng.assets.borrow();
        let Ok((bundle, _)) = a.bundle_for(id) else {
            return Ok(Vec::new());
        };
        bundle
            .manifest()
            .outputs()
            .filter(|o| o.ty == "og.Sound")
            .filter_map(|o| o.id.strip_prefix(&prefix))
            .filter(|tag| !tag.contains('#') && !tag.is_empty())
            .map(str::to_string)
            .collect()
    };
    tags.sort();
    tags.dedup();
    let mut out = Vec::with_capacity(tags.len());
    for tag in tags {
        let i = assets::load_sound(eng, &format!("{prefix}{tag}"))?;
        let handle = eng.assets.borrow().sound_handles[i];
        out.push((tag, handle));
    }
    Ok(out)
}

fn output_hash(eng: &Engine, id: &str) -> u64 {
    let a = eng.assets.borrow();
    a.bundle_for(id)
        .ok()
        .and_then(|(b, _)| b.output(id).ok().map(|o| o.hash))
        .unwrap_or(0)
}

pub(super) fn load_video(eng: &Engine, path: &str) -> Result<VideoInfo, String> {
    let id = og_bundle::runtime::asset_id(path).to_string();
    if let Some(v) = eng.render.borrow().videos.iter().find(|v| v.id == id) {
        return Ok(v.info.clone());
    }
    let hash = output_hash(eng, &id);
    let meta = {
        let a = eng.assets.borrow();
        let (bytes, bundle) = a.blob(&id)?;
        bundle
            .video(&id, bytes.bytes())
            .map_err(|e| e.to_string())?
    };
    let sound = if meta.audio == 1 {
        let i = assets::load_sound(eng, &format!("{id}#audio"))?;
        eng.assets.borrow().sound_handles[i]
    } else {
        0
    };
    let locale_sounds = discover_audio_locales(eng, &id)?;
    let audio_locales: Vec<String> = locale_sounds.iter().map(|(t, _)| t.clone()).collect();
    let player = eng.state.borrow().layouts.get(PLAYER).cloned();
    let nearest = meta.kind == og_bundle::format::kind::PIXEL;
    let pref = *eng
        .modules
        .video
        .quality
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let mut codec = "av1";
    let qualities = if meta.streamed == 1 {
        available_qualities(eng, &id)
    } else {
        Vec::new()
    };
    let (view, stream, format, bytes, poster) = if meta.streamed == 1 {
        let (stream_id, (width, height), rendition, chosen_codec, active_quality) =
            select_rendition(eng, &id, (meta.width, meta.height), pref);
        codec = chosen_codec;
        let (path, stamp, chunks) = read_stream_manifest(eng, &stream_id)?;
        let poster = assets::handle(assets::load_texture(eng, &format!("{id}#poster"))?);
        // Nothing is fetched until a player wants its frames, and GPU storage
        // stays parked (4 bytes) until a player activates it in `extract`.
        let source = StreamSource {
            base_id: id.clone(),
            base_size: (meta.width, meta.height),
            path,
            stamp,
            id: stream_id,
            width,
            height,
            nearest,
            alpha: meta.alpha == 1,
            fps: meta.fps,
            active_quality,
            chunks,
            chunk_failures: BTreeMap::new(),
            index: None,
            units: None,
            rendition,
            config: Vec::new(),
            key: assets::handle(eng.render.borrow().videos.len()),
            handed: false,
            #[cfg(target_arch = "wasm32")]
            inbox: Vec::new(),
            error: None,
        };
        let mut rs = eng.render.borrow_mut();
        let view = StreamView::new(&mut rs.scene, &source);
        let bytes = f64::from(width) * f64::from(height) * 4.0;
        (
            Frames::Stream(view),
            Some(source),
            "rgba8",
            bytes,
            Some(poster),
        )
    } else {
        let (data, pixel) = assets::texture_array_data(eng, &format!("{id}#frames"))?;
        let mut rs = eng.render.borrow_mut();
        let frames = og_render::FrameTexture::new(&mut rs.scene, data, pixel)
            .map_err(|e| format!("{id}: {e}"))?;
        let gpu = frames.info();
        (
            Frames::Clip(frames),
            None,
            gpu.format.name(),
            gpu.bytes as f64,
            None,
        )
    };
    let mut rs = eng.render.borrow_mut();
    let shown = match &view {
        Frames::Clip(f) => f.texture(),
        Frames::Stream(sv) => sv.texture,
    };
    let texture = assets::handle(rs.textures.put(None, shown));
    let video = assets::handle(rs.videos.len());
    let info = VideoInfo {
        video,
        texture,
        sound,
        width: meta.width,
        height: meta.height,
        frames: meta.frames,
        fps: meta.fps,
        seconds: meta.seconds,
        format: format.to_string(),
        bytes,
        streamed: stream.is_some(),
        ai_generated: meta.ai_generated == 1,
        alpha: meta.alpha == 1,
        codec: if stream.is_some() { codec } else { "" }.to_string(),
        poster: poster.unwrap_or(texture),
        qualities,
        audio_locales,
    };
    rs.videos.push(LoadedVideo {
        id,
        hash,
        views: vec![(texture, view)],
        info: info.clone(),
        stream,
    });
    rs.video_player = player;
    clips(eng).lock().unwrap_or_else(|e| e.into_inner()).insert(
        video,
        Clip {
            fps: meta.fps,
            frames: meta.frames,
            seconds: f64::from(meta.frames) / f64::from(meta.fps),
            sound,
            locale_sounds,
        },
    );
    Ok(info)
}

/// Switches a loaded stream to a new rendition (for ABR `setQuality` or hot reload).
pub(super) fn switch_stream(
    eng: &Engine,
    scene: &mut og_render::RenderScene,
    video: &mut LoadedVideo,
    pref: VideoQuality,
    force: bool,
) -> Result<(), String> {
    let Some(source) = video.stream.as_mut() else {
        return Ok(());
    };
    let (stream_id, (width, height), rendition, codec, active_quality) =
        select_rendition(eng, &source.base_id, source.base_size, pref);
    if !force && source.id == stream_id && source.error.is_none() {
        return Ok(());
    }
    let (path, stamp, chunks) = read_stream_manifest(eng, &stream_id)?;
    for n in 0..source.chunks.len() as u32 {
        source.release(n);
    }
    for (_, view) in &mut video.views {
        if let Frames::Stream(sv) = view {
            sv.park(scene, source);
        }
    }
    source.path = path;
    source.stamp = stamp;
    source.id = stream_id;
    source.width = width;
    source.height = height;
    source.rendition = rendition;
    source.active_quality = active_quality;
    source.chunks = chunks;
    source.chunk_failures.clear();
    source.index = None;
    source.units = None;
    source.config.clear();
    source.handed = false;
    #[cfg(target_arch = "wasm32")]
    source.inbox.clear();
    source.error = None;
    video.info.codec = codec.to_string();
    video.info.bytes = f64::from(width) * f64::from(height) * 4.0;
    Ok(())
}

/// After a hot reload: refreshes every loaded streamed video whose cooked
/// output hash changed.
pub(crate) fn refresh(eng: &Engine) -> Vec<String> {
    let pref = *eng
        .modules
        .video
        .quality
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let mut failed = Vec::new();
    let count = eng.render.borrow().videos.len();
    for i in 0..count {
        let (id, old_hash, streamed) = {
            let rs = eng.render.borrow();
            let v = &rs.videos[i];
            (v.id.clone(), v.hash, v.stream.is_some())
        };
        let now_hash = output_hash(eng, &id);
        if now_hash == 0 || now_hash == old_hash {
            continue;
        }
        if !streamed {
            continue;
        }
        let meta = {
            let a = eng.assets.borrow();
            match a.blob(&id).and_then(|(bytes, bundle)| {
                bundle.video(&id, bytes.bytes()).map_err(|e| e.to_string())
            }) {
                Ok(m) => m,
                Err(e) => {
                    failed.push(format!("video {id}: {e}"));
                    continue;
                }
            }
        };
        let qualities = available_qualities(eng, &id);
        let mut rs = eng.render.borrow_mut();
        let RenderState { videos, scene, .. } = &mut *rs;
        let v = &mut videos[i];
        v.hash = now_hash;
        v.info.width = meta.width;
        v.info.height = meta.height;
        v.info.frames = meta.frames;
        v.info.fps = meta.fps;
        v.info.seconds = meta.seconds;
        v.info.qualities = qualities;
        if let Some(s) = v.stream.as_mut() {
            s.base_size = (meta.width, meta.height);
            s.fps = meta.fps;
        }
        if let Err(e) = switch_stream(eng, scene, v, pref, true) {
            failed.push(format!("video {id}: {e}"));
        }
        let video_handle = v.info.video;
        drop(rs);
        if let Some(c) = clips(eng)
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get_mut(&video_handle)
        {
            c.fps = meta.fps;
            c.frames = meta.frames;
            c.seconds = f64::from(meta.frames) / f64::from(meta.fps);
        }
    }
    failed
}
