//! Pack baked effect frames or procedural noise into sheets and array layers.
use super::*;
use og_core::noise::{Fbm, NoiseKind};
use std::sync::{Arc, OnceLock};

mod bake;
mod flow;
#[cfg(test)]
mod tests;
use bake::{Config, validate};

pub(crate) static TEXTURE: KindDef = KindDef {
    name: "effect-texture",
    extensions: &[],
    by_content: true,
    streams: false,
    plan,
};
pub(crate) static KINDS: &[&KindDef] = &[&TEXTURE];

/// Actual outputs of this producer, shared by planning and the content graph.
/// A reference never invents array/layer suffixes or their runtime kinds.
fn outputs(c: &Config) -> impl Iterator<Item = (String, Option<u32>, bool, bool)> {
    let all = [false, true].into_iter().flat_map(move |emission| {
        let suffix = if emission { "emission" } else { "" };
        let array = if emission { "emission#array" } else { "array" };
        std::iter::once((suffix.to_string(), None, false, emission))
            .chain(std::iter::once((array.to_string(), None, true, emission)))
            .chain((0..c.frames).map(move |f| {
                (
                    texture_array::layer_id(array, f as usize),
                    Some(f),
                    false,
                    emission,
                )
            }))
    });
    all.take_while(move |(suffix, ..)| suffix.is_empty() || c.sheet_only != Some(true))
}

pub(crate) fn derived(data: &generator::value::Data) -> Result<BTreeMap<String, String>, String> {
    let config: Config = data.decode_file_value()?;
    validate(&config)?;
    Ok(outputs(&config)
        .filter(|(suffix, _, _, _)| !suffix.is_empty())
        .map(|(suffix, _, array, _)| {
            (
                suffix,
                if array { "texture-array" } else { "texture" }.into(),
            )
        })
        .collect())
}

struct Frames {
    config: Config,
    data: OnceLock<Vec<u8>>,
    baked: Option<blake3::Hash>,
}
impl Frames {
    fn prepare(root: &Path, id: &str, config: Config) -> Result<Self, String> {
        validate(&config)?;
        let mut frames = Self {
            config,
            data: OnceLock::new(),
            baked: None,
        };
        if matches!(frames.config.mode.as_str(), "smoke" | "fire" | "explosion") {
            let file = bake::path(id);
            let path = source_path::checked(root, &file).map_err(|e| {
                format!(
                    "{file}: {} only reads a finished simulation from that file, and no command makes one: write mode fluid2d, which the cook simulates itself ({e})",
                    frames.config.mode
                )
            })?;
            let (pixels, digest) = read_bake(&path, &frames.config)
                .map_err(|e| format!("{file}: {e}; restore the bake matching {id}"))?;
            frames.data = OnceLock::from(pixels);
            frames.baked = Some(digest);
        }
        Ok(frames)
    }

    fn data(&self) -> &Vec<u8> {
        self.data.get_or_init(|| {
            let config = bake::pixel_config(&self.config);
            let key = cache::key(
                &[Area::Texture, Area::Effect],
                "effect-texture-1",
                &[
                    &config,
                    include_bytes!("effect_texture.rs"),
                    include_bytes!("effect_texture/flow.rs"),
                    include_bytes!("../../../../og-core/src/noise.rs"),
                ],
            );
            let store = cache::default_path().map(cache::Store::new);
            if let Some((data, _)) = store.as_ref().and_then(|s| s.action(&key)) {
                return data;
            }
            let data = if self.config.mode == "fluid2d" {
                flow::frames(&self.config)
            } else {
                noise_frames(&self.config)
            };
            if let Some(store) = store {
                let _ = store.put_action(&key, &data, &[]);
            }
            data
        })
    }
    fn image(&self, frame: Option<u32>, emission: bool) -> texture::Image {
        let c = &self.config;
        let (width, height) = if frame.is_some() {
            (c.size, c.size)
        } else {
            (c.size * c.columns, c.size * c.frames.div_ceil(c.columns))
        };
        let mut rgba = vec![0; width as usize * height as usize * 4];
        let data = self.data();
        for f in 0..c.frames {
            if frame.is_some_and(|v| v != f) {
                continue;
            }
            for y in 0..c.size {
                for x in 0..c.size {
                    let src = ((f * c.size * c.size + y * c.size + x) * 8) as usize
                        + usize::from(emission) * 4;
                    let (dx, dy) = if frame.is_some() {
                        (x, y)
                    } else {
                        (f % c.columns * c.size + x, f / c.columns * c.size + y)
                    };
                    let dst = ((dy * width + dx) * 4) as usize;
                    rgba[dst..dst + 4].copy_from_slice(&data[src..src + 4]);
                }
            }
        }
        texture::Image {
            width,
            height,
            rgba,
        }
    }
}

