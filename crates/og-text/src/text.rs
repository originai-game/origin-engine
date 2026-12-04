//! What the layout reads beside Parley: the characters no face need
//! draw, and the ICU dictionaries complex scripts break words with.

use std::sync::atomic::{AtomicU64, Ordering};

/// Characters no face need draw: joiners and variation selectors.
pub fn invisible(c: char) -> bool {
    matches!(c as u32, 0x200c..=0x200d | 0x2060 | 0xfe00..=0xfe0f | 0xe0100..=0xe01ef)
}

/// How many dictionaries [`add_segmentation`] has installed: part of every
/// [`crate::fonts::Fonts::revision`], so text laid out before one is laid
/// out again with it.
static SEGMENTATION: AtomicU64 = AtomicU64::new(0);

/// Installs ICU dictionary `attribute` (`cjdict`, `thaidict`, `laodict`,
/// `khmerdict` or `burmesedict`) from the bytes a font pack ships
/// (`og_i18n::segmenter`), and has Parley cut words and lines with the
/// installed dictionaries from then on: every collection's revision moves,
/// so text laid out before is laid out again.
pub fn add_segmentation(attribute: &str, bytes: &[u8]) -> Result<(), String> {
    static SEGMENTERS: parley_engine::segmenters::Segmenters =
        parley_engine::segmenters::Segmenters {
            word: og_i18n::segmenter::word,
            line: og_i18n::segmenter::line,
            has_word_dictionary: og_i18n::segmenter::has_word_dictionary,
        };
    if og_i18n::segmenter::installed(attribute) {
        return Ok(());
    }
    og_i18n::segmenter::install(attribute, bytes)?;
    parley_engine::segmenters::set(&SEGMENTERS);
    SEGMENTATION.fetch_add(1, Ordering::Relaxed);
    Ok(())
}

/// How many dictionaries [`add_segmentation`] has installed.
pub(crate) fn segmentation_revision() -> u64 {
    SEGMENTATION.load(Ordering::Relaxed)
}
