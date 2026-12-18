use super::*;
use og_blob::{BlobWriter, StrRef, StringPool};

/// One cooked output as the manifest records it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ManifestOutput {
    /// The asset id (`models/ship.glb`, `models/ship.glb#tex0`).
    pub id: String,
    /// The blob type (`og.Model`, `og.Texture`, ...).
    pub ty: String,
    /// The file under `cooked/`.
    pub file: String,
    pub stamp: u64,
    /// FNV-1a of the file's bytes.
    pub hash: u64,
    /// The file's Subresource Integrity metadata (`sha384-<base64>`): what a
    /// loader checks bytes from another origin against.
    ///
    pub integrity: String,
    pub bytes: u64,
    /// The streaming group its asset belongs to (`None`: the first group,
    /// loaded at boot).
    pub group: Option<String>,
    /// Capability flags (`format::output_flag::*`) written at cook time so
    /// publish pruning and stats never decode asset blobs.
    pub flags: u32,
}

/// What loads a streaming group.
#[derive(Clone, Debug, PartialEq)]
pub enum StreamTrigger {
    /// Only `og.stream.request`.
    Manual,
    /// The camera within `radius` of `anchor`; unloaded past `unload`.
    Distance {
        anchor: [f32; 3],
        radius: f32,
        unload: f32,
    },
    /// The camera inside the named entity's box (its position ± half its scale).
    Volume(String),
    /// The world cells that place the declaring scene: the group
    /// holds that sub-scene's blob and the assets it names, and loads ahead
    /// of the anchors nearing those cells (og-runtime's `stream::cells`).
    Cell,
}

/// The memory the streaming groups may take until the game sets its own
/// (og.stream.setBudget): 256 MiB. A group that alone needs more does not
/// load, so the cook warns of one ([`ManifestStream::memory`]).
pub const DEFAULT_STREAM_BUDGET: u64 = 256 << 20;

/// One streaming group as the manifest records it.
#[derive(Clone, Debug, PartialEq)]
pub struct ManifestStream {
    pub name: String,
    /// The scene that declares it.
    pub scene: String,
    pub trigger: StreamTrigger,
    /// Higher loads first and unloads last.
    pub priority: i32,
    /// Its pack under `cooked/` (`stream/<name>.ogb`), its size and hash.
    pub file: String,
    pub bytes: u64,
    pub hash: u64,
    /// Its pack's Subresource Integrity metadata, as an output's.
    pub integrity: String,
    /// What its assets take once loaded (GPU textures and meshes, audio).
    pub memory: u64,
    /// Its asset ids.
    pub assets: Vec<String>,
    /// Its sounds' lengths, so a sound plays as silence of the same length
    /// (and the same ticks see it end) while the group is not resident.
    pub sounds: Vec<StreamSound>,
}

/// A grouped sound's shape: what plays as silence until its group loads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StreamSound {
    pub id: String,
    pub sample_rate: u32,
    pub channels: u32,
    pub frames: u64,
}

/// One source asset as the manifest records it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ManifestAsset {
    /// The path under `assets/`.
    pub source: String,
    pub kind: String,
    /// FNV-1a over the source and its import settings.
    pub source_hash: u64,
    pub source_bytes: u64,
    /// The engine wasm modules loading it needs (`modules nav physics`,
    /// sorted; empty: none, and no line): its records' (the IDL's
    /// `split`) and those of every asset it references, a scene's
    /// sub-scenes and prefabs included. og.scene.preload, og.load.scene
    /// and a timeline's pre-roll fetch them ahead of their first call.
    ///
    pub modules: Vec<String>,
    /// Direct cooked content dependencies, including exact subresource IDs.
    /// Hosts fetch their closure before relocating a scene's typed columns.
    pub dependencies: Vec<String>,
    pub outputs: Vec<ManifestOutput>,
}

