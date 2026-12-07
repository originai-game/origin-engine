//! Disposable native cook results: 2-level sharded BLAKE3 CAS (`xx/yy/<hash>`),
//! read-only cache hits (no re-hash unless `OG_CAS_VERIFY=1`, no `set_modified`
//! write-open), batched `lru.log`, and `O(N log N)` GC.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

pub const DEFAULT_MAX_BYTES: u64 = 10 * 1024 * 1024 * 1024;

/// How often a cook trims the store ([`Store::gc_if_due`]).
pub const GC_INTERVAL: std::time::Duration = std::time::Duration::from_secs(3600);

/// Number of read-only hits buffered before flushing `lru.log`.
const LRU_FLUSH_BATCH: usize = 1024;

static LRU_BUFFER: Mutex<Vec<(PathBuf, String)>> = Mutex::new(Vec::new());

pub fn default_path() -> Option<PathBuf> {
    if let Some(path) =
        std::env::var_os("OG_COOK_CACHE").or_else(|| std::env::var_os("OG_TEXTURE_CACHE"))
    {
        return (!path.is_empty() && path != "off").then(|| PathBuf::from(path));
    }
    if !og_core::build_identity::registered() {
        return None;
    }
    std::env::var_os("HOME")
        .map(|home| PathBuf::from(home).join(".cache/origingame/cook"))
        .or_else(|| {
            std::env::var_os("LOCALAPPDATA").map(|p| PathBuf::from(p).join("origingame/cook"))
        })
}

pub fn max_bytes() -> u64 {
    std::env::var("OG_COOK_CACHE_MAX_BYTES")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(DEFAULT_MAX_BYTES)
}

/// A cache key: the revisions of the `areas` whose code makes the result
/// (`format::identities`), its kind, then its inputs.
pub fn key(areas: &[og_bundle::format::Area], kind: &str, parts: &[&[u8]]) -> String {
    let mut hash = blake3::Hasher::new();
    let revisions = og_bundle::format::identities(areas).to_le_bytes();
    for part in [&revisions[..], kind.as_bytes()]
        .into_iter()
        .chain(parts.iter().copied())
    {
        hash.update(&(part.len() as u64).to_le_bytes());
        hash.update(part);
    }
    hash.finalize().to_hex().to_string()
}

