//! The `heading` dimension: the screen heading and the title wordmark.

use super::look::Look;
use super::recipe::*;

pub(super) fn heading(look: &Look, set: &mut impl FnMut(&str, String)) {
    // On light themes, full-screen headings, wordmarks and notes sit over key
    // art framed by dark stage/scrim veils — use stage-safe light ink with bold
    // dark strokes so titles pop cleanly instead of sinking into dark art.
    if !look.dark {
        set(
            "Screen.note",
            "text-xs font-semibold text-stage-muted text-shadow-lift text-shadow-stage".into(),
        );
    }
    match look.heading {
        HeadingKind::Slant => {
            set(
                "Screen.heading",
                "font-display italic font-bold text-display-lg leading-tight tracking-display-lg text-fg text-shadow-soft text-shadow-stage".into(),
            );
            set(
                "Title.wordmark",
                "font-display italic font-black text-display-3xl leading-tight tracking-display-3xl text-fg bg-linear-to-b from-fg via-gold-hi to-gold bg-clip-text text-shadow-soft text-shadow-stage".into(),
            );
        }
        HeadingKind::Drop => {
            if !look.dark {
                set(
                    "Screen.heading",
                    "font-display font-black text-display-lg leading-tight text-stage-fg text-stroke-3 text-stroke-stage text-shadow-soft text-shadow-stage".into(),
                );
                set(
                    "Title.wordmark",
                    "font-display font-black text-display-3xl leading-tight text-stage-fg text-stroke-4 text-stroke-stage text-shadow-soft text-shadow-stage".into(),
                );
            } else {
                set(
                    "Screen.heading",
                    "font-display font-black text-display-lg leading-tight text-fg text-shadow-soft".into(),
                );
                set(
                    "Title.wordmark",
                    "font-display font-black text-display-3xl leading-tight text-fg text-stroke-4 text-stroke-stage text-shadow-soft".into(),
                );
            }
        }
        HeadingKind::Engraved => {
            set(
                "Screen.heading",
                "font-display font-bold text-display-lg leading-tight uppercase tracking-wide text-gold bg-linear-to-b from-gold-hi via-gold to-gold bg-clip-text text-shadow-soft text-shadow-stage".into(),
            );
            set(
                "Title.wordmark",
                "font-display font-bold text-display-3xl leading-tight uppercase tracking-wide text-gold bg-linear-to-b from-gold-hi via-gold to-bronze bg-clip-text text-shadow-soft text-shadow-stage".into(),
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
            if !look.dark {
                set(
                    "Screen.heading",
                    "font-display font-bold text-display-lg leading-tight uppercase text-stage-fg text-stroke-2 text-stroke-stage text-shadow-lift text-shadow-stage".into(),
                );
                set(
                    "Title.wordmark",
                    "font-display font-bold text-display-3xl leading-tight uppercase text-stage-fg text-stroke-2 text-stroke-stage text-shadow-lift text-shadow-stage".into(),
                );
            } else {
                set(
                    "Screen.heading",
                    "font-display font-bold text-display-lg leading-tight uppercase tracking-label text-fg text-shadow-lift text-shadow-stage".into(),
                );
                set(
                    "Title.wordmark",
                    "font-display font-bold text-display-3xl leading-tight uppercase tracking-label text-fg text-stroke-2 text-stroke-stage text-shadow-lift text-shadow-stage".into(),
                );
            }
        }
        HeadingKind::Default => {}
    }
}
