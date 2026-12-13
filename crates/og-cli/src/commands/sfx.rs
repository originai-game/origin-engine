//! `og export sfx`: render a procedural sound preset as a WAV.

use crate::action::subprocess::stamp_ok;
use crate::action::{Action, ActionOutput, PositionalArg, ProjectCtx, Scope};
use crate::output_error::OgCliError;
use og_audio::synth::{RATE, Variation, preset_layers, render_layers};
use og_core::reflect::source::schemars::{self, JsonSchema};
use serde::Deserialize;
use serde_json::Value;
use std::path::Path;

const USAGE: &str = "usage: og export sfx <preset> -o <file.wav> [--seed N] [--pitch P] [--length L] [--volume V] [--json]";

#[derive(Clone, Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ExportSfxReq {
    /// Procedural sound preset name (see `og api list --kind sfx`).
    pub preset: String,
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

pub struct ExportSfxAction;

impl Action for ExportSfxAction {
    type Req = ExportSfxReq;
    type Resp = Value;

    const NAME: &'static str = "export.sfx";
    const CLI_PATH: &'static str = "export sfx";
    const SUMMARY: &'static str = "Synthesize a procedural sound to WAV";
    const SCOPE: Scope = Scope::Author;
    const POSITIONALS: &'static [PositionalArg] = &[PositionalArg {
        field: "preset",
        required: true,
        variadic: false,
    }];

    fn run(&self, ctx: &ProjectCtx, req: ExportSfxReq) -> Result<ActionOutput<Value>, OgCliError> {
        let invalid = |msg: String| OgCliError::new("CLI_INVALID_ARGS", msg);
        let layers = preset_layers(&req.preset).ok_or_else(|| {
            invalid(format!(
                "no preset '{}'; use og api list --kind sfx. {USAGE}",
                req.preset
            ))
        })?;
        let mut v = Variation::default();
        if let Some(seed) = req.seed {
            v.seed = seed;
        }
        if let Some(pitch) = req.pitch {
            if !pitch.is_finite() {
                return Err(invalid("--pitch takes a finite number".into()));
            }
            v.pitch = pitch;
        }
        if let Some(length) = req.length {
            if !length.is_finite() {
                return Err(invalid("--length takes a finite number".into()));
            }
            v.length = length;
        }
        if let Some(volume) = req.volume {
            if !volume.is_finite() || volume < 0.0 {
                return Err(invalid(
                    "--volume must be a finite nonnegative number".into(),
                ));
            }
            v.volume = volume;
        }
        let path = ctx.resolve_caller_path(&req.out);
        if !req.out.ends_with(".wav") {
            return Err(invalid(format!(
                "--out must name a .wav; author `file.sfx(...)` TypeScript declarations directly via `og apply`. {USAGE}"
            )));
        }
        let wav = og_audio::sink::wav_i16(render_layers(&layers, v).into_iter(), 1, RATE);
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