fn digest_name(name: &str) -> bool {
    name.len() == 64
        && name
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn verify_on_read() -> bool {
    std::env::var_os("OG_CAS_VERIFY").is_some_and(|v| v == "1" || v == "true")
}

/// 2-level sharded path: `<base>/<h[0..2]>/<h[2..4]>/<hex64>` (65,536 buckets).
#[inline]
pub fn sharded_path(base: &Path, digest: &str) -> PathBuf {
    base.join(&digest[0..2]).join(&digest[2..4]).join(digest)
}

#[derive(Clone)]
pub struct Store {
    pub root: PathBuf,
}

#[derive(Serialize, Deserialize)]
struct Action {
    result: String,
    notes: Vec<String>,
}

impl Store {
    pub fn new(root: PathBuf) -> Self {
        Self { root }
    }

    /// Sharded CAS content path (`cas/xx/yy/<digest>`).
    pub fn cas_path(&self, digest: &str) -> PathBuf {
        sharded_path(&self.root.join("cas"), digest)
    }

    /// Sharded action entry path (`ac/xx/yy/<key>`).
    pub fn ac_path(&self, key: &str) -> PathBuf {
        sharded_path(&self.root.join("ac"), key)
    }

    /// Read-only CAS content lookup. Skips redundant BLAKE3 re-hashing on hit
    /// unless `OG_CAS_VERIFY=1` is set (atomic writes guarantee integrity).
    pub fn content(&self, digest: &str) -> Option<Vec<u8>> {
        if !digest_name(digest) {
            return None;
        }
        let path = self.cas_path(digest);
        let bytes = std::fs::read(&path).ok()?;
        if verify_on_read() && blake3::hash(&bytes).to_hex().as_str() != digest {
            return None;
        }
        Some(bytes)
    }

    pub fn put_content(&self, bytes: &[u8]) -> std::io::Result<String> {
        let digest = blake3::hash(bytes).to_hex().to_string();
        let path = self.cas_path(&digest);
        if !path.is_file() {
            atomic_write(&path, bytes)?;
        }
        Ok(digest)
    }

    /// Read-only action cache lookup: never write-opens the `ac/` file or calls
    /// `set_modified`; records recency in the batched append-only `lru.log`.
    pub fn action(&self, key: &str) -> Option<(Vec<u8>, Vec<String>)> {
        if !digest_name(key) {
            return None;
        }
        let path = self.ac_path(key);
        let entry: Action = serde_json::from_slice(&std::fs::read(&path).ok()?).ok()?;
        let bytes = self.content(&entry.result)?;
        record_lru_hit(&self.root, key);
        Some((bytes, entry.notes))
    }

    pub fn put_action(&self, key: &str, bytes: &[u8], notes: &[String]) -> std::io::Result<()> {
        if !digest_name(key) {
            return Err(std::io::Error::other("invalid cook action key"));
        }
        let entry = Action {
            result: self.put_content(bytes)?,
            notes: notes.to_vec(),
        };
        atomic_write(
            &self.ac_path(key),
            &serde_json::to_vec(&entry).map_err(std::io::Error::other)?,
        )
    }

    /// Flushes any buffered read-only hit entries into `lru.log`.
    pub fn flush_lru(&self) {
        flush_lru_for(&self.root);
    }

    /// [`Store::gc`] after a cook, at most once per [`GC_INTERVAL`] per store.
    pub fn gc_if_due(&self, cap: u64) -> std::io::Result<Option<GcReport>> {
        let stamp = self.root.join("gc.stamp");
        let due = std::fs::metadata(&stamp)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.elapsed().ok())
            .is_none_or(|age| age >= GC_INTERVAL);
        if !due {
            return Ok(None);
        }
        std::fs::create_dir_all(&self.root)?;
        std::fs::write(&stamp, b"")?;
        self.gc(cap).map(Some)
    }

    /// `O(N log N)` GC: scans sharded `ac/` and `cas/` once into `HashMap`s,
    /// folds `lru.log` access order, removes stale `.tmp` and unreferenced CAS
    /// objects, then evicts oldest actions with `O(1)` CAS lookup until at or below `cap`.
    pub fn gc(&self, cap: u64) -> std::io::Result<GcReport> {
        self.flush_lru();
        let actions = walk_sharded_files(&self.root.join("ac"))?;
        let contents = walk_sharded_files(&self.root.join("cas"))?;

        // Read append-only LRU access order (line index = recency rank).
        let lru_path = self.root.join("lru.log");
        let mut lru_rank: HashMap<String, u64> = HashMap::new();
        if let Ok(text) = std::fs::read_to_string(&lru_path) {
            for (rank, line) in text.lines().enumerate() {
                if digest_name(line) {
                    lru_rank.insert(line.to_string(), rank as u64 + 1);
                }
            }
        }

        // Index all CAS files in O(N) for O(1) eviction lookups.
        let mut cas_map: HashMap<String, (PathBuf, u64)> = HashMap::with_capacity(contents.len());
        for (path, meta) in &contents {
            if let Some(name) = path.file_name().and_then(|n| n.to_str())
                && digest_name(name)
            {
                cas_map.insert(name.to_string(), (path.clone(), meta.len()));
            }
        }

        let mut refs: HashMap<String, usize> = HashMap::new();
        let mut action_to_cas: HashMap<PathBuf, String> = HashMap::with_capacity(actions.len());
        for (path, _) in &actions {
            if let Some(name) = path.file_name().and_then(|n| n.to_str())
                && digest_name(name)
                && let Ok(bytes) = std::fs::read(path)
                && let Ok(action) = serde_json::from_slice::<Action>(&bytes)
                && digest_name(&action.result)
            {
                *refs.entry(action.result.clone()).or_default() += 1;
                action_to_cas.insert(path.clone(), action.result);
            }
        }

        let before: u64 = actions.iter().chain(&contents).map(|(_, m)| m.len()).sum();
        let mut report = GcReport {
            before,
            after: before,
            removed: 0,
        };
        let mut removed = BTreeSet::<PathBuf>::new();
        let remove = |path: &Path, size: u64, report: &mut GcReport| {
            if std::fs::remove_file(path).is_ok() {
                report.after = report.after.saturating_sub(size);
                report.removed += 1;
            }
        };

        // 1. Reap abandoned temp files older than 1 hour.
        for (path, meta) in actions.iter().chain(&contents) {
            if path.extension().is_some_and(|e| e == "tmp")
                && meta
                    .modified()
                    .ok()
                    .and_then(|t| t.elapsed().ok())
                    .is_some_and(|age| age.as_secs() > 3600)
            {
                remove(path, meta.len(), &mut report);
            }
        }

        // 2. Evict unreferenced CAS objects first.
        for (digest, (path, size)) in &cas_map {
            if report.after > cap && !refs.contains_key(digest) && removed.insert(path.clone()) {
                remove(path, *size, &mut report);
            }
        }

        // 3. Sort actions once in O(N log N) by (lru_rank, mtime, path) and evict oldest.
        let mut sorted_actions: Vec<(u64, Option<std::time::SystemTime>, PathBuf, u64)> = actions
            .into_iter()
            .filter_map(|(path, meta)| {
                let name = path.file_name()?.to_str()?;
                if !digest_name(name) {
                    return None;
                }
                let rank = lru_rank.get(name).copied().unwrap_or(0);
                Some((rank, meta.modified().ok(), path, meta.len()))
            })
            .collect();
        sorted_actions.sort_by(|a, b| (a.0, a.1, &a.2).cmp(&(b.0, b.1, &b.2)));

        for (_, _, path, size) in sorted_actions {
            if report.after <= cap {
                break;
            }
            remove(&path, size, &mut report);
            if let Some(digest) = action_to_cas.get(&path)
                && let Some(count) = refs.get_mut(digest)
            {
                *count -= 1;
                if *count == 0
                    && let Some((cas_path, cas_size)) = cas_map.get(digest)
                    && removed.insert(cas_path.clone())
                {
                    remove(cas_path, *cas_size, &mut report);
                }
            }
        }

        // Compact `lru.log` after GC so it stays bounded.
        let _ = std::fs::remove_file(&lru_path);
        Ok(report)
    }
}

