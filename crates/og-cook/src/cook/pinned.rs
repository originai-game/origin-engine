//! Files the engine pins instead of carrying: a URL, a length and a SHA256.
//! A cook that needs one installs it once in the shared engine cache
//! (`ORIGIN_ENGINE_CACHE`, default `~/.cache/origin-engine`) and reads it
//! there. A verified cache works offline; a missing file offline is an
//! error, never a cook that silently goes without.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// One pinned file.
#[derive(Clone, serde::Deserialize)]
pub(crate) struct Pin {
    pub bytes: u64,
    pub sha256: String,
    pub url: Option<String>,
}

/// Install a public catalogue object. Unlike on-demand fonts, the catalogue
/// has no origin URL: only the operator's mirror and verified cache are used.
pub fn library_blob(sha256: &str, bytes: u64) -> Result<PathBuf, String> {
    let pin = Pin {
        bytes,
        sha256: sha256.into(),
        url: None,
    };
    if !pin.valid() {
        return Err("invalid SHA256 or byte length".into());
    }
    let path = std::path::absolute(blob(sha256)?).map_err(|e| e.to_string())?;
    pin.install(&path)?;
    Ok(path)
}

impl Pin {
    /// Whether the digest and length can name a file.
    pub(crate) fn valid(&self) -> bool {
        self.sha256.len() == 64
            && self.sha256.bytes().all(|b| b.is_ascii_hexdigit())
            && self.bytes != 0
    }

    /// Whether `path` holds exactly the pinned bytes.
    pub(crate) fn verify(&self, path: &Path) -> Result<(), String> {
        let meta = path.symlink_metadata().map_err(|e| e.to_string())?;
        if !meta.is_file() || meta.len() != self.bytes {
            return Err(format!(
                "{} does not match its pin (expected {} bytes)",
                path.display(),
                self.bytes
            ));
        }
        let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let digest = ring::digest::digest(&ring::digest::SHA256, &bytes);
        let sha: String = digest.as_ref().iter().map(|b| format!("{b:02x}")).collect();
        if bytes.len() as u64 != self.bytes || sha != self.sha256 {
            return Err(format!(
                "{} does not match its pin (expected {} bytes, SHA256 {})",
                path.display(),
                self.bytes,
                self.sha256
            ));
        }
        Ok(())
    }

