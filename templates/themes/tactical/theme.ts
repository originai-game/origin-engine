import { file } from '@origingame/engine/author';
// Tactical: modern telemetry glass (Valorant, Apex Legends, Halo, Arknights:
// Endfield). Smoked low-tint steel glass with crisp 45° micro-chamfers
// (`corner-cut4`), GPU corner brackets (`surface-brackets`) and telemetry
// ticks (`surface-ticks`) on HUD strips, a signal-orange primary, an ice-cyan
// telemetry accent, condensed technical capitals with tabular figures and
// snappy motion. Dark: smoked gunmetal glass; light: matte titanium-white
// glass with deep signal orange and teal telemetry ink. Effects and
// celebrations use the engine's neutral defaults.
export default file.theme({
  "about": "Tactical telemetry glass: smoked steel glass with 45° micro-chamfers, GPU corner brackets and telemetry ticks, a signal-orange primary and ice-cyan telemetry accent, condensed technical capitals and snappy motion; matte titanium-white glass in light mode.",
  "color": { "source": "#ff6422", "accent": "#38e8ff", "neutral": "#1b222c", "danger": "#ff4757", "variant": "fidelity", "scheme": "dark" },
  "material": "glass", "shape": "cut4", "type": "condensed-tech", "motion": "snappy", "ornament": { "panel": "brackets", "plate": "brackets", "slot": "brackets" }, "effects": "dust", "sound": "mechanical", "icons": "plate", "density": "comfortable",
  "frame": "edge", "selection": "bar", "pattern": "grid", "heading": "outline", "layout": "compact",
  "pack": {
    "variants": {
      "Celebrate.title": "scheme-dark font-display text-display-3xl phone:text-display-xl font-bold uppercase tracking-label leading-flat text-fg text-shadow-tag animate-[fade-out_100ms_1300ms]",
      "Celebrate.value": "scheme-dark font-display text-display-4xl phone:text-display-3xl font-bold leading-flat tabular-nums text-accent-hi text-shadow-tag animate-[fade-out_100ms_1300ms]"
    },
    "theme": {
      "colors": {
        "bg": { "light": "#e3e7ed", "dark": "#080a0d" },
        "bg-subtle": { "light": "#d8dde5", "dark": "#0d1014" },
        "surface": { "light": "#edf0f4", "dark": "#12161c" },
        "surface-raised": { "light": "#f8f9fb", "dark": "#1a1f27" },
        "layer-1": { "light": "#edf0f4", "dark": "#12161c" },
        "layer-2": { "light": "#e5e9ef", "dark": "#171b22" },
        "layer-3": { "light": "#dae0e7", "dark": "#1d222a" },
        "layer-4": { "light": "#ced5de", "dark": "#252b34" },
        "glass-hi": { "light": "#f6f8fbe0", "dark": "#1a1f27c4" },
        "glass-lo": { "light": "#e7ebf1d8", "dark": "#0d1015b8" },
        "plate-hi": { "light": "#f8f9fbe6", "dark": "#1c2129c2" },
        "plate-lo": { "light": "#e8ecf1dc", "dark": "#0e1116b3" },
        "fg": { "light": "#11161e", "dark": "#eef1f4" },
        "fg-muted": { "light": "#313946", "dark": "#adb5bf" },
        "fg-subtle": { "light": "#48515e", "dark": "#88919c" },
        "border": { "light": "#c3cad4", "dark": "#2d343e" },
        "border-muted": { "light": "#d5dae2", "dark": "#21262e" },
        "border-strong": { "light": "#98a2b0", "dark": "#47505c" },
        "rim-strong": { "light": "#5f6875", "dark": "#6b7480" },
        "raised-hi": { "light": "#ffffff", "dark": "#232932" },
        "raised-lo": { "light": "#eef1f5", "dark": "#1a1f27" },
        "raised-hover-hi": { "light": "#ffffff", "dark": "#2c333d" },
        "raised-hover-lo": { "light": "#f4f6f9", "dark": "#222831" },
        "raised-pressed": { "light": "#dce1e8", "dark": "#14181e" },
        "tile": { "light": "#e4e8ee", "dark": "#12161c" },
        "tile-pressed": { "light": "#d7dce4", "dark": "#0c0f13" },
        "track": { "light": "#cdd3dc", "dark": "#20252d" },
        "well": { "light": "#e1e5ebf5", "dark": "#07090cdb" },
        "accent": { "light": "#006480", "dark": "#3ae6ff" },
        "accent-fg": { "light": "#ffffff", "dark": "#021a20" },
        "accent-ink": { "light": "#006480", "dark": "#5eecff" },
        "accent-surface": { "light": "#0064801f", "dark": "#3ae6ff24" },
        "accent-hi": { "light": "#c24000", "dark": "#ff6a28" },
        "accent-lo": { "light": "#a33500", "dark": "#d9480b" },
        "accent-fill-fg": { "light": "#ffffff", "dark": "#0d0804" },
        "focus": { "light": "#bd3900", "dark": "#ff8a4d" },
        "danger": { "light": "#ad1420", "dark": "#ff7380" },
        "danger-hi": { "light": "#c81e2c", "dark": "#e5323f" },
        "danger-lo": { "light": "#a3151f", "dark": "#b81f2c" },
        "danger-fill-fg": { "light": "#ffffff", "dark": "#ffffff" },
        "gold": { "light": "#694300", "dark": "#ffc94a" },
        "gold-fg": { "light": "#ffffff", "dark": "#1c1200" },
        "hud-accent": { "light": "#ff6a28", "dark": "#ff6a28" },
        "hud-accent-hi": { "light": "#ffd0b8", "dark": "#ffd0b8" },
        "hud-accent-ink": { "light": "#a33500", "dark": "#ff8a4d" }
      }
    }
  }
});
