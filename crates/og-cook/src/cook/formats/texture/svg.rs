//! SVG texture decoding and inspection. Source references are measured on
//! the XML, before usvg resolves references and discards unused definitions.

use super::Image;
use resvg::{tiny_skia, usvg};
use std::collections::BTreeSet;

fn options() -> usvg::Options<'static> {
    // `currentColor` is white, the tint, as in a cooked vector.
    usvg::Options {
        style_sheet: Some("svg { color: white }".into()),
        ..Default::default()
    }
}

pub(super) fn decode(bytes: &[u8]) -> Result<Image, String> {
    let tree = usvg::Tree::from_data(bytes, &options()).map_err(|e| format!("SVG: {e}"))?;
    raster(&tree, 1.0)
}

fn raster(tree: &usvg::Tree, scale: f32) -> Result<Image, String> {
    let size = tree
        .size()
        .scale_by(scale)
        .ok_or("SVG: invalid scale")?
        .to_int_size();
    let mut pixmap = tiny_skia::Pixmap::new(size.width(), size.height())
        .ok_or("SVG: image dimensions exceed the rasterizer's limits")?;
    resvg::render(
        tree,
        tiny_skia::Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );
    // tiny-skia is premultiplied; texture encoding takes straight RGBA.
    let rgba = pixmap
        .pixels()
        .iter()
        .flat_map(|pixel| {
            let p = pixel.demultiply();
            [p.red(), p.green(), p.blue(), p.alpha()]
        })
        .collect();
    Ok(Image {
        width: size.width(),
        height: size.height(),
        rgba,
    })
}

pub struct Inspection {
    tree: usvg::Tree,
    pub duplicate_ids: BTreeSet<String>,
    pub unresolved_refs: BTreeSet<String>,
    pub embedded_images: usize,
}

impl Inspection {
    pub fn dimensions(&self) -> (f32, f32) {
        (self.tree.size().width(), self.tree.size().height())
    }

    /// Rasterize the original tree, not a resampled preview.
    pub fn render(&self, long_edge: u32) -> Result<Image, String> {
        let (w, h) = self.dimensions();
        raster(&self.tree, long_edge as f32 / w.max(h))
    }
}

pub fn inspect(bytes: &[u8]) -> Result<Inspection, String> {
    let text = std::str::from_utf8(bytes).map_err(|_| "expected uncompressed UTF-8 SVG")?;
    let doc = roxmltree::Document::parse_with_options(
        text,
        roxmltree::ParsingOptions {
            nodes_limit: 100_000,
            ..Default::default()
        },
    )
    .map_err(|e| format!("SVG: {e}"))?;
    if !doc.root_element().has_tag_name("svg") {
        return Err("expected an SVG document".into());
    }
    let mut ids = BTreeSet::new();
    let mut duplicate_ids = BTreeSet::new();
    let mut refs = BTreeSet::new();
    let mut embedded_images = 0;
    for node in doc.descendants().filter(|n| n.is_element()) {
        if let Some(id) = node.attribute("id")
            && !ids.insert(id)
        {
            duplicate_ids.insert(id.to_owned());
        }
        for attr in node.attributes().filter(|a| a.name() == "href") {
            let href = attr.value().trim();
            if let Some(id) = href.strip_prefix('#') {
                refs.insert(id);
            } else if node.has_tag_name("image") && href.starts_with("data:") {
                embedded_images += 1;
            }
        }
        let css = node
            .children()
            .filter(|n| node.has_tag_name("style") && n.is_text())
            .filter_map(|n| n.text());
        for value in node.attributes().map(|a| a.value()).chain(css) {
            for url in value.split("url(").skip(1) {
                if let Some((target, _)) = url.split_once(')')
                    && let Some(id) = target.trim().trim_matches(['\'', '"']).strip_prefix('#')
                {
                    refs.insert(id);
                }
            }
        }
    }
    let unresolved_refs = refs.difference(&ids).map(|id| (*id).to_owned()).collect();
    // Only the supplied bytes contribute to a preview, not files in the caller's cwd.
    let mut opts = options();
    opts.image_href_resolver.resolve_string = Box::new(|_, _| None);
    let tree = usvg::Tree::from_xmltree(&doc, &opts).map_err(|e| format!("SVG: {e}"))?;
    Ok(Inspection {
        tree,
        duplicate_ids,
        unresolved_refs,
        embedded_images,
    })
}

#[test]
fn svg_source_and_cook_agree() {
    let bytes = br##"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" viewBox="0 0 4 8">
      <defs><g id="a"/><g id="a"/><use href="#a"/><use xlink:href="#missing"/>
      <image href="data:image/png;base64,AAAA"/><image href="other.png"/>
      <path style="fill:url( '#paint' );stroke:url(#a)"/></defs>
      <rect width="4" height="8" fill="currentColor" opacity="0.5"/>
    </svg>"##;
    let svg = inspect(bytes).unwrap();
    assert_eq!(svg.duplicate_ids, BTreeSet::from(["a".into()]));
    assert_eq!(
        svg.unresolved_refs,
        BTreeSet::from(["missing".into(), "paint".into()])
    );
    assert_eq!(svg.embedded_images, 1);
    let native = svg.render(8).unwrap();
    assert_eq!(native, super::decode(bytes).unwrap());
    assert_eq!(&native.rgba[..3], &[255; 3]);
    let scaled = svg.render(32).unwrap();
    assert_eq!((scaled.width, scaled.height), (16, 32));
}