/// `cooked/bundle.ogb`: what was cooked from what.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Manifest {
    pub cooker: String,
    /// The project's profile: `project.ts`'s creation form (`3d` or `2d`).
    /// What the build, publish and the play page take the profile from.
    pub profile: crate::look::Profile,
    /// The engine wasm modules opening the bundle needs (sorted; empty when
    /// none): its boot scene's (`project.ts` `scene`, as
    /// [`ManifestAsset::modules`]) and its `project.ts` `flow` dialogue's, or
    /// every asset's when the cook cannot name that scene. `og build` loads
    /// them beside the primary; `og.load.bundle` fetches them once the bundle
    /// opens.
    pub modules: Vec<String>,
    /// Per asset kind, the option text its stamps cover.
    pub options: BTreeMap<String, String>,
    /// Sorted by source path.
    pub assets: Vec<ManifestAsset>,
    /// The streaming groups, by name.
    pub streams: Vec<ManifestStream>,
    /// Required bundle manifests, relative to this bundle's directory and
    /// pinned by integrity. Opened before this bundle becomes ready.
    pub requires: Vec<ManifestFile>,
    /// og.motion's model (`motion/model.ogb`), for a project whose code
    /// uses og.motion: not an output, so the boot bundle never loads it;
    /// the runtime reads it in the background once the bundle is open.
    pub motion: Option<ManifestFile>,
    /// Font-pack face files explicitly reachable outside the pack's index.
    /// The web fetches these before start. These are cooked output paths
    /// (bytes and integrity in `assets`), not engine module names in
    /// `modules`: they must already be resident when a synchronous loader
    /// runs, not best-effort code prefetch hints.
    pub preload: Vec<String>,
    /// Actual scene output ID to its unique lightmap output ID.
    pub lightmaps: BTreeMap<String, String>,
    /// Zero-decode directed dependency graph (`refs` section), sorted by
    /// `(from_output, to_output, kind)`.
    pub refs: Vec<format::ManifestRefRow>,
    /// Lightweight per-output cook statistics (`stats` section), sorted by
    /// `output_index`.
    pub stats: Vec<format::ManifestStatRow>,
}

/// A file of the bundle outside its outputs and groups.
#[derive(Clone, Debug, PartialEq)]
pub struct ManifestFile {
    /// Under `cooked/`.
    pub file: String,
    pub bytes: u64,
    /// FNV-1a of its bytes.
    pub hash: u64,
    /// Its Subresource Integrity metadata, as an output's.
    pub integrity: String,
}

