//! A host of fetched files, as the web's: a file taken or let go of is
//! gone, and asking for it again answers `Pending` while it is fetched.
use og_runtime::{Dispatch, Fetch, Hooks};
use serde_json::Value;
use std::{cell::RefCell, collections::BTreeSet};

#[derive(Default)]
pub struct Fetched {
    gone: RefCell<BTreeSet<String>>,
}

impl Hooks for Fetched {
    fn dispatch(&self, _: &Dispatch) -> Result<Value, String> {
        Ok(Value::Null)
    }
    fn read_asset(&self, path: &str) -> Fetch<Vec<u8>> {
        if self.gone.borrow_mut().remove(path) {
            return Fetch::Pending;
        }
        match std::fs::read(path) {
            Ok(bytes) => Fetch::Ready(bytes),
            Err(e) => Fetch::Failed(format!("{path}: {e}")),
        }
    }
    fn take_asset(&self, path: &str) -> Fetch<Vec<u8>> {
        let read = self.read_asset(path);
        if matches!(read, Fetch::Ready(_)) {
            self.gone.borrow_mut().insert(path.to_owned());
        }
        read
    }
    fn release_stream(&self, path: &str, _: &[String]) {
        self.gone.borrow_mut().insert(path.to_owned());
    }
}
