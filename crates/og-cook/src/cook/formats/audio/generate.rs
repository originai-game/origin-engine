//! Typed PCM source data enters the ordinary sound import/encoding path.
use crate::cook::generator;
pub use og_author::source_schemas::world::source_data::PcmInput as Pcm;
use std::collections::BTreeMap;

pub(crate) fn into_pcm(pcm: Pcm) -> Result<super::Pcm, String> {
    pcm.shape()?;
    Ok(super::Pcm {
        rate: pcm.rate,
        channels: pcm.channels,
        samples: pcm.samples.into_iter().map(super::quantize).collect(),
        from: "typed float PCM".into(),
    })
}

pub(crate) fn derived(data: &generator::value::Data) -> Result<BTreeMap<String, String>, String> {
    let pcm: Pcm = data.decode_file_value()?;
    let (rate, channels, frames) = pcm.shape()?;
    Ok(super::SoundSettings::default()
        .chunking(rate, channels, frames)
        .into_iter()
        .flat_map(|(_, count)| 1..count)
        .map(|n| (format!("chunk{n}"), "sound-chunk".into()))
        .collect())
}