impl Manifest {
    /// Decodes a binary `cooked/bundle.ogb` (`og.BundleManifest`) blob.
    pub fn from_bytes(bytes: &[u8]) -> Result<Manifest, LoadError> {
        let bad = |r: String| LoadError::Manifest(r);
        let expect = Expect {
            type_hash: format::BundleManifest::type_hash(),
            stamp: None,
        };
        let blob = Blob::open(bytes, MANIFEST, &expect).map_err(|e| bad(e.to_string()))?;
        let metas = blob
            .table::<format::BundleManifestMeta>("meta", format::META_HASH)
            .map_err(|e| bad(e.to_string()))?;
        if metas.len() != 1 {
            return Err(bad(format!(
                "meta section has {} rows, expected 1",
                metas.len()
            )));
        }
        let meta = metas[0];
        if meta.flags != 0 {
            return Err(bad(format!("unsupported manifest flags {:#x}", meta.flags)));
        }
        let profile = match meta.profile {
            0 => crate::look::Profile::ThreeD,
            1 => crate::look::Profile::TwoD,
            p => return Err(bad(format!("unknown profile code {p}"))),
        };
        let asset_rows = blob
            .table::<format::ManifestAssetRow>("assets", format::ASSET_HASH)
            .map_err(|e| bad(e.to_string()))?;
        let output_rows = blob
            .table::<format::ManifestOutputRow>("outputs", format::OUTPUT_HASH)
            .map_err(|e| bad(e.to_string()))?;
        let ref_rows = blob
            .table::<format::ManifestRefRow>("refs", format::REF_HASH)
            .map_err(|e| bad(e.to_string()))?
            .into_owned();
        let stat_rows = blob
            .table::<format::ManifestStatRow>("stats", format::STAT_HASH)
            .map_err(|e| bad(e.to_string()))?
            .into_owned();
        let stream_rows = blob
            .table::<format::ManifestStreamRow>("streams", format::STREAM_HASH)
            .map_err(|e| bad(e.to_string()))?;
        let stream_sound_rows = blob
            .table::<format::StreamSoundRow>("stream_sounds", format::STREAM_SOUND_HASH)
            .map_err(|e| bad(e.to_string()))?;
        let file_rows = blob
            .table::<format::ManifestFileRow>("files", format::FILE_HASH)
            .map_err(|e| bad(e.to_string()))?;
        let kv_rows = blob
            .table::<format::KeyValueRow>("kv", format::KV_HASH)
            .map_err(|e| bad(e.to_string()))?;
        let str_refs = blob
            .table::<StrRef>("str_refs", format::STR_REF_HASH)
            .map_err(|e| bad(e.to_string()))?;

        let str_of = |r: StrRef| -> Result<String, LoadError> {
            blob.str_ref(r)
                .map(str::to_owned)
                .map_err(|e| bad(e.to_string()))
        };
        let opt_str_of = |r: og_blob::OptStrRef| -> Result<Option<String>, LoadError> {
            blob.opt_str_ref(r)
                .map(|o| o.map(str::to_owned))
                .map_err(|e| bad(e.to_string()))
        };
        let str_list = |slice: og_blob::SliceRef| -> Result<Vec<String>, LoadError> {
            let refs = blob
                .slice_of("str_refs", &str_refs, slice)
                .map_err(|e| bad(e.to_string()))?;
            refs.iter().map(|&r| str_of(r)).collect()
        };
        let read_file = |row: &format::ManifestFileRow| -> Result<ManifestFile, LoadError> {
            Ok(ManifestFile {
                file: str_of(row.file)?,
                bytes: format::join_u64(row.bytes_lo, row.bytes_hi),
                hash: format::join_u64(row.hash_lo, row.hash_hi),
                integrity: str_of(row.integrity)?,
            })
        };

        let mut options = BTreeMap::new();
        for kv in blob
            .slice_of("kv", &kv_rows, meta.options)
            .map_err(|e| bad(e.to_string()))?
        {
            options.insert(str_of(kv.key)?, str_of(kv.value)?);
        }
        let mut lightmaps = BTreeMap::new();
        for kv in blob
            .slice_of("kv", &kv_rows, meta.lightmaps)
            .map_err(|e| bad(e.to_string()))?
        {
            if lightmaps
                .insert(str_of(kv.key)?, str_of(kv.value)?)
                .is_some()
            {
                return Err(bad("a scene has more than one lightmap".into()));
            }
        }

        let requires = blob
            .slice_of("files", &file_rows, meta.requires)
            .map_err(|e| bad(e.to_string()))?
            .iter()
            .map(read_file)
            .collect::<Result<Vec<_>, _>>()?;

        let motion_slice = blob
            .slice_of("files", &file_rows, meta.motion)
            .map_err(|e| bad(e.to_string()))?;
        let motion = match motion_slice {
            [] => None,
            [row] => Some(read_file(row)?),
            _ => return Err(bad("manifest has more than one motion entry".into())),
        };

        let mut assets = Vec::with_capacity(asset_rows.len());
        for a in asset_rows.iter() {
            let outs = blob
                .slice_of("outputs", &output_rows, a.outputs)
                .map_err(|e| bad(e.to_string()))?;
            let mut outputs = Vec::with_capacity(outs.len());
            for o in outs {
                outputs.push(ManifestOutput {
                    id: str_of(o.id)?,
                    ty: str_of(o.ty)?,
                    file: str_of(o.file)?,
                    stamp: format::join_u64(o.stamp_lo, o.stamp_hi),
                    hash: format::join_u64(o.hash_lo, o.hash_hi),
                    integrity: str_of(o.integrity)?,
                    bytes: format::join_u64(o.bytes_lo, o.bytes_hi),
                    group: opt_str_of(o.group)?,
                    flags: o.flags,
                });
            }
            assets.push(ManifestAsset {
                source: str_of(a.source)?,
                kind: str_of(a.kind)?,
                source_hash: format::join_u64(a.source_hash_lo, a.source_hash_hi),
                source_bytes: format::join_u64(a.source_bytes_lo, a.source_bytes_hi),
                modules: str_list(a.modules)?,
                dependencies: str_list(a.dependencies)?,
                outputs,
            });
        }

        let mut streams = Vec::with_capacity(stream_rows.len());
        for st in stream_rows.iter() {
            let trigger = match st.trigger_kind {
                format::trigger_kind::MANUAL => StreamTrigger::Manual,
                format::trigger_kind::CELL => StreamTrigger::Cell,
                format::trigger_kind::VOLUME => StreamTrigger::Volume(str_of(st.trigger_volume)?),
                format::trigger_kind::DISTANCE => StreamTrigger::Distance {
                    anchor: [st.anchor_x, st.anchor_y, st.anchor_z],
                    radius: st.radius,
                    unload: st.unload,
                },
                k => return Err(bad(format!("unknown stream trigger kind {k}"))),
            };
            let sound_rows = blob
                .slice_of("stream_sounds", &stream_sound_rows, st.sounds)
                .map_err(|e| bad(e.to_string()))?;
            let mut sounds = Vec::with_capacity(sound_rows.len());
            for s in sound_rows {
                sounds.push(StreamSound {
                    id: str_of(s.id)?,
                    sample_rate: s.sample_rate,
                    channels: s.channels,
                    frames: format::join_u64(s.frames_lo, s.frames_hi),
                });
            }
            streams.push(ManifestStream {
                name: str_of(st.name)?,
                scene: str_of(st.scene)?,
                trigger,
                priority: st.priority,
                file: str_of(st.file)?,
                bytes: format::join_u64(st.bytes_lo, st.bytes_hi),
                hash: format::join_u64(st.hash_lo, st.hash_hi),
                integrity: str_of(st.integrity)?,
                memory: format::join_u64(st.memory_lo, st.memory_hi),
                assets: str_list(st.assets)?,
                sounds,
            });
        }

        Ok(Manifest {
            cooker: str_of(meta.cooker)?,
            profile,
            modules: str_list(meta.modules)?,
            options,
            assets,
            streams,
            requires,
            motion,
            preload: str_list(meta.preload)?,
            lightmaps,
            refs: ref_rows,
            stats: stat_rows,
        })
    }

