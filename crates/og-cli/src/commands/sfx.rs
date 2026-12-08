//! `og export sfx`: render a procedural sound preset as a WAV.

use og_cook::cook::sfx::{PRESETS, RATE, Variation, render};
use std::path::Path;
use std::process::ExitCode;

const USAGE: &str = "usage: og export sfx <preset> -o <file.wav> [--seed N] [--pitch P] [--length L] [--volume V] [--json]";

fn wav(samples: &[i16]) -> Vec<u8> {
    let data = (samples.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + data as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&RATE.to_le_bytes());
    out.extend_from_slice(&(RATE * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data.to_le_bytes());
    for s in samples {
        out.extend_from_slice(&s.to_le_bytes());
    }
    out
}

fn write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    std::fs::write(path, bytes).map_err(|e| format!("{}: {e}", path.display()))
}

fn go(args: &[&str]) -> Result<(), String> {
    match args {
        [] => Err(USAGE.into()),
        [name, rest @ ..] => {
            if !PRESETS.iter().any(|p| p.0 == *name) {
                return Err(format!(
                    "no preset '{name}'; use og api list --kind sfx. {USAGE}"
                ));
            }
            let mut v = Variation::default();
            let mut out = None;
            let mut i = 0;
            while i < rest.len() {
                if rest[i] == "--json" {
                    i += 1;
                    continue;
                }
                let value = rest
                    .get(i + 1)
                    .ok_or(format!("{} needs a value. {USAGE}", rest[i]))?;
                let num = || {
                    let number = value
                        .parse::<f64>()
                        .map_err(|_| format!("{} takes a finite number", rest[i]))?;
                    if !number.is_finite() {
                        return Err(format!("{} takes a finite number", rest[i]));
                    }
                    Ok(number)
                };
                match rest[i] {
                    "--seed" => {
                        v.seed = value
                            .parse::<u32>()
                            .map_err(|_| "--seed takes a u32".to_string())?
                    }
                    "--pitch" => v.pitch = num()?,
                    "--length" => v.length = num()?,
                    "--volume" => v.volume = num()?,
                    "--out" => out = Some(value.to_string()),
                    other => return Err(format!("unknown option `{other}`. {USAGE}")),
                }
                i += 2;
            }
            let out = out.ok_or(format!("--out is required. {USAGE}"))?;
            if v.volume < 0.0 {
                return Err("--volume must be nonnegative".into());
            }
            let path = Path::new(&out);
            if out.ends_with(".wav") {
                write(path, &wav(&render(name, v).expect("a listed preset")))?;
            } else {
                return Err(format!(
                    "--out must name a .wav; author `file.sfx(...)` TypeScript declarations directly via `og apply`. {USAGE}"
                ));
            }
            println!(
                "{}",
                serde_json::json!({"preset":name,"path":out,"sampleRate":RATE,"bytes":std::fs::metadata(path).map_err(|e|e.to_string())?.len()})
            );
            Ok(())
        }
    }
}

pub fn run(args: &[&str]) -> ExitCode {
    match go(args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("og export sfx: {e}");
            ExitCode::from(2)
        }
    }
}
