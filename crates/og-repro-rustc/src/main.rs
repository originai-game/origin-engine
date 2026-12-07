//! `og-repro-rustc <rustc> <args…>`: release-wasm.sh's release-only wrapper.
//! Normalizes wasm crate identities and paths; host compilations pass through.

use std::ffi::OsString;
use std::process::Command;

fn main() {
    let mut args: Vec<OsString> = std::env::args_os().skip(1).collect();
    // Cargo uses response files for long Windows invocations. Read them before
    // rewriting metadata, then emit one response file for the remapped command.
    #[cfg(windows)]
    {
        let mut expanded = Vec::new();
        for arg in args {
            if let Some(file) = arg.to_str().and_then(|a| a.strip_prefix('@')) {
                let contents = std::fs::read_to_string(file).unwrap_or_else(|e| {
                    eprintln!("og-repro-rustc: cannot read {file}: {e}");
                    std::process::exit(1);
                });
                expanded.extend(contents.lines().map(OsString::from));
            } else {
                expanded.push(arg);
            }
        }
        args = expanded;
    }
    if let Some(remaps) = std::env::var_os("OG_WASM_REPRODUCIBLE") {
        if args.len() == 2 && args[1] == "-vV" {
            // Cargo fingerprints every unit with this answer (with
            // CARGO_CACHE_RUSTC_INFO=0, never a cached one), so units built
            // without the rewrite below are rebuilt; release-wasm.sh reads the
            // line to know this wrapper does the rewrite.
            let out = Command::new(&args[0]).arg("-vV").output();
            let Ok(out) = out else { std::process::exit(1) };
            use std::io::Write;
            let mut stdout = std::io::stdout();
            let _ = stdout.write_all(&out.stdout);
            let _ = writeln!(stdout, "og-wasm-reproducible: 1");
            std::process::exit(out.status.code().unwrap_or(1));
        }
        reproducible(&mut args, &remaps);
    }
    let Some((rustc, rest)) = args.split_first() else {
        eprintln!("og-repro-rustc: usage: og-repro-rustc <rustc> <args...>");
        std::process::exit(2);
    };
    #[cfg(windows)]
    let response = response_file(rest);
    #[cfg(windows)]
    let status = match &response {
        Some(file) => {
            let mut at = OsString::from("@");
            at.push(file);
            Command::new(rustc).arg(at).status()
        }
        None => Command::new(rustc).args(rest).status(),
    };
    #[cfg(not(windows))]
    let status = Command::new(rustc).args(rest).status();
    #[cfg(windows)]
    if let Some(file) = response {
        let _ = std::fs::remove_file(file);
    }
    match status {
        Ok(s) => std::process::exit(s.code().unwrap_or(1)),
        Err(e) => {
            eprintln!(
                "og-repro-rustc: cannot run {}: {e}",
                rustc.to_string_lossy()
            );
            std::process::exit(127);
        }
    }
}

/// Windows commands can exceed 32,767 UTF-16 units after path remapping.
/// Use rustc's one-argument-per-line response file for compilations.
#[cfg(windows)]
fn response_file(args: &[OsString]) -> Option<std::path::PathBuf> {
    if !args.iter().any(|a| a == "--crate-name") {
        return None;
    }
    let mut lines = String::new();
    for a in args {
        let a = a.to_str()?;
        if a.contains(['\n', '\r']) {
            return None;
        }
        lines.push_str(a);
        lines.push('\n');
    }
    let file = std::env::temp_dir().join(format!("og-repro-rustc-{}.args", std::process::id()));
    std::fs::write(&file, lines).unwrap_or_else(|e| {
        eprintln!("og-repro-rustc: cannot write {}: {e}", file.display());
        std::process::exit(1);
    });
    Some(file)
}