    /// Encodes the manifest as a deterministic `og.BundleManifest` `.ogb` blob.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut pool = StringPool::new();
        let mut str_refs = Vec::<StrRef>::new();
        let mut kv_rows = Vec::<format::KeyValueRow>::new();
        let mut file_rows = Vec::<format::ManifestFileRow>::new();
        let mut output_rows = Vec::<format::ManifestOutputRow>::new();
        let mut asset_rows = Vec::<format::ManifestAssetRow>::with_capacity(self.assets.len());
        let mut stream_sound_rows = Vec::<format::StreamSoundRow>::new();
        let mut stream_rows = Vec::<format::ManifestStreamRow>::with_capacity(self.streams.len());

        let push_strs = |pool: &mut StringPool, out: &mut Vec<StrRef>, list: &[String]| {
            let refs: Vec<StrRef> = list.iter().map(|s| pool.push(s)).collect();
            StringPool::slice_push(out, refs)
        };
        let push_file = |pool: &mut StringPool, f: &ManifestFile| {
            let (bytes_lo, bytes_hi) = format::split_u64(f.bytes);
            let (hash_lo, hash_hi) = format::split_u64(f.hash);
            format::ManifestFileRow {
                file: pool.push(&f.file),
                integrity: pool.push(&f.integrity),
                bytes_lo,
                bytes_hi,
                hash_lo,
                hash_hi,
            }
        };

        let cooker = pool.push(&self.cooker);
        let profile = match self.profile {
            crate::look::Profile::ThreeD => 0,
            crate::look::Profile::TwoD => 1,
        };
        let modules = push_strs(&mut pool, &mut str_refs, &self.modules);
        let preload = push_strs(&mut pool, &mut str_refs, &self.preload);

