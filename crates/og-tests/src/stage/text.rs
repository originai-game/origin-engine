//! The test font the scenes lay text out with.

use og_render::TextGlyph;
use og_render::{RenderScene, Text};
use og_text::fonts::Collection;
use og_text::layout::{Style, Text as Layout};
use og_text::strike::Strikes;
use std::cell::RefCell;

/// The faces every text scene draws, as the default pack orders them:
/// Instrument Sans for Latin, then Noto Sans SC (templates/fonts) for Han.
const FAMILY: &str = r#""Instrument Sans", "Noto Sans SC""#;

#[cfg(not(target_arch = "wasm32"))]
fn faces() -> Result<[Vec<u8>; 2], String> {
    let read = |rel: &str| {
        let path = format!("{}/../../templates/{rel}", env!("CARGO_MANIFEST_DIR"));
        std::fs::read(&path)
            .map_err(|e| format!("{path}: {e} (bun scripts/assets.ts ensure templates)"))
    };
    Ok([
        read("styles/shared/InstrumentSans-Regular.ttf")?,
        read("fonts/chinese-simplified/assets/fonts/chinese-simplified/NotoSansSC-Regular.ttf")?,
    ])
}

#[cfg(target_arch = "wasm32")]
fn faces() -> Result<[Vec<u8>; 2], String> {
    Ok([
        include_bytes!("../../../../templates/styles/shared/InstrumentSans-Regular.ttf").to_vec(),
        include_bytes!(
            "../../../../templates/fonts/chinese-simplified/assets/fonts/chinese-simplified/NotoSansSC-Regular.ttf"
        ).to_vec(),
    ])
}

struct Layouts {
    fonts: Collection,
    strikes: Strikes,
    layout: Layout,
}

thread_local! {
    static LAYOUTS: RefCell<Option<Layouts>> = const { RefCell::new(None) };
}

/// The test font of a scene: its texts are laid out once and their glyphs
/// put into the scene's glyph atlas.
#[derive(Clone)]
pub struct TestFont {
    atlas: og_render::glyphs::SharedAtlas,
}

impl TestFont {
    /// White text of em size 1 at the origin, lines broken at `\n`.
    pub fn text(&self, s: &str) -> Text {
        let mut glyphs = Vec::new();
        self.laid(s, &mut glyphs);
        Text {
            glyphs,
            size: 1.0,
            color: [1.0; 4],
            ..Default::default()
        }
    }

    /// Lays `s` out in the test faces at the field em size and puts its
    /// glyphs into the scene's glyph atlas.
    fn laid(&self, s: &str, out: &mut Vec<TextGlyph>) {
        LAYOUTS.with(|l| {
            let mut l = l.borrow_mut();
            let l = l.as_mut().expect("loaded by load_font");
            let style = Style {
                family: FAMILY,
                size: og_render::glyphs::FIELD_EM_PX,
                wrap: false,
                align: og_text::layout::Alignment::Start,
                ..Default::default()
            };
            let mut atlas = self.atlas.lock().unwrap();
            for _ in 0..8 {
                if og_text::strike::text_glyphs(
                    &mut l.strikes,
                    &mut l.fonts,
                    &mut atlas,
                    &mut l.layout,
                    s,
                    &style,
                    0.0,
                    [1.0; 3],
                    out,
                ) {
                    return;
                }
            }
            panic!("the glyph atlas never made room for {s:?}");
        });
    }
}

/// The test font for `scene`'s glyph atlas.
pub fn load_font(scene: &mut RenderScene) -> Result<TestFont, String> {
    LAYOUTS.with(|l| -> Result<(), String> {
        let mut l = l.borrow_mut();
        if l.is_none() {
            let mut fonts = Collection::new();
            for face in faces()? {
                fonts.add(std::sync::Arc::new(face))?;
            }
            *l = Some(Layouts {
                fonts,
                strikes: Strikes::new(),
                layout: Layout::new(),
            });
        }
        Ok(())
    })?;
    Ok(TestFont {
        atlas: scene.ui.glyphs.clone(),
    })
}