/// The release wasm (`scripts/release-wasm.sh` sets `OG_WASM_REPRODUCIBLE`)
/// is a function of the source alone, so its frame archives, pinned by
/// hash, rebuild to the same bytes on any host. For each wasm32 compile:
///
/// - cargo's `-C metadata` becomes a hash of the unit's own identity (its
///   package, version, crate name and types, `--cfg`s and target). Cargo's
///   hash takes in its dependencies' hashes, and on nightly a proc-macro's
///   or build script's takes in the host triple, so every crate that
///   depends on one (wasm-bindgen, serde) gets host-dependent mangled names
///   and type ids. A package appears once per feature set in one build,
///   and variants differing in their dependencies' features are separate
///   builds, so the identity is unique wherever two crates meet.
/// - each line of `OG_WASM_REPRODUCIBLE` (`from=to`) becomes a
///   `--remap-path-prefix`, later lines winning, for the absolute paths
///   panics carry: the cargo and rustup homes, build-std's sources and the
///   checkout.
///
/// A host build (no `--target wasm32-unknown-unknown`) or a query is left
/// as it is.
fn reproducible(args: &mut Vec<OsString>, remaps: &std::ffi::OsStr) {
    // args[0] is rustc; a compile names its crate.
    let text: Vec<String> = args
        .iter()
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    // Every value of `flag`, given as `flag value` or `flag=value`.
    let value = |flag: &str| -> Vec<String> {
        let joined = format!("{flag}=");
        (0..text.len())
            .filter_map(|i| match text[i].strip_prefix(&joined) {
                Some(v) => Some(v.to_owned()),
                None => (text[i] == flag)
                    .then(|| text.get(i + 1).cloned())
                    .flatten(),
            })
            .collect()
    };
    let crate_name = value("--crate-name");
    if value("--target").first().map(String::as_str) != Some("wasm32-unknown-unknown")
        || crate_name.is_empty()
    {
        return;
    }
    let mut cfgs = value("--cfg");
    cfgs.sort();
    let mut types = value("--crate-type");
    types.sort();
    let identity = [
        std::env::var("CARGO_PKG_NAME").unwrap_or_default(),
        std::env::var("CARGO_PKG_VERSION").unwrap_or_default(),
        crate_name[0].clone(),
        types.join(","),
        cfgs.join(","),
        "wasm32-unknown-unknown".to_owned(),
    ]
    .join("\n");
    // FNV-1a: stable across hosts and toolchains, unlike std's hashers.
    let hash = fnv1a_64(identity.as_bytes());
    let metadata = format!("metadata={hash:016x}");
    let mut i = 1;
    while i < args.len() {
        if text[i] == "-C" && text.get(i + 1).is_some_and(|v| v.starts_with("metadata=")) {
            args[i + 1] = metadata.clone().into();
            i += 2;
        } else if text[i].starts_with("-Cmetadata=") {
            args[i] = format!("-C{metadata}").into();
            i += 1;
        } else {
            i += 1;
        }
    }
    for remap in remaps.to_string_lossy().lines().filter(|l| !l.is_empty()) {
        args.push(format!("--remap-path-prefix={remap}").into());
    }
}

/// 64-bit FNV-1a hash (matches `og_core::hash::hash_bytes` bit for bit without
/// pulling `og-core` into this release-only rustc wrapper).
fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::OsStr;

    #[test]
    fn host_compilations_pass_through_unchanged() {
        let mut args: Vec<OsString> = vec![
            "rustc".into(),
            "--crate-name".into(),
            "demo".into(),
            "-C".into(),
            "metadata=abc".into(),
        ];
        let before = args.clone();
        reproducible(&mut args, OsStr::new("/src=/remapped"));
        assert_eq!(args, before);
    }

    #[test]
    fn wasm_compilations_rewrite_metadata_deterministically_and_append_remaps() {
        let make = |cfg_order: [&str; 2]| -> Vec<OsString> {
            let mut args: Vec<OsString> = vec![
                "rustc".into(),
                "--crate-name".into(),
                "og_host_web".into(),
                "--crate-type=cdylib".into(),
                "--target".into(),
                "wasm32-unknown-unknown".into(),
                "--cfg".into(),
                cfg_order[0].into(),
                "--cfg".into(),
                cfg_order[1].into(),
                "-C".into(),
                "metadata=host-dependent-hash".into(),
                "-Cmetadata=second".into(),
            ];
            reproducible(&mut args, OsStr::new("/abs/a=/a\n/abs/b=/b"));
            args
        };
        let a = make(["feature=\"publish\"", "web"]);
        let b = make(["web", "feature=\"publish\""]);
        assert_eq!(a[11], b[11], "sorted cfgs must yield identical -C metadata");
        assert_ne!(a[11], OsString::from("metadata=host-dependent-hash"));
        assert!(a[11].to_string_lossy().starts_with("metadata="));
        assert!(a[12].to_string_lossy().starts_with("-Cmetadata="));
        assert!(a.contains(&OsString::from("--remap-path-prefix=/abs/a=/a")));
        assert!(a.contains(&OsString::from("--remap-path-prefix=/abs/b=/b")));
    }
}