        let opt_items: Vec<_> = self
            .options
            .iter()
            .map(|(k, v)| format::KeyValueRow {
                key: pool.push(k),
                value: pool.push(v),
            })
            .collect();
        let options = StringPool::slice_push(&mut kv_rows, opt_items);

        let lm_items: Vec<_> = self
            .lightmaps
            .iter()
            .map(|(k, v)| format::KeyValueRow {
                key: pool.push(k),
                value: pool.push(v),
            })
            .collect();
        let lightmaps = StringPool::slice_push(&mut kv_rows, lm_items);

        let req_items: Vec<_> = self
            .requires
            .iter()
            .map(|f| push_file(&mut pool, f))
            .collect();
        let requires = StringPool::slice_push(&mut file_rows, req_items);

        let motion_items: Vec<_> = self
            .motion
            .iter()
            .map(|f| push_file(&mut pool, f))
            .collect();
        let motion = StringPool::slice_push(&mut file_rows, motion_items);
        for a in &self.assets {
            let a_modules = push_strs(&mut pool, &mut str_refs, &a.modules);
            let a_deps = push_strs(&mut pool, &mut str_refs, &a.dependencies);
            let outs: Vec<_> = a
                .outputs
                .iter()
                .map(|o| {
                    let (stamp_lo, stamp_hi) = format::split_u64(o.stamp);
                    let (hash_lo, hash_hi) = format::split_u64(o.hash);
                    let (bytes_lo, bytes_hi) = format::split_u64(o.bytes);
                    format::ManifestOutputRow {
                        id: pool.push(&o.id),
                        ty: pool.push(&o.ty),
                        file: pool.push(&o.file),
                        integrity: pool.push(&o.integrity),
                        group: pool.push_opt(o.group.as_deref()),
                        stamp_lo,
                        stamp_hi,
                        hash_lo,
                        hash_hi,
                        bytes_lo,
                        bytes_hi,
                        flags: o.flags,
                        _pad: 0,
                    }
                })
                .collect();
            let outputs = StringPool::slice_push(&mut output_rows, outs);
            let (source_hash_lo, source_hash_hi) = format::split_u64(a.source_hash);
            let (source_bytes_lo, source_bytes_hi) = format::split_u64(a.source_bytes);
            asset_rows.push(format::ManifestAssetRow {
                source: pool.push(&a.source),
                kind: pool.push(&a.kind),
                source_hash_lo,
                source_hash_hi,
                source_bytes_lo,
                source_bytes_hi,
                modules: a_modules,
                dependencies: a_deps,
                outputs,
            });
        }

        for g in &self.streams {
            let (trigger_kind, trigger_volume, anchor, radius, unload) = match &g.trigger {
                StreamTrigger::Manual => (
                    format::trigger_kind::MANUAL,
                    StrRef::EMPTY,
                    [0.0; 3],
                    0.0,
                    0.0,
                ),
                StreamTrigger::Cell => (
                    format::trigger_kind::CELL,
                    StrRef::EMPTY,
                    [0.0; 3],
                    0.0,
                    0.0,
                ),
                StreamTrigger::Volume(v) => (
                    format::trigger_kind::VOLUME,
                    pool.push(v),
                    [0.0; 3],
                    0.0,
                    0.0,
                ),
                StreamTrigger::Distance {
                    anchor,
                    radius,
                    unload,
                } => (
                    format::trigger_kind::DISTANCE,
                    StrRef::EMPTY,
                    *anchor,
                    *radius,
                    *unload,
                ),
            };
            let g_assets = push_strs(&mut pool, &mut str_refs, &g.assets);
            let sound_items: Vec<_> = g
                .sounds
                .iter()
                .map(|s| {
                    let (frames_lo, frames_hi) = format::split_u64(s.frames);
                    format::StreamSoundRow {
                        id: pool.push(&s.id),
                        sample_rate: s.sample_rate,
                        channels: s.channels,
                        frames_lo,
                        frames_hi,
                    }
                })
                .collect();
            let sounds = StringPool::slice_push(&mut stream_sound_rows, sound_items);
            let (bytes_lo, bytes_hi) = format::split_u64(g.bytes);
            let (hash_lo, hash_hi) = format::split_u64(g.hash);
            let (memory_lo, memory_hi) = format::split_u64(g.memory);
            stream_rows.push(format::ManifestStreamRow {
                name: pool.push(&g.name),
                scene: pool.push(&g.scene),
                file: pool.push(&g.file),
                integrity: pool.push(&g.integrity),
                trigger_volume,
                trigger_kind,
                priority: g.priority,
                anchor_x: anchor[0],
                anchor_y: anchor[1],
                anchor_z: anchor[2],
                radius,
                unload,
                reserved: 0,
                bytes_lo,
                bytes_hi,
                hash_lo,
                hash_hi,
                memory_lo,
                memory_hi,
                assets: g_assets,
                sounds,
            });
        }

