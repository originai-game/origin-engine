//! Animation blobs, skin streams and morph targets.

use glam::{Mat4, Quat, Vec3};
use og_blob::{Blob, Expect};
use og_bundle::format::{self, *};
use og_bundle::meshopt_codec;
use og_bundle::runtime::{LoadError, asset_id, invalid, one, table};

/// How a generated human mesh is fitted. Imported skins keep their painted rig.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Wear {
    Painted = 0,
    Rigid = 1,
    Top = 2,
    Bottom = 3,
}

/// How a garment an import put on a person hangs from the hips.
#[derive(Clone, Debug, PartialEq)]
pub struct Hang {
    pub mesh: u32,
    /// How far below its top it is held, and the way down from there over
    /// which it comes free (m).
    pub pin_top: f32,
    pub pin_fade: f32,
    /// The bones it lies on: the nodes at their ends, and how thick the body
    /// is there (m).
    pub on: Vec<([u32; 2], [f32; 2])>,
}

impl Hang {
    /// Those an animation blob tells of, lowest hem first.
    pub fn read(blob: &Blob<'_>) -> Result<Vec<Hang>, LoadError> {
        let bytes = blob.raw_opt("hang").unwrap_or_default();
        let mut words = (bytes.as_chunks::<4>().0.iter()).map(|b| u32::from_le_bytes(*b));
        let mut out = Vec::new();
        while let Some(mesh) = words.next() {
            let mut next = || words.next().ok_or_else(|| invalid(blob, "hang: cut short"));
            let (pin_top, pin_fade) = (f32::from_bits(next()?), f32::from_bits(next()?));
            let mut on = Vec::new();
            for _ in 0..next()? {
                let ends = [next()?, next()?];
                on.push((ends, [f32::from_bits(next()?), f32::from_bits(next()?)]));
            }
            out.push(Hang {
                mesh,
                pin_top,
                pin_fade,
                on,
            });
        }
        Ok(out)
    }
}

/// The joints and weights of one skinned model primitive, per cooked vertex.
#[derive(Clone, Debug, PartialEq)]
pub struct SkinStream {
    /// The primitive's index in the model blob (og-bundle's `CookedModel::primitives`).
    pub primitive: usize,
    pub mesh: usize,
    pub wear: Wear,
    pub hang: Option<std::sync::Arc<Hang>>,
    /// What its mesh is made of (og-core's `FABRIC_*`), and per cooked vertex
    /// what piece of a garment it is of (empty: cloth).
    pub fabric: u32,
    pub pieces: Vec<u8>,
    /// Indices into the skin's joints.
    pub joints: Vec<[u16; 4]>,
    /// Summing to 1 (cooked as unorm16 summing to 65535).
    pub weights: Vec<[f32; 4]>,
}

/// The morph targets of one model primitive, per cooked vertex.
#[derive(Clone, Debug, PartialEq)]
pub struct MorphTargets {
    pub primitive: usize,
    pub mesh: usize,
    /// Per target: its name (empty when unnamed) and default weight.
    pub names: Vec<String>,
    pub default_weights: Vec<f32>,
    /// Per target, per vertex: the position delta.
    pub positions: Vec<Vec<Vec3>>,
    /// Per target, per vertex: the normal delta, when every target has one.
    pub normals: Option<Vec<Vec<Vec3>>>,
}

/// A decoded animation blob.
#[derive(Clone, Debug, PartialEq)]
pub struct CookedAnimation {
    pub id: String,
    pub skeleton: crate::SkeletonAsset,
    pub clips: Vec<crate::ClipAsset>,
    /// glTF node.skin in the same topological order as the model's nodes.
    pub node_skins: Vec<u32>,
    pub skin_streams: Vec<SkinStream>,
    pub morphs: Vec<MorphTargets>,
}

impl CookedAnimation {
    /// The clip called `name`.
    pub fn clip(&self, name: &str) -> Option<&crate::ClipAsset> {
        self.clips.iter().find(|c| c.name == name)
    }