fn noise_frames(c: &Config) -> Vec<u8> {
    let noise = Fbm {
        seed: c.seed,
        frequency: c.frequency,
        kind: NoiseKind::Simplex,
        octaves: 3,
        lacunarity: 2.0,
        gain: 0.5,
        ..Fbm::default()
    };
    let mut out = Vec::with_capacity((c.size * c.size * c.frames * 8) as usize);
    for frame in 0..c.frames {
        let t = (frame + 1) as f32 * c.steps as f32 * c.dt * c.turbulence;
        for y in 0..c.size {
            let py = 1.0 - y as f32 / (c.size - 1) as f32;
            for x in 0..c.size {
                let px = x as f32 / (c.size - 1) as f32;
                let rgb = match c.mode.as_str() {
                    "curl" => noise.curl3(px, py, t).map(|v| 0.5 + 0.5 * v / c.range),
                    "worley" => {
                        [og_core::noise::worley3(
                            c.seed,
                            px * c.frequency,
                            py * c.frequency,
                            t * c.frequency,
                        )
                        .f1 / c.range; 3]
                    }
                    "noise" => [0.5 + 0.5 * noise.at(px, py, t, false) / c.range; 3],
                    _ => unreachable!("non-noise frames require a bake"),
                };
                let bytes = rgb.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8);
                out.extend_from_slice(&[bytes[0], bytes[1], bytes[2], 255, 0, 0, 0, 255]);
            }
        }
    }
    out
}

/// Bound all reads by the checked declaration, not the supplied file.
fn read_bake(path: &Path, c: &Config) -> Result<(Vec<u8>, blake3::Hash), String> {
    use std::io::Read;
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let meta = file.metadata().map_err(|e| e.to_string())?;
    let len = (c.frames * c.size * c.size * 8) as usize;
    let total = len + blake3::OUT_LEN;
    if !meta.is_file() || meta.len() != total as u64 {
        return Err(format!("expected {total} bytes"));
    }
    let mut bytes = Vec::with_capacity(total + 1);
    file.take(total as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() != total {
        return Err("bake changed during read".into());
    }
    let digest = bake::digest(c, &bytes[..len]);
    if &bytes[len..] != digest.as_bytes() {
        return Err("damaged bake or changed effect-texture parameters".into());
    }
    bytes.truncate(len);
    if bytes
        .as_chunks::<8>()
        .0
        .iter()
        .any(|pair| pair[3] != pair[7])
    {
        return Err("scattering and emission alpha differ".into());
    }
    Ok((bytes, digest))
}

fn plan<'a>(
    cx: &Cx<'a>,
    state: &mut PlanState,
    s: &'a Source,
    hash: [u8; 8],
    outs: &mut Vec<Out<'a>>,
) {
    let frames = match s.input().and_then(|c| Frames::prepare(cx.root, &s.rel, c)) {
        Ok(frames) => Arc::new(frames),
        Err(e) => {
            state
                .early_errors
                .push((s.rel.clone(), "effect-texture", e));
            return;
        }
    };
    for (suffix, frame, array, emission) in outputs(&frames.config) {
        let name = if suffix.is_empty() {
            s.rel.clone()
        } else {
            format!("{}#{suffix}", s.rel)
        };
        let st = stamp(
            &[Area::Texture, Area::Effect],
            &[
                &hash,
                name.as_bytes(),
                cx.tex_desc.as_bytes(),
                include_bytes!("effect_texture.rs"),
                include_bytes!("effect_texture/bake.rs"),
                include_bytes!("effect_texture/flow.rs"),
                frames.baked.as_ref().map_or(&[], |h| h.as_bytes()),
                include_bytes!("../../../../og-core/src/noise.rs"),
            ],
        );
        outs.push((
            name,
            if array {
                format::TextureArray::NAME
            } else {
                format::Texture::NAME
            },
            st,
            Box::new(TextureJob {
                source: s,
                frames: frames.clone(),
                frame,
                emission,
                array,
                id: format!("{}#{}array", s.rel, if emission { "emission#" } else { "" }),
            }),
        ));
    }
}
struct TextureJob<'a> {
    source: &'a Source,
    frames: Arc<Frames>,
    frame: Option<u32>,
    emission: bool,
    array: bool,
    id: String,
}
impl Job for TextureJob<'_> {
    fn cook(&self, p: &Planned, ex: &Exec) -> Result<(Vec<u8>, Vec<String>), CookError> {
        let c = &self.frames.config;
        let kind = if matches!(c.mode.as_str(), "noise" | "worley" | "curl") {
            format::kind::LINEAR
        } else {
            format::kind::COLOR
        };
        let bytes = if self.array {
            texture_array::array_blob(
                &self.id,
                (c.size, c.size),
                c.frames as usize,
                kind,
                &ex.options.texture,
                p.stamp,
            )
        } else {
            texture::cook(
                &self.frames.image(self.frame, self.emission),
                kind,
                &ex.options.texture,
                p.stamp,
            )?
        };
        Ok((
            bytes,
            vec![format!(
                "{}: {} frames, {} px, {} columns",
                c.mode, c.frames, c.size, c.columns
            )],
        ))
    }
    fn action(&self) -> crate::cook::ActionKey {
        crate::cook::ActionKey::content(&self.source.bytes, true)
    }
}
