//! Cooked bytes, not decoded upload copies, back resident GPU textures.

use super::*;

pub(crate) fn release_uploaded_textures(
    eng: &Engine,
    rs: &mut crate::present::extract::RenderState,
) {
    let Some(backend) = &rs.backend else { return };
    let formats = backend.texture_formats();
    let mut uploaded_ids: Vec<String> = Vec::new();
    for (&texture, id) in &rs.decoded.ids {
        if rs.decoded.pending.iter().any(|(h, _)| *h == texture)
            || !backend.texture_uploaded(&rs.scene, texture)
            || rs.scene.release_if_recoverable(texture)
        {
            continue;
        }
        let owner = rs.decoded.bundles.get(&texture).copied();
        let id = {
            let a = eng.assets.borrow();
            // Uploading a stand-in must not cancel the transcode that
            // replaces it. The pack can already be resident at this point.
            if a.group_from(id, owner).is_some_and(|g| {
                !a.stream.resident(&g) || a.stream.texture_placeholder(&g, texture)
            }) {
                continue;
            }
            uploaded_ids.push(id.clone());
            // A pending swap still displays its old source; a completed
            // swap changes the revision and resets its recovery closure.
            if a.bundle_from(&og_bundle::runtime::mips_id(id), owner)
                .is_ok()
            {
                let Some(id) = crate::world::stream::mips::recovery_id(&a, texture) else {
                    continue;
                };
                id
            } else {
                id.clone()
            }
        };
        let engine_id = eng.id;
        let formats = formats.clone();
        rs.scene.release_texture_source(texture, move || {
            let eng = crate::engine::engine(engine_id)?;
            let a = eng.assets.borrow();
            let tex = match a.texture_from(&id, owner, formats.as_ref()) {
                Fetch::Ready(tex) => tex,
                Fetch::Pending => return Err(format!("{id}: texture recovery is pending")),
                Fetch::Failed(e) => return Err(e),
            };
            // Natively it is transcoded again here, at once.
            #[cfg(not(target_arch = "wasm32"))]
            return tex
                .to_texture_source(formats.as_ref())
                .map_err(|e| format!("{id}: {e}"));
            #[cfg(target_arch = "wasm32")]
            match hooks().map(|h| h.texture(&tex, formats.as_ref())) {
                Some(Fetch::Ready(source)) => Ok(source),
                Some(Fetch::Pending) => Err(format!("{id}: texture recovery is pending")),
                Some(Fetch::Failed(reason)) => Err(format!("{id}: {reason}")),
                None => Err("no host is installed to recover textures".into()),
            }
        });
    }
    if !uploaded_ids.is_empty() {
        rs.decoded.forget_prepared(&uploaded_ids);
    }
}