        let meta = format::BundleManifestMeta {
            cooker,
            profile,
            flags: 0,
            modules,
            preload,
            options,
            lightmaps,
            requires,
            motion,
        };

        let mut ref_rows = self.refs.clone();
        ref_rows.sort();
        ref_rows.dedup();
        let mut stat_rows = self.stats.clone();
        stat_rows.sort_by_key(|s| s.output_index);

        let mut writer = BlobWriter::new(format::BundleManifest::type_hash(), 0);
        writer
            .table("meta", &[meta], format::META_HASH)
            .table("assets", &asset_rows, format::ASSET_HASH)
            .table("outputs", &output_rows, format::OUTPUT_HASH)
            .table("refs", &ref_rows, format::REF_HASH)
            .table("stats", &stat_rows, format::STAT_HASH)
            .table("streams", &stream_rows, format::STREAM_HASH)
            .table(
                "stream_sounds",
                &stream_sound_rows,
                format::STREAM_SOUND_HASH,
            )
            .table("files", &file_rows, format::FILE_HASH)
            .table("kv", &kv_rows, format::KV_HASH)
            .table("str_refs", &str_refs, format::STR_REF_HASH)
            .strings(pool);
        writer.finish()
    }

    /// Every output, by asset id.
    pub fn outputs(&self) -> impl Iterator<Item = &ManifestOutput> {
        self.assets.iter().flat_map(|a| a.outputs.iter())
    }
}

// ── phase 3: streaming groups ────────────────────────────────────────────

/// The files of a streaming group's pack (`cooked/stream/<group>.ogb`):
/// each path under `cooked/` with its bytes, in the pack's order.
pub fn unpack(bytes: &[u8]) -> Result<Vec<(String, Vec<u8>)>, LoadError> {
    let words = og_blob::AlignedBytes::from_slice(bytes);
    let expect = Expect {
        type_hash: format::StreamPack::type_hash(),
        stamp: None,
    };
    let blob = Blob::open(words.as_slice(), "stream pack", &expect)?;
    let files = table::<format::StreamFileRow>(&blob, "files")?;
    let names = blob.raw("names")?;
    let data = blob.raw("data")?;
    let mut out = Vec::with_capacity(files.len());
    for f in &files {
        let name_end = (f.name_at as usize)
            .checked_add(f.name_len as usize)
            .ok_or_else(|| invalid(&blob, "a file's name range overflows"))?;
        let name = names
            .get(f.name_at as usize..name_end)
            .and_then(|b| std::str::from_utf8(b).ok())
            .ok_or_else(|| invalid(&blob, "a file's name is out of range"))?;
        if !super::is_confined_relative_path(name) {
            return Err(invalid(&blob, "a file's name escapes the bundle directory"));
        }
        let data_end = (f.data_at as usize)
            .checked_add(f.data_len as usize)
            .ok_or_else(|| invalid(&blob, "a file's data range overflows"))?;
        let bytes = data
            .get(f.data_at as usize..data_end)
            .ok_or_else(|| invalid(&blob, "a file's bytes are out of range"))?;
        out.push((name.to_string(), bytes.to_vec()));
    }
    Ok(out)
}