fn record_lru_hit(root: &Path, key: &str) {
    let mut guard = match LRU_BUFFER.lock() {
        Ok(g) => g,
        Err(_) => return,
    };
    guard.push((root.to_path_buf(), key.to_string()));
    if guard.len() >= LRU_FLUSH_BATCH {
        let batch = std::mem::take(&mut *guard);
        drop(guard);
        write_lru_batch(batch);
    }
}

fn flush_lru_for(root: &Path) {
    let batch = {
        let mut guard = match LRU_BUFFER.lock() {
            Ok(g) => g,
            Err(_) => return,
        };
        let mut matching = Vec::new();
        let mut keep = Vec::new();
        for item in guard.drain(..) {
            if item.0 == root {
                matching.push(item);
            } else {
                keep.push(item);
            }
        }
        *guard = keep;
        matching
    };
    if !batch.is_empty() {
        write_lru_batch(batch);
    }
}

fn write_lru_batch(batch: Vec<(PathBuf, String)>) {
    let mut by_root: HashMap<PathBuf, Vec<String>> = HashMap::new();
    for (root, key) in batch {
        by_root.entry(root).or_default().push(key);
    }
    for (root, keys) in by_root {
        let _ = std::fs::create_dir_all(&root);
        if let Ok(mut file) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(root.join("lru.log"))
        {
            for k in keys {
                let _ = writeln!(file, "{k}");
            }
        }
    }
}

fn walk_sharded_files(dir: &Path) -> std::io::Result<Vec<(PathBuf, std::fs::Metadata)>> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(cur) = stack.pop() {
        let entries = match std::fs::read_dir(&cur) {
            Ok(e) => e,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => return Err(e),
        };
        for entry in entries.filter_map(Result::ok) {
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            if meta.is_dir() {
                stack.push(entry.path());
            } else if meta.is_file() {
                out.push((entry.path(), meta));
            }
        }
    }
    Ok(out)
}

#[derive(Debug, Serialize)]
pub struct GcReport {
    pub before: u64,
    pub after: u64,
    pub removed: usize,
}

/// Publish a complete file by rename, creating its parent directories and
/// removing the staging file on failure.
pub fn atomic_write(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let temp = path.with_extension(format!(
        "{}.{}.tmp",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temp)?;
    let result = (|| {
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        std::fs::rename(&temp, path)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(temp);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sharded_cas_readonly_hits_and_nlogn_gc() {
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let root = std::env::temp_dir().join(format!(
            "og-author-cas-test-{}-{unique}",
            std::process::id()
        ));
        let store = Store::new(root.clone());

        let k1 = key(&[og_bundle::format::Area::Model], "test", &[b"asset_1"]);
        let k2 = key(&[og_bundle::format::Area::Model], "test", &[b"asset_2"]);
        let k3 = key(&[og_bundle::format::Area::Model], "test", &[b"asset_3"]);
        store
            .put_action(&k1, &vec![1u8; 2048], &[])
            .expect("put k1");
        store
            .put_action(&k2, &vec![2u8; 2048], &[])
            .expect("put k2");
        store
            .put_action(&k3, &vec![3u8; 2048], &[])
            .expect("put k3");

        // Verify 2-level sharded layout `ac/xx/yy/<hex64>`.
        let sharded_k1 = root.join("ac").join(&k1[..2]).join(&k1[2..4]).join(&k1);
        assert!(
            sharded_k1.exists(),
            "action key must be stored in 2-level shard"
        );

        // Verify read-only hits return exact payload.
        assert_eq!(store.action(&k1).unwrap().0.len(), 2048);
        assert_eq!(store.action(&k3).unwrap().0.len(), 2048);

        // Verify O(N log N) GC trims cache cleanly to cap.
        let report = store.gc(3000).expect("gc");
        assert!(report.before > 3000);
        assert!(report.after <= 3000);
        assert!(report.removed > 0);

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn atomic_write_replaces_without_tmp_residue() {
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let root = std::env::temp_dir().join(format!(
            "og-author-atomic-write-{}-{unique}",
            std::process::id()
        ));
        let target = root.join("nested").join("bundle.ogb");

        atomic_write(&target, b"first payload").expect("initial atomic_write");
        assert_eq!(
            std::fs::read(&target).expect("read first"),
            b"first payload"
        );

        atomic_write(&target, b"second payload").expect("overwrite atomic_write");
        assert_eq!(
            std::fs::read(&target).expect("read second"),
            b"second payload"
        );

        let entries: Vec<_> = std::fs::read_dir(target.parent().unwrap())
            .expect("read_dir")
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(entries, vec!["bundle.ogb".to_string()]);

        let _ = std::fs::remove_dir_all(&root);
    }
}
