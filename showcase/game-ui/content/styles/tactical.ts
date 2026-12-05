import { file } from '@origingame/engine/author';
// Tactical: modern telemetry glass (Valorant, Apex Legends, Halo, Arknights:
// Endfield). Smoked low-tint steel glass with crisp 45° micro-chamfers
// (`corner-cut4`), GPU corner brackets (`surface-brackets`) and telemetry
// ticks (`surface-ticks`) on HUD strips, a signal-orange primary, an ice-cyan
// telemetry accent, condensed technical capitals with tabular figures and
// snappy motion, on smoked gunmetal glass. Effects and celebrations use the
// engine's neutral defaults.
export default file.theme({
  "about": "Tactical telemetry glass: smoked steel glass with 45° micro-chamfers, GPU corner brackets and telemetry ticks, a signal-orange primary and ice-cyan telemetry accent, condensed technical capitals and snappy motion.",
  "color": { "source": "#ff6422", "accent": "#38e8ff", "neutral": "#1b222c", "danger": "#ff4757", "variant": "fidelity", "tone": "dark", "neutralChroma": 0.068 },
  "shape": "cut4", "type": "condensed-tech", "motion": "snappy", "effects": "dust", "sound": "mechanical", "icons": "plate", "density": "comfortable",
  "layout": "compact",
  "pack": {
    "variants": {
      "Surface.window": "corner-cut rounded-panel bg-linear-to-b from-glass-hi to-glass-lo surface-brushed surface-brackets text-fg shadow-panel border-hairline border-edge",
      "Surface.band": "bg-layer-3 surface-brushed surface-ticks border-b border-outline",
      "Surface.plate": "corner-cut rounded-card bg-layer-2 surface-brushed text-fg shadow-plate",
      "Surface.face": "corner-cut rounded-button bg-linear-to-b from-raised-hi to-raised-lo surface-brushed text-fg shadow-raise",
      "Surface.slot": "corner-cut rounded-card bg-tile text-fg shadow-edge border-regular @Surface.rim",
      "Surface.mark": "bg-accent shadow-edge",
      "Surface.track": "bg-track shadow-sunk",
      "Surface.fill": "bg-linear-to-b from-accent-hi to-accent-lo",
      "Celebrate.title": "font-display text-display-3xl phone:text-display-xl font-bold uppercase tracking-label leading-flat text-fg text-shadow-tag animate-[fade-out_100ms_1300ms]",
      "Celebrate.value": "font-display text-display-4xl phone:text-display-3xl font-bold leading-flat tabular-nums text-accent-hi text-shadow-tag animate-[fade-out_100ms_1300ms]"
    },
    "theme": {
      "shadow": {
        "panel": "0 0 0 1px #04060a, 0 20px 44px -14px rgb(0 0 0 / 0.75)",
        "plate": "0 0 0 1px #04060a",
        "raise": "inset 0 1px 0 0 rgb(255 255 255 / 0.14), 0 0 0 1px #04060a",
        "raise-hover": "inset 0 1px 0 0 rgb(255 255 255 / 0.24), 0 0 0 1px #04060a",
        "held": "inset 0 2px 4px 0 rgb(0 0 0 / 0.6), 0 0 0 1px #04060a",
        "key": "0 0 0 1px #04060a"
      },
      "colors": {
        "bg": "#080a0d",
        "bg-subtle": "#0d1014",
        "surface": "#12161c",
        "surface-raised": "#1a1f27",
        "layer-1": "#12161c",
        "layer-2": "#171b22",
        "layer-3": "#1d222a",
        "layer-4": "#252b34",
        "glass-hi": "#1a1f27c4",
        "glass-lo": "#0d1015b8",
        "plate-hi": "#1c2129c2",
        "plate-lo": "#0e1116b3",
        "fg": "#eef1f4",
        "fg-muted": "#c2cad4",
        "fg-subtle": "#bcc5cf",
        "fill": "#222933",
        "border": "#2d343e",
        "border-muted": "#21262e",
        "border-strong": "#47505c",
        "rim-strong": "#6b7480",
        "raised-hi": "#232932",
        "raised-lo": "#1a1f27",
        "raised-hover-hi": "#2c333d",
        "raised-hover-lo": "#222831",
        "raised-pressed": "#14181e",
        "tile": "#12161c",
        "tile-pressed": "#0c0f13",
        "track": "#20252d",
        "well": "#07090cdb",
        "accent": "#3ae6ff",
        "accent-fg": "#021a20",
        "accent-ink": "#5eecff",
        "accent-surface": "#166e7d30",
        "accent-hi": "#ff6a28",
        "accent-lo": "#e8581a",
        "accent-fill-fg": "#0d0804",
        "focus": "#ff8a4d",
        "danger": "#ffa1a9",
        "danger-hi": "#cf2232",
        "danger-lo": "#a31825",
        "danger-fill-fg": "#ffffff",
        "gold": "#ffc94a",
        "gold-fg": "#1c1200",
        "hud-accent": "#ff7a33",
        "hud-accent-fg": "#0a0602",
        "hud-accent-hi": "#ffd0b8",
        "hud-accent-ink": "#ff8a4d"
      }
    }
  }
});
