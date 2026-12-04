//! The `pattern` dimension: the screen backdrop, glow and texture.

use super::look::Look;
use super::recipe::*;

pub(super) fn pattern(look: &Look, set: &mut impl FnMut(&str, String)) {
    match look.pattern {
        PatternKind::SpeedLines => {
            set(
                "Screen.backdrop",
                "bg-bg bg-linear-to-br from-accent/22 via-bg to-layer-3".into(),
            );
            set(
                "Screen.glow",
                "bg-radial from-accent/26 via-accent/8 to-transparent to-85% animate-[breathe_9000ms]".into(),
            );
            set("Screen.texture", "surface-grain".into());
        }
        PatternKind::Stripes => {
            set(
                "Screen.backdrop",
                "bg-bg bg-linear-to-b from-accent/18 via-bg to-gold/18".into(),
            );
            set(
                "Screen.glow",
                "bg-radial from-accent/24 via-gold/10 to-transparent to-85% animate-[breathe_9000ms]".into(),
            );
            set("Screen.texture", "surface-halftone".into());
        }
        PatternKind::Sunburst => {
            set(
                "Screen.backdrop",
                "bg-bg bg-linear-to-br from-gold/22 via-bg to-accent/20".into(),
            );
            set(
                "Screen.glow",
                "bg-radial from-gold/26 via-accent/10 to-transparent to-85% animate-[breathe_9000ms]".into(),
            );
            set("Screen.texture", "surface-halftone".into());
        }
        PatternKind::Grain => {
            set(
                "Screen.backdrop",
                "bg-bg bg-linear-to-b from-layer-2 via-bg to-bg-subtle".into(),
            );
            set(
                "Screen.glow",
                "bg-radial from-gold/22 via-gold/6 to-transparent to-80% animate-[breathe_9000ms]"
                    .into(),
            );
            set("Screen.texture", "surface-grain".into());
        }
        PatternKind::Grid => {
            set(
                "Screen.backdrop",
                "bg-bg bg-linear-to-b from-accent/18 via-bg to-layer-2".into(),
            );
            set(
                "Screen.glow",
                "bg-radial from-accent/28 via-info/10 to-transparent to-85% animate-[breathe_9000ms]".into(),
            );
            set("Screen.texture", "surface-scanlines".into());
        }
        PatternKind::Scanlines if look.is_pixel => {
            // Pure stepped pixel stage: flat deep slate backdrop + CRT scanlines,
            // zero smooth linear/radial gradients or muddy brown banding.
            set("Screen.backdrop", "bg-stage-surface".into());
            set("Screen.glow", "hidden".into());
            set("Screen.texture", "surface-scanlines".into());
            // No smooth motes or swells on a stepped stage either.
            set("Screen.ambience", "emitter-none".into());
            set("Screen.art", String::new());
            set("Screen.mood.neutral", "bg-transparent".into());
            set("Screen.mood.victory", "bg-gold/10".into());
            set("Screen.mood.defeat", "bg-danger/14".into());
            set("Screen.mood.accent", "bg-accent/10".into());
        }
        PatternKind::Scanlines => {
            set(
                "Screen.backdrop",
                "bg-bg bg-linear-to-b from-layer-2 via-bg to-bg-subtle".into(),
            );
            set(
                "Screen.glow",
                "bg-radial from-gold/22 via-accent/8 to-transparent to-80% animate-[breathe_9000ms]".into(),
            );
            set("Screen.texture", "surface-scanlines".into());
        }
        PatternKind::None => {}
    }
}
