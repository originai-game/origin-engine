use super::sound::stream_audio_encoded;
use super::*;

pub(crate) static VIDEO: KindDef = KindDef {
    name: "video",
    extensions: &[],
    by_content: false,
    streams: false,
    plan: plan_video,
};

/// The kinds this module cooks.
pub(crate) static KINDS: &[&KindDef] = &[&VIDEO];

fn plan_video<'a>(
    cx: &Cx<'a>,
    state: &mut PlanState,
    s: &'a Source,
    hash: [u8; 8],
    outs: &mut Vec<Out<'a>>,
) {
    let Cx { tex_desc, .. } = *cx;
    let PlanState { early_errors, .. } = state;
    let planned = s
        .video
        .as_ref()
        .ok_or("video has no checked media snapshot")
        .map(|prepared| {
            cx.index.note_external(&prepared.dependencies);
            (
                prepared.source.clone(),
                prepared.hash,
                prepared.plan.clone(),
                prepared.locales.clone(),
            )
        });
    match planned {
        Ok((src, src_hash, plan, locale_files)) => {
            let described = plan.describe();
            let fast_tag: &[u8] = if cx.options.fast { b"fast" } else { b"" };
            let base = [
                b"video".as_slice(),
                tex_desc.as_bytes(),
                fast_tag,
                &hash,
                &src_hash.to_le_bytes(),
                described.as_bytes(),
            ];
            let plan = Box::new(plan);
            outs.push((
                s.rel.clone(),
                format::Video::NAME,
                stamp(&[Area::Video], &base),
                Box::new(VideoMetaJob(plan.clone())),
            ));
            if plan.decl.stream {
                // In dev fast mode cook only the primary AV1 stream, skipping web fallback renditions.
                let streams = if cx.options.fast {
                    vec![("stream".to_string(), (*plan).clone())]
                } else {
                    input::streams(&plan)
                };
                for (suffix, sp) in streams {
                    let id = format!("{}#{suffix}", s.rel);
                    let st = stamp(
                        &[Area::Video],
                        &[&base[..], &[suffix.as_bytes(), sp.describe().as_bytes()]].concat(),
                    );
                    let sp = Box::new(sp);
                    for n in 0..sp.chunks() {
                        outs.push((
                            og_bundle::runtime::video_chunk_id(&id, n),
                            format::VideoChunk::NAME,
                            stamp(
                                &[Area::Video],
                                &[&st.to_le_bytes()[..], &n.to_le_bytes()[..]],
                            ),
                            Box::new(VideoChunkJob(src.clone(), src_hash, sp.clone(), n)),
                        ));
                    }
                    outs.push((
                        id,
                        format::VideoStream::NAME,
                        st,
                        Box::new(VideoStreamJob(src.clone(), src_hash, sp)),
                    ));
                }
                outs.push((
                    poster_id(&s.rel),
                    format::Texture::NAME,
                    stamp(
                        &[Area::Video, Area::Texture],
                        &[&base[..], &[b"poster".as_slice()]].concat(),
                    ),
                    Box::new(VideoPosterJob(src.clone(), src_hash, plan.clone())),
                ));
            } else {
                let frames = frames_id(&s.rel);
                outs.push((
                    frames.clone(),
                    format::TextureArray::NAME,
                    stamp(
                        &[Area::Video, Area::Texture],
                        &[&base[..], &[b"array".as_slice()]].concat(),
                    ),
                    Box::new(VideoArrayJob(s, plan.clone())),
                ));
                for n in 0..plan.frames as usize {
                    let st = stamp(
                        &[Area::Video, Area::Texture],
                        &[&base[..], &[&(n as u32).to_le_bytes()[..]]].concat(),
                    );
                    outs.push((
                        texture_array::layer_id(&frames, n),
                        format::Texture::NAME,
                        st,
                        Box::new(VideoFrameJob(src.clone(), src_hash, plan.clone(), n)),
                    ));
                }
            }
            let audio_chunking = stream_audio_chunking(&plan);
            let push_audio =
                |outs: &mut Vec<Out<'a>>, aid: String, asrc: PathBuf, ahash: u64, tag: &[u8]| {
                    let ast = stamp(
                        &[Area::Video, Area::Audio],
                        &[&base[..], &[b"audio".as_slice(), tag, &ahash.to_le_bytes()]].concat(),
                    );
                    outs.push((
                        aid.clone(),
                        format::Sound::NAME,
                        ast,
                        Box::new(VideoAudioJob(
                            asrc.clone(),
                            ahash,
                            plan.clone(),
                            audio_chunking,
                        )),
                    ));
                    if let Some((per, count)) = audio_chunking {
                        for n in 1..count {
                            let cst = stamp(
                                &[Area::Video, Area::Audio],
                                &[&ast.to_le_bytes()[..], &n.to_le_bytes()[..]],
                            );
                            outs.push((
                                format!("{aid}#chunk{n}"),
                                format::SoundChunk::NAME,
                                cst,
                                Box::new(VideoAudioChunkJob(
                                    asrc.clone(),
                                    ahash,
                                    plan.clone(),
                                    (per, count),
                                    n,
                                )),
                            ));
                        }
                    }
                };
            if plan.audio {
                push_audio(outs, audio_id(&s.rel), src.clone(), src_hash, b"default");
            }
            for (tag, lpath, lhash) in locale_files {
                push_audio(
                    outs,
                    audio_locale_id(&s.rel, &tag),
                    lpath,
                    lhash,
                    tag.as_bytes(),
                );
            }
        }
        Err(e) => early_errors.push((s.rel.clone(), "video", e.into())),
    }
}

