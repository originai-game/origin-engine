//! Persistent compiled pipeline cache v2 with a 32-byte Blake3 header,
//! strict corruption rejection (zero backward compatibility with legacy
//! headerless files), and advisory lockfile multi-process merge protection.

#[cfg(not(target_arch = "wasm32"))]
pub use native::*;
#[cfg(target_arch = "wasm32")]
pub use web::*;

#[cfg(not(target_arch = "wasm32"))]
mod native {
    use std::fmt;
    use std::fs::OpenOptions;
    use std::path::{Path, PathBuf};
    use std::sync::Mutex;

    /// Magic bytes identifying a v2 Origin Engine pipeline cache file.
    pub const CACHE_MAGIC: [u8; 4] = *b"OGPC";
    /// Current binary cache container version (breaks old headerless format).
    pub const CACHE_FORMAT_VERSION: u32 = 2;
    /// The largest file read back. The driver never drops a pipeline, so those
    /// of every earlier engine stay in it, all of them in memory while it
    /// loads: past this it starts over.
    pub const CACHE_MAX_BYTES: u64 = 256 << 20;

    /// Fixed 32-byte little-endian header prepended to Vulkan pipeline cache bytes.
    #[repr(C)]
    #[derive(Clone, Copy, Debug, PartialEq, Eq, bytemuck::Pod, bytemuck::Zeroable)]
    pub struct DiskCacheHeader {
        pub magic: [u8; 4],
        pub format_version: u32,
        pub abi_hash: u64,
        pub payload_len: u64,
        pub payload_blake3: [u8; 8],
    }

    const _: () = assert!(std::mem::size_of::<DiskCacheHeader>() == 32);

    /// Why a cached pipeline blob on disk was rejected.
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub enum CacheCorruptError {
        TooShort(usize),
        BadMagic([u8; 4]),
        UnsupportedVersion(u32),
        AbiMismatch { expected: u64, found: u64 },
        LengthMismatch { header: u64, actual: usize },
        ChecksumMismatch,
    }