    /// Decodes an animation blob from its bytes alone, without a manifest
    /// (the cook reads back the blobs it retargets from and onto).
    pub fn from_bytes(id: &str, bytes: &[u8]) -> Result<CookedAnimation, LoadError> {
        let aligned = og_blob::AlignedBytes::from_slice(bytes);
        let expect = Expect {
            type_hash: format::Animation::type_hash(),
            stamp: None,
        };
        let blob = Blob::open(aligned.as_slice(), id, &expect)?;
        CookedAnimation::decode(asset_id(id), &blob)
    }

    pub(crate) fn decode(id: &str, blob: &Blob) -> Result<CookedAnimation, LoadError> {
        let bad = |r: String| invalid(blob, r);
        let meta = one::<AnimMeta>(blob)?;
        let nodes = table::<NodeRow>(blob, "nodes")?;
        let hidden = blob.table::<u32>("hidden", 0)?.into_owned();
        let skins = table::<SkinRow>(blob, "skins")?;
        let joints = blob.table::<u32>("joints", 0)?.into_owned();
        let ibms = blob.table::<f32>("inverse_binds", 0)?.into_owned();
        let clips = table::<ClipRow>(blob, "clips")?;
        let placements = table::<ClipPlacement>(blob, "placements")?;
        if placements.len() != clips.len() {
            return Err(bad("expected one placement per clip".into()));
        }
        let channels = table::<ChannelRow>(blob, "channels")?;
        let samples = blob.table::<f32>("samples", 0)?.into_owned();
        let packed = blob.table::<u16>("packed", 0)?.into_owned();
        let events = table::<EventRow>(blob, "events")?;
        let streams = table::<SkinStreamRow>(blob, "skin_streams")?;
        let skin_data = blob.raw("skin_data")?;
        let morphs = table::<MorphRow>(blob, "morphs")?;
        let targets = table::<TargetRow>(blob, "targets")?;
        let morph_data = blob.raw("morph_data")?;
        let strings = blob.raw("strings")?;
        let s = |o: u32, l: u32| {
            pool_str(strings, o, l)
                .map(str::to_string)
                .ok_or_else(|| bad("string out of range".into()))
        };
        if nodes.len() != meta.node_count as usize
            || hidden.len() != meta.hidden_count as usize
            || clips.len() != meta.clip_count as usize
            || ibms.len() != joints.len() * 16
        {
            return Err(bad("counts disagree with the meta row".into()));
        }
        let mut skeleton = crate::SkeletonAsset {
            hidden,
            human_bones: table::<HumanBoneRow>(blob, "human_bones")?,
            constraints: table::<NodeConstraintRow>(blob, "constraints")?,
            follows: table::<FollowRow>(blob, "follows")?,
            joint_shapes: table::<JointShapesRow>(blob, "joint_shapes")?,
            shape_samples: blob.table::<[f32; 3]>("shape_samples", 0)?.into_owned(),
            ..Default::default()
        };
        for n in &nodes {
            if n.skin != NONE && n.skin as usize >= skins.len() {
                return Err(bad(format!("node skin {} out of range", n.skin)));
            }
            skeleton.nodes.push(crate::SkeletonNode {
                name: s(n.name_offset, n.name_len)?,
                parent: n.parent,
                rest: crate::Trs::new(
                    Vec3::new(n.tx, n.ty, n.tz),
                    Quat::from_xyzw(n.rx, n.ry, n.rz, n.rw),
                    Vec3::new(n.sx, n.sy, n.sz),
                ),
                mesh: n.mesh,
            });
        }
        for k in &skins {
            let r = k.joint_first as usize..(k.joint_first + k.joint_count) as usize;
            let js = joints
                .get(r.clone())
                .ok_or_else(|| bad("skin joints out of range".into()))?
                .to_vec();
            let inverse_bind = r
                .map(|j| Mat4::from_cols_slice(&ibms[j * 16..j * 16 + 16]))
                .collect();
            skeleton.skins.push(crate::Skin {
                name: s(k.name_offset, k.name_len)?,
                joints: js,
                inverse_bind,
            });
        }
        skeleton
            .validate()
            .map_err(|e| bad(e.reason().to_string()))?;
        let mut out_clips = Vec::with_capacity(clips.len());
        for (c, &placement) in clips.iter().zip(&placements) {
            let rows = channels
                .get(c.channel_first as usize..(c.channel_first + c.channel_count) as usize)
                .ok_or_else(|| bad("clip channels out of range".into()))?;
            let mut chs = Vec::with_capacity(rows.len());
            for ch in rows {
                let path = crate::ChannelPath::from_code(ch.path)
                    .ok_or_else(|| bad(format!("channel path {}", ch.path)))?;
                let data = super::anim_codec::samples(ch, c.frames, &samples, &packed)
                    .map_err(|e| bad(format!("clip channel: {e}")))?;
                let node_name = skeleton
                    .nodes
                    .get(ch.node as usize)
                    .map(|n| n.name.clone())
                    .ok_or_else(|| bad("channel node out of range".into()))?;
                chs.push(crate::Channel {
                    node: ch.node,
                    node_name,
                    path,
                    step: ch.interpolation == format::interpolation::STEP,
                    lanes: ch.lanes,
                    samples: data,
                });
            }
            let evs = events
                .get(c.event_first as usize..(c.event_first + c.event_count) as usize)
                .ok_or_else(|| bad("clip events out of range".into()))?
                .iter()
                .map(|e| {
                    Ok(crate::ClipEvent {
                        name: s(e.name_offset, e.name_len)?,
                        time: e.time,
                    })
                })
                .collect::<Result<Vec<_>, LoadError>>()?;
            let clip = crate::ClipAsset {
                name: s(c.name_offset, c.name_len)?,
                duration: c.duration,
                rate: c.rate,
                source_rate: c.source_rate,
                placement,
                frames: c.frames,
                channels: chs,
                events: evs,
            };
            clip.validate().map_err(|e| bad(e.reason().to_string()))?;
            out_clips.push(clip);
        }
        let slice = |data: &'_ [u8], o: u32, l: u32| -> Result<std::ops::Range<usize>, LoadError> {
            let (o, l) = (o as usize, l as usize);
            (o + l <= data.len())
                .then_some(o..o + l)
                .ok_or_else(|| bad("stream out of range".into()))
        };
        let wear = blob.raw_opt("wear").unwrap_or_default();
        let fabric = blob.raw_opt("fabric").unwrap_or_default();
        let pieces = blob.raw_opt("pieces").unwrap_or_default();
        let mut first = 0;
        let hangs: Vec<_> = (Hang::read(blob)?.into_iter())
            .map(std::sync::Arc::new)
            .collect();
        if (hangs.iter().flat_map(|h| &h.on))
            .any(|(n, _)| n.iter().any(|&n| n as usize >= nodes.len()))
        {
            return Err(bad("a garment hangs on a node out of range".into()));
        }
        let mut skin_streams = Vec::with_capacity(streams.len());
        for st in &streams {
            let n = st.vertex_count as usize;
            let raw = meshopt_codec::decode_vertex_buffer(
                &skin_data[slice(skin_data, st.data_offset, st.data_size)?],
                n,
                16,
            )
            .map_err(|e| bad(format!("skin stream: {e}")))?;
            let u16s: Vec<u16> = raw
                .as_chunks::<2>()
                .0
                .iter()
                .map(|b| u16::from_le_bytes([b[0], b[1]]))
                .collect();
            let mut joints_out = Vec::with_capacity(n);
            let mut weights_out = Vec::with_capacity(n);
            for v in u16s.as_chunks::<8>().0 {
                joints_out.push([v[0], v[1], v[2], v[3]]);
                weights_out.push([
                    v[4] as f32 / 65535.0,
                    v[5] as f32 / 65535.0,
                    v[6] as f32 / 65535.0,
                    v[7] as f32 / 65535.0,
                ]);
            }
            // Every stream's points in a row, where any is not plain cloth.
            let own = pieces.get(first..first + n).unwrap_or_default();
            first += n;
            skin_streams.push(SkinStream {
                fabric: fabric.get(st.mesh as usize).map_or(0, |&f| u32::from(f)),
                pieces: if own.iter().any(|&p| p != 0) {
                    own.to_vec()
                } else {
                    Vec::new()
                },
                primitive: st.primitive as usize,
                mesh: st.mesh as usize,
                wear: match wear.get(st.mesh as usize).copied().unwrap_or(0) {
                    0 => Wear::Painted,
                    1 => Wear::Rigid,
                    2 => Wear::Top,
                    3 => Wear::Bottom,
                    _ => return Err(bad("unknown garment fit".into())),
                },
                hang: hangs.iter().find(|h| h.mesh == st.mesh).cloned(),
                joints: joints_out,
                weights: weights_out,
            });
        }
        let mut out_morphs = Vec::with_capacity(morphs.len());
        for m in &morphs {
            let (n, k, moved) = (
                m.vertex_count as usize,
                m.target_count as usize,
                m.moved as usize,
            );
            let stride = if m.normals != 0 { 12 } else { 8 };
            let decode =
                |o: u32, l: u32, count: usize, stride: usize| -> Result<Vec<u8>, LoadError> {
                    if count == 0 {
                        return Ok(Vec::new());
                    }
                    meshopt_codec::decode_vertex_buffer(
                        &morph_data[slice(morph_data, o, l)?],
                        count,
                        stride,
                    )
                    .map_err(|e| bad(format!("morph stream: {e}")))
                };
            let raw = decode(m.data_offset, m.data_size, moved, stride)?;
            let count = (m.copies as usize)
                .checked_mul(2)
                .and_then(|c| moved.checked_add(c))
                .ok_or_else(|| bad("morph index count overflow".into()))?;
            let index = decode(m.index_offset, m.index_size, count, 4)?;
            let index: Vec<usize> = index
                .as_chunks::<4>()
                .0
                .iter()
                .map(|b| u32::from_le_bytes(*b) as usize)
                .collect();
            let (index, copies) = index.split_at(moved);
            if copies.iter().any(|&i| i >= n) {
                return Err(bad("morph copy out of range".into()));
            }
            let delta = |at: usize, step: f32| {
                let read = |i: usize| i16::from_le_bytes([raw[i], raw[i + 1]]) as f32;
                Vec3::new(read(at), read(at + 2), read(at + 4)) * step
            };
            let rows = targets
                .get(m.target_first as usize..m.target_first as usize + k)
                .ok_or_else(|| bad("morph targets out of range".into()))?;
            let mut positions = vec![vec![Vec3::ZERO; n]; k];
            let mut normals = (m.normals != 0).then(|| vec![vec![Vec3::ZERO; n]; k]);
            for (t, row) in rows.iter().enumerate() {
                let (first, count) = (row.moved_first as usize, row.moved_count as usize);
                if first + count > moved {
                    return Err(bad("morph target's moved vertices out of range".into()));
                }
                for (e, &v) in index.iter().enumerate().skip(first).take(count) {
                    if v >= n {
                        return Err(bad(format!("morph vertex {v} of {n}")));
                    }
                    let at = e * stride;
                    positions[t][v] = delta(at, row.position_step);
                    if let Some(normals) = normals.as_mut() {
                        normals[t][v] = delta(at + 6, row.normal_step);
                    }
                }
                if count != 0 {
                    for &[to, from] in copies.as_chunks::<2>().0 {
                        positions[t][to] = positions[t][from];
                        if let Some(normals) = normals.as_mut() {
                            normals[t][to] = normals[t][from];
                        }
                    }
                }
            }
            let target_names: Vec<String> = rows
                .iter()
                .map(|t| s(t.name_offset, t.name_len))
                .collect::<Result<_, _>>()?;
            if skeleton.morph_names.len() < target_names.len() {
                skeleton
                    .morph_names
                    .resize(target_names.len(), String::new());
            }
            for (ti, nm) in target_names.iter().enumerate() {
                if skeleton.morph_names[ti].is_empty() && !nm.is_empty() {
                    skeleton.morph_names[ti] = nm.clone();
                }
            }
            out_morphs.push(MorphTargets {
                primitive: m.primitive as usize,
                mesh: m.mesh as usize,
                names: target_names,
                default_weights: rows.iter().map(|t| t.default_weight).collect(),
                positions,
                normals,
            });
        }
        Ok(CookedAnimation {
            id: id.to_string(),
            skeleton,
            clips: out_clips,
            node_skins: nodes.iter().map(|n| n.skin).collect(),
            skin_streams,
            morphs: out_morphs,
        })
    }
}