    /// Leaves the verified file at `path`, downloading it when it is not
    /// already there. Concurrent cooks use separate temporary files and
    /// converge on the pin.
    pub(crate) fn install(&self, path: &Path) -> Result<(), String> {
        let mode = std::env::var_os("OG_ASSETS_MODE");
        let offline = mode.as_deref() == Some(std::ffi::OsStr::new("offline"));
        if mode.as_ref().is_some_and(|v| v != "mirror" && !offline) {
            return Err("OG_ASSETS_MODE must be offline, mirror or unset".into());
        }
        let base = std::env::var("OG_ASSETS_MIRROR").unwrap_or_default();
        if offline && base.contains("://") {
            return Err("offline mode requires a local OG_ASSETS_MIRROR".into());
        }
        if self.verify(path).is_ok() {
            return Ok(());
        }
        let dir = path.parent().ok_or("a pinned file needs a directory")?;
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let temporary = dir.join(format!(
            ".{}-{}-{}.part",
            self.sha256,
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        // OG_ASSETS_MIRROR, a directory or URL laid out by digest as the
        // asset store's cache is (scripts/assets.ts), is read first.
        let mirror = (!base.is_empty()).then(|| {
            format!(
                "{}/sha256/{}/{}",
                base.trim_end_matches('/'),
                &self.sha256[..2],
                self.sha256
            )
        });
        let fetch = |from: &str, allow_local: bool| -> Result<(), String> {
            let is_http = from.starts_with("http://");
            let is_https = from.starts_with("https://");
            if !is_http && !is_https {
                if !allow_local {
                    return Err(format!("{from}: pinned asset URL must use https://"));
                }
                let meta = std::fs::metadata(from).map_err(|e| format!("{from}: {e}"))?;
                if !meta.is_file() || meta.len() != self.bytes {
                    return Err(format!("{from}: expected {} bytes", self.bytes));
                }
                return std::fs::copy(from, &temporary)
                    .map(|_| ())
                    .map_err(|e| format!("{from}: {e}"));
            }
            if is_http {
                let host = from
                    .strip_prefix("http://")
                    .unwrap_or("")
                    .split(['/', ':'])
                    .next()
                    .unwrap_or("");
                if !matches!(host, "127.0.0.1" | "localhost") {
                    return Err(format!(
                        "{from}: plaintext http:// is refused for remote pinned assets (use https://)"
                    ));
                }
            }
            let bytes = if allow_local {
                og_net::http::get_mirror(from, self.bytes)
            } else {
                og_net::http::get(&og_net::http::Request {
                    url: from,
                    integrity: None,
                })
            }
            .map_err(|e| format!("download failed: {e}"))?;
            std::fs::write(&temporary, bytes).map_err(|e| format!("{}: {e}", temporary.display()))
        };
        let download = || -> Result<(), String> {
            let mirrored = mirror
                .as_deref()
                .ok_or_else(|| "set OG_ASSETS_MIRROR to a library pack".to_string())
                .and_then(|m| fetch(m, true))
                .and_then(|()| self.verify(&temporary));
            if let Err(reason) = mirrored {
                let Some(url) = self.url.as_deref().filter(|_| mode.is_none()) else {
                    return Err(format!("{} unavailable: {reason}", self.sha256));
                };
                fetch(url, false)?;
                self.verify(&temporary)?;
            }
            if self.verify(path).is_ok() {
                return Ok(());
            }
            if let Err(e) = std::fs::rename(&temporary, path) {
                self.verify(path).map_err(|_| e.to_string())?;
            }
            Ok(())
        };
        let result = download();
        let _ = std::fs::remove_file(&temporary);
        result
    }
}

/// The pin the engine package keeps in its file `name`, and that package.
pub(crate) fn of_engine(name: &str) -> Result<(PathBuf, Pin), String> {
    let mut tried = Vec::new();
    if let Some(pkg) = std::env::var_os("OG_ENGINE_PACKAGE") {
        tried.push(PathBuf::from(pkg));
    }
    // The og of an npm install sits in @origingame/engine-<platform>/, a
    // sibling of @origingame/engine; a checkout's og under target/ or
    // packages/engine/native/.
    if let Ok(exe) = std::env::current_exe() {
        for a in exe.ancestors().skip(1) {
            tried.push(a.join("engine"));
            tried.push(a.join("packages/engine"));
        }
    }
    tried.push(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/engine"));
    let package = tried
        .into_iter()
        .find(|p| p.join(name).is_file())
        .ok_or_else(|| format!("the engine has no {name} pin; reinstall the engine"))?;
    let text = std::fs::read(package.join(name)).map_err(|e| e.to_string())?;
    let pin: Pin = serde_json::from_slice(&text).map_err(|e| format!("{name}: {e}"))?;
    if !pin.valid() {
        return Err(format!("{name}: invalid SHA256 or byte length"));
    }
    Ok((package, pin))
}

/// The shared engine cache.
pub(crate) fn cache() -> Result<PathBuf, String> {
    std::env::var_os("ORIGIN_ENGINE_CACHE")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|p| PathBuf::from(p).join(".cache/origin-engine")))
        .or_else(|| {
            std::env::var_os("LOCALAPPDATA").map(|p| PathBuf::from(p).join("origin-engine"))
        })
        .ok_or_else(|| "set ORIGIN_ENGINE_CACHE to install the engine's pinned files".to_string())
}

/// Where the cache keeps a file by its digest: the asset store's layout
/// (`scripts/assets.ts`), so a checkout's cache already holds what an
/// installed engine asks for.
pub(crate) fn blob(sha256: &str) -> Result<PathBuf, String> {
    Ok(cache()?
        .join("blobs/sha256")
        .join(&sha256[..2])
        .join(sha256))
}