    impl fmt::Display for CacheCorruptError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                Self::TooShort(n) => write!(f, "pipeline cache truncated ({n} bytes < 32)"),
                Self::BadMagic(m) => write!(f, "pipeline cache invalid magic {m:?}"),
                Self::UnsupportedVersion(v) => write!(f, "pipeline cache unsupported version {v}"),
                Self::AbiMismatch { expected, found } => {
                    write!(
                        f,
                        "pipeline cache ABI mismatch ({found:#x} != {expected:#x})"
                    )
                }
                Self::LengthMismatch { header, actual } => {
                    write!(f, "pipeline cache length mismatch ({header} != {actual})")
                }
                Self::ChecksumMismatch => write!(f, "pipeline cache blake3 checksum mismatch"),
            }
        }
    }

    impl std::error::Error for CacheCorruptError {}

    /// Computes the 8-byte Blake3 integrity prefix for `payload`.
    pub fn payload_digest(payload: &[u8]) -> [u8; 8] {
        let full = blake3::hash(payload);
        let mut prefix = [0u8; 8];
        prefix.copy_from_slice(&full.as_bytes()[..8]);
        prefix
    }

    /// Computes a stable 64-bit ABI hash for `adapter_info`.
    pub fn adapter_abi_hash(info: &wgpu::AdapterInfo) -> u64 {
        let mut hasher = blake3::Hasher::new();
        hasher.update(b"og-gpu-pipeline-cache-v2");
        hasher.update(&info.vendor.to_le_bytes());
        hasher.update(&info.device.to_le_bytes());
        hasher.update(info.name.as_bytes());
        hasher.update(info.driver.as_bytes());
        hasher.update(info.driver_info.as_bytes());
        let h = hasher.finalize();
        u64::from_le_bytes(h.as_bytes()[..8].try_into().expect("8 bytes"))
    }

    /// Wraps `payload` with a 32-byte [`DiskCacheHeader`] using a precomputed digest.
    pub fn encode_cache_blob_with_digest(
        payload: &[u8],
        abi_hash: u64,
        digest: [u8; 8],
    ) -> Vec<u8> {
        let header = DiskCacheHeader {
            magic: CACHE_MAGIC,
            format_version: CACHE_FORMAT_VERSION,
            abi_hash,
            payload_len: payload.len() as u64,
            payload_blake3: digest,
        };
        let mut out = Vec::with_capacity(32 + payload.len());
        out.extend_from_slice(bytemuck::bytes_of(&header));
        out.extend_from_slice(payload);
        out
    }

    /// Wraps `payload` with a 32-byte [`DiskCacheHeader`].
    pub fn encode_cache_blob(payload: &[u8], abi_hash: u64) -> Vec<u8> {
        encode_cache_blob_with_digest(payload, abi_hash, payload_digest(payload))
    }

    /// Validates a 32-byte v2 header + Blake3 digest and returns `(payload, digest)`.
    pub fn decode_cache_blob(
        raw: &[u8],
        expected_abi: u64,
    ) -> Result<(&[u8], [u8; 8]), CacheCorruptError> {
        if raw.len() < 32 {
            return Err(CacheCorruptError::TooShort(raw.len()));
        }
        let header: DiskCacheHeader = bytemuck::pod_read_unaligned(&raw[..32]);
        if header.magic != CACHE_MAGIC {
            return Err(CacheCorruptError::BadMagic(header.magic));
        }
        if header.format_version != CACHE_FORMAT_VERSION {
            return Err(CacheCorruptError::UnsupportedVersion(header.format_version));
        }
        if header.abi_hash != expected_abi {
            return Err(CacheCorruptError::AbiMismatch {
                expected: expected_abi,
                found: header.abi_hash,
            });
        }
        let payload = &raw[32..];
        if header.payload_len != payload.len() as u64 {
            return Err(CacheCorruptError::LengthMismatch {
                header: header.payload_len,
                actual: payload.len(),
            });
        }
        let digest = payload_digest(payload);
        if digest != header.payload_blake3 {
            return Err(CacheCorruptError::ChecksumMismatch);
        }
        Ok((payload, digest))
    }

    /// Non-blocking cross-process advisory lockfile using `O_CREAT | O_EXCL`.
    struct LockFileGuard(PathBuf);

    impl LockFileGuard {
        fn try_acquire(cache_path: &Path) -> Option<Self> {
            const STALE_LOCK_AGE: std::time::Duration = std::time::Duration::from_secs(30);
            let lock_path = cache_path.with_extension("lock");
            if let Some(parent) = lock_path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            match OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&lock_path)
            {
                Ok(_) => Some(Self(lock_path)),
                Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => {
                    let stale = std::fs::metadata(&lock_path)
                        .and_then(|m| m.modified())
                        .ok()
                        .and_then(|mtime| mtime.elapsed().ok())
                        .is_some_and(|age| age > STALE_LOCK_AGE);
                    if !stale {
                        return None;
                    }
                    let _ = std::fs::remove_file(&lock_path);
                    OpenOptions::new()
                        .write(true)
                        .create_new(true)
                        .open(&lock_path)
                        .ok()
                        .map(|_| Self(lock_path))
                }
                Err(_) => None,
            }
        }
    }

    impl Drop for LockFileGuard {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.0);
        }
    }

    enum CacheDir {
        Default,
        Explicit(Option<PathBuf>),
    }

    static DIR: Mutex<CacheDir> = Mutex::new(CacheDir::Default);

    /// The user's directory for what the engine caches as `name`.
    pub fn user_cache_dir(name: &str) -> Option<PathBuf> {
        if let Some(xdg) = std::env::var_os("XDG_CACHE_HOME")
            && !xdg.is_empty()
        {
            return Some(PathBuf::from(xdg).join("origin-engine").join(name));
        }
        if let Some(local) = std::env::var_os("LOCALAPPDATA")
            && !local.is_empty()
        {
            return Some(PathBuf::from(local).join("origin-engine").join(name));
        }
        std::env::var_os("HOME").filter(|h| !h.is_empty()).map(|h| {
            PathBuf::from(h)
                .join(".cache")
                .join("origin-engine")
                .join(name)
        })
    }

    /// Where renderers made from now on keep compiled pipelines (`None`: disable).
    pub fn set_pipeline_cache_dir(dir: Option<PathBuf>) {
        *DIR.lock().unwrap_or_else(|e| e.into_inner()) = CacheDir::Explicit(dir);
    }

    pub fn dir() -> Option<PathBuf> {
        match &*DIR.lock().unwrap_or_else(|e| e.into_inner()) {
            CacheDir::Default => user_cache_dir("pipelines"),
            CacheDir::Explicit(d) => d.clone(),
        }
    }

    static CACHES: Mutex<Vec<(wgpu::Device, wgpu::PipelineCache, usize)>> = Mutex::new(Vec::new());

    fn caches() -> std::sync::MutexGuard<'static, Vec<(wgpu::Device, wgpu::PipelineCache, usize)>> {
        CACHES.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The pipeline cache of `device`, if its renderer keeps one.
    pub fn of(device: &wgpu::Device) -> Option<wgpu::PipelineCache> {
        caches()
            .iter()
            .find(|(d, _, _)| d == device)
            .map(|(_, cache, _)| cache.clone())
    }

    fn register_entry<K: PartialEq, V: Clone>(
        entries: &mut Vec<(K, V, usize)>,
        key: K,
        make: impl FnOnce() -> V,
    ) -> V {
        if let Some((_, existing, refs)) = entries.iter_mut().find(|(k, _, _)| *k == key) {
            *refs += 1;
            return existing.clone();
        }
        let val = make();
        entries.push((key, val.clone(), 1));
        val
    }

    fn unregister_entry<K: PartialEq, V>(entries: &mut Vec<(K, V, usize)>, key: &K) {
        if let Some(pos) = entries.iter().position(|(k, _, _)| k == key) {
            if entries[pos].2 > 1 {
                entries[pos].2 -= 1;
            } else {
                entries.swap_remove(pos);
            }
        }
    }

    /// The cache file at `path`, unless it is past [`CACHE_MAX_BYTES`].
    fn read_file(path: &Path) -> Option<Vec<u8>> {
        let len = std::fs::metadata(path).ok()?.len();
        if len > CACHE_MAX_BYTES {
            log::info!(
                "og-gpu: pipeline cache {} starts over at {len} bytes",
                path.display()
            );
            return None;
        }
        std::fs::read(path).ok()
    }

    /// Atomically writes a v2 cache blob at `path` under an advisory lockfile,
    /// keeping the larger valid blob if another process already wrote a larger
    /// cache concurrently. Returns `Ok(true)` if written, `Ok(false)` if
    /// skipped (contended or superseded by larger valid cache).
    pub fn save_blob_atomic(path: &Path, payload: &[u8], abi_hash: u64) -> std::io::Result<bool> {
        save_blob_atomic_with_digest(path, payload, abi_hash, payload_digest(payload))
    }

    fn save_blob_atomic_with_digest(
        path: &Path,
        payload: &[u8],
        abi_hash: u64,
        digest: [u8; 8],
    ) -> std::io::Result<bool> {
        static SAVES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let Some(_lock) = LockFileGuard::try_acquire(path) else {
            return Ok(false);
        };
        let encoded_len = (32 + payload.len()) as u64;
        if let Ok(meta) = std::fs::metadata(path)
            && meta.len() > encoded_len
            && let Some(existing_raw) = read_file(path)
            && let Ok((existing_payload, _)) = decode_cache_blob(&existing_raw, abi_hash)
            && existing_payload.len() > payload.len()
        {
            return Ok(false);
        }
        let encoded = encode_cache_blob_with_digest(payload, abi_hash, digest);
        let n = SAVES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let tmp = path.with_extension(format!("{}-{n}.tmp", std::process::id()));
        let res = path
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|_| std::fs::write(&tmp, &encoded))
            .and_then(|_| std::fs::rename(&tmp, path));
        if res.is_err() {
            let _ = std::fs::remove_file(&tmp);
        }
        res.map(|()| true)
    }

    type SavedStamp = (u64, [u8; 8]);

    /// A renderer's Vulkan pipeline cache and its validated v2 backing file.
    pub struct DiskCache {
        device: wgpu::Device,
        cache: wgpu::PipelineCache,
        path: PathBuf,
        abi_hash: u64,
        /// `(payload_len, blake3_prefix)` of the last saved/loaded payload.
        last_saved: Option<SavedStamp>,
        /// In-flight background save (offloaded from frame 1 on the render thread).
        pending_save: Option<std::thread::JoinHandle<Option<SavedStamp>>>,
    }

    impl DiskCache {
        pub fn open(
            device: &wgpu::Device,
            info: &wgpu::AdapterInfo,
            dir: PathBuf,
        ) -> Option<DiskCache> {
            if !device.features().contains(wgpu::Features::PIPELINE_CACHE) {
                return None;
            }
            let key = wgpu::util::pipeline_cache_key(info)?;
            let path = dir.join(key);
            let abi_hash = adapter_abi_hash(info);
            let raw = read_file(&path);
            let valid_payload: Option<(&[u8], [u8; 8])> =
                raw.as_deref()
                    .and_then(|bytes| match decode_cache_blob(bytes, abi_hash) {
                        Ok(decoded) => Some(decoded),
                        Err(e) => {
                            log::info!(
                                "og-gpu: ignoring stale/corrupt pipeline cache {}: {e}",
                                path.display()
                            );
                            None
                        }
                    });
            let last_saved = valid_payload.map(|(p, h)| (p.len() as u64, h));
            let cache = register_entry(&mut caches(), device.clone(), || {
                // SAFETY: payload passed magic, version, ABI hash, length, and Blake3 digest verification.
                unsafe {
                    device.create_pipeline_cache(&wgpu::PipelineCacheDescriptor {
                        label: Some("og-render pipelines"),
                        data: valid_payload.map(|(p, _)| p),
                        fallback: true,
                    })
                }
            });
            Some(DiskCache {
                device: device.clone(),
                cache,
                path,
                abi_hash,
                last_saved,
                pending_save: None,
            })
        }

        fn join_pending(&mut self) {
            if let Some(handle) = self.pending_save.take()
                && let Ok(Some(stamp)) = handle.join()
            {
                self.last_saved = Some(stamp);
            }
        }

        /// Offloads reading, hashing, and atomically saving the Vulkan pipeline
        /// cache to a background thread so frame 1 does not stall on disk I/O.
        pub fn save_async(&mut self) {
            if let Some(handle) = self.pending_save.as_ref() {
                if !handle.is_finished() {
                    return;
                }
                self.join_pending();
            }
            let cache = self.cache.clone();
            let path = self.path.clone();
            let abi_hash = self.abi_hash;
            let last_saved = self.last_saved;
            if let Ok(handle) = std::thread::Builder::new()
                .name("og-pipeline-cache-save".into())
                .spawn(move || {
                    let data = cache.get_data()?;
                    let digest = payload_digest(&data);
                    let stamp = (data.len() as u64, digest);
                    if last_saved == Some(stamp) {
                        return None;
                    }
                    match save_blob_atomic_with_digest(&path, &data, abi_hash, digest) {
                        Ok(true) => Some(stamp),
                        Ok(false) => None,
                        Err(e) => {
                            log::warn!("og-gpu: pipeline cache {}: {e}", path.display());
                            None
                        }
                    }
                })
            {
                self.pending_save = Some(handle);
            } else {
                self.save();
            }
        }

        pub fn save(&mut self) {
            self.join_pending();
            let Some(data) = self.cache.get_data() else {
                return;
            };
            let digest = payload_digest(&data);
            let stamp = (data.len() as u64, digest);
            if self.last_saved == Some(stamp) {
                return;
            }
            match save_blob_atomic_with_digest(&self.path, &data, self.abi_hash, digest) {
                Ok(true) => self.last_saved = Some(stamp),
                Ok(false) => {}
                Err(e) => log::warn!("og-gpu: pipeline cache {}: {e}", self.path.display()),
            }
        }
    }

    impl Drop for DiskCache {
        fn drop(&mut self) {
            self.save();
            unregister_entry(&mut caches(), &self.device);
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn shared_device_entries_are_refcounted() {
            let mut entries: Vec<(u32, &'static str, usize)> = Vec::new();
            let v1 = register_entry(&mut entries, 7, || "cache-a");
            let v2 = register_entry(&mut entries, 7, || "cache-b");
            assert_eq!(v1, "cache-a");
            assert_eq!(v2, "cache-a");
            assert_eq!(entries.len(), 1);
            assert_eq!(entries[0].2, 2);

            unregister_entry(&mut entries, &7);
            assert_eq!(entries.len(), 1);
            assert_eq!(entries[0].2, 1);

            unregister_entry(&mut entries, &7);
            assert!(entries.is_empty());
        }

        #[test]
        fn header_is_exact_32_bytes_and_roundtrips() {
            assert_eq!(std::mem::size_of::<DiskCacheHeader>(), 32);
            let payload = b"vulkan-pipeline-blob-bytes-123456";
            let encoded = encode_cache_blob(payload, 0xCAFE_BABE_1234_5678);
            assert_eq!(encoded.len(), 32 + payload.len());
            let (decoded, digest) = decode_cache_blob(&encoded, 0xCAFE_BABE_1234_5678).unwrap();
            assert_eq!(decoded, payload);
            assert_eq!(digest, payload_digest(payload));
            let encoded2 = encode_cache_blob_with_digest(payload, 0xCAFE_BABE_1234_5678, digest);
            assert_eq!(encoded, encoded2);
        }

        #[test]
        fn rejects_legacy_headerless_and_corrupted_blobs() {
            let abi = 0xDEAD_BEEF;
            // Legacy headerless file (no OGPC magic)
            assert!(matches!(
                decode_cache_blob(&[0x11; 64], abi),
                Err(CacheCorruptError::BadMagic(_))
            ));
            // Truncated
            assert!(matches!(
                decode_cache_blob(&[0u8; 12], abi),
                Err(CacheCorruptError::TooShort(12))
            ));
            // Bitflip in payload rejected by Blake3 digest
            let mut blob = encode_cache_blob(b"important-pipeline-data", abi);
            blob[35] ^= 0x01;
            assert_eq!(
                decode_cache_blob(&blob, abi),
                Err(CacheCorruptError::ChecksumMismatch)
            );
            // Wrong ABI hash rejected
            let valid = encode_cache_blob(b"ok", abi);
            assert!(matches!(
                decode_cache_blob(&valid, abi ^ 1),
                Err(CacheCorruptError::AbiMismatch { .. })
            ));
            // Same-length different content produces distinct digest
            assert_ne!(payload_digest(b"abcd1234"), payload_digest(b"abcd1235"));
        }

        #[test]
        fn atomic_save_preserves_larger_valid_cache_on_disk() {
            let dir =
                std::env::temp_dir().join(format!("og-gpu-cache-test-{}", std::process::id()));
            let _ = std::fs::create_dir_all(&dir);
            let path = dir.join("test.ogpc");
            let _ = std::fs::remove_file(&path);
            let abi = 42u64;

            let large = vec![0xABu8; 256];
            let small = vec![0xCDu8; 64];
            assert!(save_blob_atomic(&path, &large, abi).unwrap());
            // Smaller concurrent write must not clobber larger valid cache.
            assert!(!save_blob_atomic(&path, &small, abi).unwrap());
            let disk = std::fs::read(&path).unwrap();
            assert_eq!(decode_cache_blob(&disk, abi).unwrap().0, large.as_slice());
            // Equal-sized or larger write replaces the existing cache on disk.
            let equal = vec![0xEFu8; 256];
            assert!(save_blob_atomic(&path, &equal, abi).unwrap());
            let disk2 = std::fs::read(&path).unwrap();
            assert_eq!(decode_cache_blob(&disk2, abi).unwrap().0, equal.as_slice());
            // One past the limit is never read back: a smaller one replaces it.
            let past = vec![0u8; CACHE_MAX_BYTES as usize];
            assert!(save_blob_atomic(&path, &past, abi).unwrap());
            assert!(save_blob_atomic(&path, &small, abi).unwrap());
            let disk3 = std::fs::read(&path).unwrap();
            assert_eq!(decode_cache_blob(&disk3, abi).unwrap().0, small.as_slice());

            let _ = std::fs::remove_dir_all(&dir);
        }
    }
}

#[cfg(target_arch = "wasm32")]
mod web {
    use std::path::PathBuf;

    pub fn set_pipeline_cache_dir(_dir: Option<PathBuf>) {}
    pub fn dir() -> Option<PathBuf> {
        None
    }
    pub fn of(_device: &wgpu::Device) -> Option<wgpu::PipelineCache> {
        None
    }
    pub struct DiskCache;
    impl DiskCache {
        pub fn open(
            _device: &wgpu::Device,
            _info: &wgpu::AdapterInfo,
            _dir: PathBuf,
        ) -> Option<DiskCache> {
            None
        }
        pub fn save(&mut self) {}
        pub fn save_async(&mut self) {}
    }
}
