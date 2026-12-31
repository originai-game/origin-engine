//! An EXR without red, green and blue: a height or displacement map as it is usually saved, one
//! channel of depth. The `image` crate reads coloured ones only.

use exr::meta::{MetaData, header::Header};
use exr::prelude::*;
use std::io::Cursor;

/// The first header that is such an image's; `None` for a coloured EXR and for other files.
fn header(bytes: &[u8]) -> Option<Header> {
    if !exr::meta::magic_number::is_exr(&mut Cursor::new(bytes)).unwrap_or(false) {
        return None;
    }
    let headers = MetaData::read_from_buffered(bytes, false).ok()?.headers;
    let coloured = |h: &Header| {
        let has = |name: &str| h.channels.list.iter().any(|c| c.name.eq(name));
        has("R") && has("G") && has("B")
    };
    if headers.iter().any(coloured) {
        return None;
    }
    headers.into_iter().find(|h| !h.deep)
}

pub(crate) fn size(bytes: &[u8]) -> Option<(u32, u32)> {
    let size = header(bytes)?.layer_size;
    Some((size.0 as u32, size.1 as u32))
}

/// An image's width, height and values, as stored.
type Grey = (u32, u32, Vec<f32>);

/// Its first channel but for alpha.
pub(crate) fn decode(bytes: &[u8]) -> Option<std::result::Result<Grey, String>> {
    header(bytes)?;
    let image = read()
        .no_deep_data()
        .largest_resolution_level()
        .all_channels()
        .first_valid_layer()
        .all_attributes()
        .from_buffered(Cursor::new(bytes));
    Some(image.map_err(|e| e.to_string()).and_then(|image| {
        let layer = image.layer_data;
        let channel = (layer.channel_data.list.iter())
            .find(|c| !c.name.eq("A"))
            .ok_or("an EXR of nothing but alpha")?;
        Ok((
            layer.size.0 as u32,
            layer.size.1 as u32,
            channel.sample_data.values_as_f32().collect(),
        ))
    }))
}
