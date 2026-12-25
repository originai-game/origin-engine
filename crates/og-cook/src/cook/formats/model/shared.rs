//! A model's encoded dependencies and the lazy work done solely from their
//! bytes. A kit of models often reads the same set of maps hundreds of times.
//! Keep one copy per import, even for embedded images or different URI names.

use super::{GltfSource, hash_bytes};
use og_bake::transfer::Mips;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

#[derive(Clone)]
pub(crate) struct File(Arc<Contents>);

struct Contents {
    bytes: Vec<u8>,
    stamp: OnceLock<u64>,
    // Linear data and sRGB colour need different transfer pyramids.
    transfer: [OnceLock<Result<Mips, String>>; 2],
}

impl From<Vec<u8>> for File {
    fn from(bytes: Vec<u8>) -> Self {
        Self(Arc::new(Contents {
            bytes,
            stamp: Default::default(),
            transfer: Default::default(),
        }))
    }
}

impl std::ops::Deref for File {
    type Target = [u8];

    fn deref(&self) -> &[u8] {
        &self.0.bytes
    }
}

impl File {
    pub(super) fn stamp(&self) -> u64 {
        *self.0.stamp.get_or_init(|| hash_bytes(self))
    }

    pub(super) fn transfer(&self, srgb: bool) -> &OnceLock<Result<Mips, String>> {
        &self.0.transfer[usize::from(srgb)]
    }
}

type Snapshot = Arc<OnceLock<Result<Arc<[u8]>, String>>>;

#[derive(Default)]
pub(crate) struct ModelFiles {
    contents: Mutex<BTreeMap<[u8; 32], File>>,
    inputs: Mutex<BTreeMap<PathBuf, Snapshot>>,
}

impl ModelFiles {
    /// Each importer records its own dependency, but the owning modules'
    /// captured inputs share one immutable snapshot per checked filesystem
    /// path. Concurrent readers of other paths proceed independently.
    pub(crate) fn capture(&self, path: &Path) -> Result<Arc<[u8]>, String> {
        let slot = self
            .inputs
            .lock()
            .expect("model inputs")
            .entry(path.to_owned())
            .or_default()
            .clone();
        slot.get_or_init(|| {
            std::fs::read(path)
                .map(Arc::from)
                .map_err(|e| e.to_string())
        })
        .clone()
    }

    // No I/O under the lock. The fingerprint only finds a candidate:
    // even colliding bytes are kept separate. The import owns the table;
    // no state survives a cook or crosses projects.
    fn share(&self, file: &mut File) {
        let key = *blake3::hash(file).as_bytes();
        let mut map = self.contents.lock().expect("model files");
        let canonical = map.entry(key).or_insert_with(|| file.clone());
        if !Arc::ptr_eq(&canonical.0, &file.0) && canonical[..] == file[..] {
            *file = canonical.clone();
        }
    }

    pub(crate) fn collect(&self, model: &mut GltfSource) {
        for file in &mut model.images {
            self.share(file);
        }
        for (_, file) in &mut model.external {
            self.share(file);
        }
    }
}

impl GltfSource {
    /// Some importers still need independent owned inputs.
    pub(crate) fn external_files(&self) -> Vec<(String, Vec<u8>)> {
        self.external
            .iter()
            .map(|(name, file)| (name.clone(), file.to_vec()))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_checked_input_is_shared_only_within_one_import() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
        let files = ModelFiles::default();
        let a = files.capture(&path).unwrap();
        let b = files.capture(&path).unwrap();
        assert!(Arc::ptr_eq(&a, &b));
        let next = ModelFiles::default().capture(&path).unwrap();
        assert!(!Arc::ptr_eq(&a, &next));
        assert_eq!(a, next);
    }

    #[test]
    fn equal_inputs_share_only_content_dependent_work() {
        let files = ModelFiles::default();
        let mut a = File::from(vec![1, 2, 3]);
        let mut b = File::from(vec![1, 2, 3]);
        let mut c = File::from(vec![1, 2, 4]);
        files.share(&mut a);
        files.share(&mut b);
        files.share(&mut c);
        assert!(Arc::ptr_eq(&a.0, &b.0));
        assert!(!Arc::ptr_eq(&a.0, &c.0));
        assert_eq!(a.stamp(), hash_bytes(&[1, 2, 3]));
        let _ = a.transfer(true).set(Err("first".into()));
        assert!(b.transfer(true).get().is_some());
        assert!(b.transfer(false).get().is_none());
        assert!(c.transfer(true).get().is_none());

        // A UV repack replaces one model's encoded bytes and its caches.
        b = vec![4, 5, 6].into();
        assert!(b.transfer(true).get().is_none());
        assert_eq!(b.stamp(), hash_bytes(&[4, 5, 6]));
        assert_eq!(&*a, &[1, 2, 3]);
    }
}
