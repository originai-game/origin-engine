//! Interface pieces built from solids and materials (`file["ui-part"]`),
//! drawn to a colour texture.
use super::*;
use og_author::source_schemas::procedural::UiPartInput;

mod render;
mod shape;
#[cfg(test)]
mod tests;

pub(crate) static UI_PART: KindDef = KindDef {
    name: "ui-part",
    extensions: &[],
    by_content: true,
    streams: false,
    plan,
};
pub(crate) static KINDS: &[&KindDef] = &[&UI_PART];

fn plan<'a>(
    cx: &Cx<'a>,
    state: &mut PlanState,
    s: &'a Source,
    hash: [u8; 8],
    outs: &mut Vec<Out<'a>>,
) {
    let part = match s.input::<UiPartInput>() {
        Ok(part) => part,
        Err(e) => {
            state.early_errors.push((s.rel.clone(), "ui-part", e));
            return;
        }
    };
    let st = stamp(
        &[Area::Texture],
        &[
            &hash,
            s.rel.as_bytes(),
            cx.tex_desc.as_bytes(),
            include_bytes!("ui_part/render.rs"),
            include_bytes!("ui_part/shape.rs"),
            include_bytes!("../../../../og-core/src/noise.rs"),
        ],
    );
    outs.push((
        s.rel.clone(),
        format::Texture::NAME,
        st,
        Box::new(PartJob { source: s, part }),
    ));
}

struct PartJob<'a> {
    source: &'a Source,
    part: UiPartInput,
}
impl Job for PartJob<'_> {
    fn cook(&self, p: &Planned, ex: &Exec) -> Result<(Vec<u8>, Vec<String>), CookError> {
        let image = render::render(&self.part)
            .map_err(|e| CookError(format!("{}: {e}", self.source.rel)))?;
        let bytes = texture::cook(&image, format::kind::COLOR, &ex.options.texture, p.stamp)?;
        let [w, h] = self.part.size;
        Ok((
            bytes,
            vec![format!("{} solids, {w} by {h} px", self.part.solids.len())],
        ))
    }
    fn action(&self) -> crate::cook::ActionKey {
        crate::cook::ActionKey::content(&self.source.bytes, true)
    }
}
