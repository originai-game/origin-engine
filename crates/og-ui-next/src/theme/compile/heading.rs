//! The `heading` dimension: the screen heading and the title wordmark.

use super::look::Look;
use super::recipe::*;

pub(super) fn heading(look: &Look, set: &mut impl FnMut(&str, String)) {
    match look.heading {
        HeadingKind::Slant => {
            set(
                "Screen.heading",
                "font-display italic font-bold text-display-lg leading-tight tracking-display-lg text-fg text-shadow-soft text-shadow-bg".into(),
            );
            set(
                "Title.wordmark",
                "font-display italic font-black text-display-3xl leading-tight tracking-display-3xl text-fg bg-linear-to-b from-fg via-gold-hi to-gold bg-clip-text text-shadow-soft text-shadow-gold".into(),
            );
        }
        HeadingKind::Drop => {
            set(
                "Screen.heading",
                "font-display font-black text-display-lg leading-tight text-fg text-shadow-soft"
                    .into(),
            );
            set(
                "Title.wordmark",
                "font-display font-black text-display-3xl leading-tight text-fg text-stroke-4 text-stroke-bg text-shadow-soft"
                    .into(),
            );
        }
        HeadingKind::Engraved => {
            set(
                "Screen.heading",
                "font-display font-bold text-display-lg leading-tight uppercase tracking-wide text-gold bg-linear-to-b from-gold-hi via-gold to-gold bg-clip-text text-shadow-soft text-shadow-bg".into(),
            );
            set(
                "Title.wordmark",
                "font-display font-bold text-display-3xl leading-tight uppercase tracking-wide text-gold bg-linear-to-b from-gold-hi via-gold to-gold bg-clip-text text-shadow-soft text-shadow-bg".into(),
            );
        }
        HeadingKind::Glow => {
            set(
                "Screen.heading",
                "font-display font-black text-display-lg leading-tight uppercase tracking-label text-fg bg-linear-to-b from-fg via-accent-ink to-accent bg-clip-text text-shadow-glow".into(),
            );
            set(
                "Title.wordmark",
                "font-display font-black text-display-3xl leading-tight uppercase tracking-label text-fg bg-linear-to-b from-fg via-accent-ink to-accent bg-clip-text text-shadow-glow".into(),
            );
            set(
                "Screen.note",
                "text-xs uppercase tracking-label text-fg-muted".into(),
            );
        }
        HeadingKind::Outline => {
            set(
                "Screen.heading",
                "font-display font-bold text-display-lg leading-tight uppercase text-fg text-shadow-lift".into(),
            );
            set(
                "Title.wordmark",
                "font-display font-bold text-display-3xl leading-tight uppercase text-fg text-stroke-2 text-stroke-bg text-shadow-lift".into(),
            );
        }
        HeadingKind::Default => {}
    }
}