/// A video's description: its size, rate and outputs.
struct VideoMetaJob(Box<VideoPlan>);

impl Job for VideoMetaJob {
    fn cook(&self, p: &Planned, _: &Exec) -> Result<(Vec<u8>, Vec<String>), CookError> {
        let VideoMetaJob(plan) = self;
        cook_meta(plan, p.stamp)
    }

    /// A video's outputs are cooked from the file each time.
    fn action(&self) -> ActionKey {
        ActionKey::Never
    }
}

/// A short video's frames as one texture array.
struct VideoArrayJob<'a>(&'a Source, Box<VideoPlan>);

impl Job for VideoArrayJob<'_> {
    fn cook(&self, p: &Planned, ex: &Exec) -> Result<(Vec<u8>, Vec<String>), CookError> {
        let VideoArrayJob(s, plan) = self;
        let Exec { options, .. } = ex;
        Ok((
            cook_array(&s.rel, plan, &options.texture, p.stamp),
            Vec::new(),
        ))
    }

    /// A video's outputs are cooked from the file each time.
    fn action(&self) -> ActionKey {
        ActionKey::Never
    }
}

/// One frame of a short video's array.
struct VideoFrameJob(PathBuf, u64, Box<VideoPlan>, usize);

impl Job for VideoFrameJob {
    fn cook(&self, p: &Planned, ex: &Exec) -> Result<(Vec<u8>, Vec<String>), CookError> {
        let VideoFrameJob(src, h, plan, n) = self;
        let Exec { options, .. } = ex;
        cook_frame(src, *h, plan, *n, &options.texture, p.stamp).map(|b| (b, Vec::new()))
    }

    /// A video's outputs are cooked from the file each time.
    fn action(&self) -> ActionKey {
        ActionKey::Never
    }
}

/// A video's sound track (head chunk for streamed chunked Opus, or whole blob).
struct VideoAudioJob(PathBuf, u64, Box<VideoPlan>, Option<(u32, u32)>);

impl Job for VideoAudioJob {
    fn cook(&self, p: &Planned, _: &Exec) -> Result<(Vec<u8>, Vec<String>), CookError> {
        let VideoAudioJob(src, hash, plan, chunking) = self;
        if plan.decl.stream {
            let e = stream_audio_encoded(src, *hash, plan, *chunking)?;
            return audio::cook(&e, *chunking, p.stamp)
                .map(|(b, n)| (b, vec![format!("the video's sound: {n}")]));
        }
        let wav = audio_wav(src, plan)?;
        let pcm =
            audio::wav(&format!("{}'s sound track", src.display()), &wav).map_err(CookError)?;
        let e = audio::encode(&pcm, None).map_err(CookError)?;
        audio::cook(&e, None, p.stamp).map(|(b, n)| (b, vec![format!("the video's sound: {n}")]))
    }

    /// A video's outputs are cooked from the file each time.
    fn action(&self) -> ActionKey {
        ActionKey::Never
    }
}

/// Chunk `n` (1..) of a streamed video's chunked Opus sound track.
struct VideoAudioChunkJob(PathBuf, u64, Box<VideoPlan>, (u32, u32), u32);

impl Job for VideoAudioChunkJob {
    fn cook(&self, p: &Planned, _: &Exec) -> Result<(Vec<u8>, Vec<String>), CookError> {
        let VideoAudioChunkJob(src, hash, plan, chunking, n) = self;
        let e = stream_audio_encoded(src, *hash, plan, Some(*chunking))?;
        audio::cook_chunk(&e, *n, p.stamp).map(|b| (b, Vec::new()))
    }

    fn action(&self) -> ActionKey {
        ActionKey::Never
    }
}

/// A chunk of a long video's stream.
struct VideoChunkJob(PathBuf, u64, Box<VideoPlan>, u32);

impl Job for VideoChunkJob {
    fn cook(&self, p: &Planned, _: &Exec) -> Result<(Vec<u8>, Vec<String>), CookError> {
        let VideoChunkJob(src, h, plan, n) = self;
        cook_chunk(src, *h, plan, *n, p.stamp)
    }

    /// A video's outputs are cooked from the file each time.
    fn action(&self) -> ActionKey {
        ActionKey::Never
    }
}

/// A long video's stream: its index.
struct VideoStreamJob(PathBuf, u64, Box<VideoPlan>);

impl Job for VideoStreamJob {
    fn cook(&self, p: &Planned, _: &Exec) -> Result<(Vec<u8>, Vec<String>), CookError> {
        let VideoStreamJob(src, h, plan) = self;
        cook_stream(src, *h, plan, p.stamp)
    }

    /// A video's outputs are cooked from the file each time.
    fn action(&self) -> ActionKey {
        ActionKey::Never
    }
}

/// A long video's poster frame.
struct VideoPosterJob(PathBuf, u64, Box<VideoPlan>);

impl Job for VideoPosterJob {
    fn cook(&self, p: &Planned, ex: &Exec) -> Result<(Vec<u8>, Vec<String>), CookError> {
        let VideoPosterJob(src, h, plan) = self;
        let Exec { options, .. } = ex;
        cook_poster(src, *h, plan, &options.texture, p.stamp).map(|b| (b, Vec::new()))
    }

    /// A video's outputs are cooked from the file each time.
    fn action(&self) -> ActionKey {
        ActionKey::Never
    }
}
