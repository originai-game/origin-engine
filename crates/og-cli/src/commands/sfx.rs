//! `og export sfx`: audition file.sfx layers or a named preset as a WAV.

use crate::action::subprocess::stamp_ok;
use crate::action::{Action, ActionOutput, PositionalArg, ProjectCtx, Scope};
use crate::output_error::OgCliError;
use og_audio::synth::RATE;
use og_cook::cook::audio::preview_sfx;
use og_cook::cook::source_schemas::procedural::{SfxInput, SynthLayer};
use og_core::reflect::source::schemars::{self, JsonSchema};
use serde::Deserialize;
use serde_json::Value;
use std::path::Path;

const USAGE: &str = "usage: og export sfx [preset] [--layers '{\"wave\":\"sine\",\"freq\":440}'] --out <file.wav> [--seed N] [--pitch P] [--length L] [--volume V] [--json]";

#[derive(Clone, Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ExportSfxReq {
    /// Optional preset before the authored layers (see `og api list --kind sfx`).
    pub preset: Option<String>,
    /// Repeat --layers with one file.sfx JSON object per layer, or pass a layers array via --input. Samples use inline PCM only.
    #[schemars(with = "Option<Vec<SynthLayer>>")]
    pub layers: Option<Vec<Value>>,
    /// Output `.wav` file path.
    pub out: String,
    /// Deterministic RNG seed.
    #[serde(default)]
    pub seed: Option<u32>,
    /// Pitch multiplier.
    #[serde(default)]
    pub pitch: Option<f64>,
    /// Length multiplier.
    #[serde(default)]
    pub length: Option<f64>,
    /// Output volume multiplier (nonnegative).
    #[serde(default)]
    pub volume: Option<f64>,
}

impl ExportSfxReq {
    fn preview(&self) -> Result<Vec<i16>, String> {
        let input = SfxInput::schema()
            .decode(serde_json::json!({
                "preset": self.preset,
                "layers": self.layers,
                "seed": self.seed,
                "pitch": self.pitch,
                "length": self.length,
                "volume": self.volume,
            }))
            .map_err(|e| e.to_string())?;
        preview_sfx(input)
    }
}

pub struct ExportSfxAction;

impl Action for ExportSfxAction {
    type Req = ExportSfxReq;
    type Resp = Value;

    const NAME: &'static str = "export.sfx";
    const CLI_PATH: &'static str = "export sfx";
    const SUMMARY: &'static str = "Preview file.sfx layers or a preset as WAV";
    const SCOPE: Scope = Scope::Author;
    const POSITIONALS: &'static [PositionalArg] = &[PositionalArg {
        field: "preset",
        required: false,
        variadic: false,
    }];

    fn run(&self, ctx: &ProjectCtx, req: ExportSfxReq) -> Result<ActionOutput<Value>, OgCliError> {
        let invalid = |msg: String| OgCliError::new("CLI_INVALID_ARGS", msg);
        let path = ctx.resolve_caller_path(&req.out);
        if !req.out.ends_with(".wav") {
            return Err(invalid(format!(
                "--out must name a .wav; author `file.sfx(...)` TypeScript declarations directly via `og apply`. {USAGE}"
            )));
        }
        let samples = req
            .preview()
            .map_err(|e| invalid(format!("{e}. {USAGE}")))?;
        let wav = og_audio::sink::wav_i16(samples.into_iter(), 1, RATE);
        write(&path, &wav).map_err(|e| OgCliError::new("CLI_IO_ERROR", e))?;
        let bytes = wav.len();
        let payload = serde_json::json!({
            "preset": req.preset,
            "path": path.display().to_string(),
            "sampleRate": RATE,
            "bytes": bytes,
        });
        let human = payload.to_string();
        Ok(ActionOutput::new(stamp_ok(payload, true)).with_human(human))
    }
}

fn write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    std::fs::write(path, bytes).map_err(|e| format!("{}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use og_audio::synth::{
        L, Layer, PRESETS, Variation, WHITE_NOISE_FREQ, Wave, preset_layers, render_layers,
    };
    use serde_json::json;

    #[test]
    fn preview_preserves_named_sounds_and_accepts_layers_alone() {
        for &(name, _) in PRESETS {
            let req: ExportSfxReq = serde_json::from_value(json!({
                "preset": name, "seed": 42, "out": "preview.wav"
            }))
            .unwrap();
            let variation = Variation {
                seed: 42,
                ..Variation::default()
            };
            assert_eq!(
                req.preview().unwrap(),
                render_layers(&preset_layers(name).unwrap(), variation)
            );
        }
        let mut req: ExportSfxReq = serde_json::from_value(json!({
            "layers": [{"wave":"noise", "lowpass":800}], "out":"preview.wav"
        }))
        .unwrap();
        let noise = Layer {
            wave: Wave::Noise,
            freq: WHITE_NOISE_FREQ,
            lowpass: 800.0,
            ..L
        };
        assert_eq!(
            req.preview().unwrap(),
            render_layers(&[noise], Variation::default())
        );
        req.layers = Some(vec![json!({"delay": -1})]);
        assert!(req.preview().is_err());
        req.layers = Some(vec![]);
        assert!(req.preview().is_err());
    }
}
