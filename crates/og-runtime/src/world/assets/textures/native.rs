//! Per-engine texture preparation: every cooked texture is decoded and
//! transcoded (og-bundle's transcoder, feature `transcode`) once, on a
//! bounded multi-worker pool (sized to `og_lanes::threads()`, clamped to
//! 1..=4), never on the engine's thread. Dropping the engine closes its
//! queue and discards unfinished answers.

use og_bundle::runtime::CookedTexture;
use og_render::{TextureFormats, TextureSource};
use std::collections::HashMap;
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};
use std::time::Instant;

type Job = Box<dyn FnOnce() + Send>;
type Answer = (Result<TextureSource, String>, f64, f64);

struct Entry {
    receiver: Receiver<Answer>,
    ready: Option<Result<TextureSource, String>>,
    start: f64,
    cancelled: Arc<AtomicBool>,
}

impl Drop for Entry {
    fn drop(&mut self) {
        self.cancelled.store(true, Ordering::Release);
    }
}

impl Entry {
    /// Whether texture `id`'s answer has arrived, without copying it.
    fn poll(&mut self, id: &str) -> bool {
        if self.ready.is_none() {
            match self.receiver.try_recv() {
                Ok((answer, offset, ms)) => {
                    crate::author::trace::texture_work(id, self.start, offset, ms);
                    self.ready = Some(answer);
                }
                Err(TryRecvError::Empty) => return false,
                Err(TryRecvError::Disconnected) => {
                    self.ready = Some(Err("texture worker stopped".into()));
                }
            }
        }
        true
    }
}

#[derive(Default)]
pub(super) struct Textures {
    worker: Option<Sender<Job>>,
    entries: HashMap<(String, u64), Entry>,
}

impl Textures {
    pub(super) fn forget(&mut self, ids: &[String]) {
        self.entries.retain(|(id, _), _| !ids.contains(id));
    }

    pub(super) fn ids(&self) -> Vec<String> {
        self.entries.keys().map(|(id, _)| id.clone()).collect()
    }

    pub(super) fn forget_sources(
        &mut self,
        closed: &[CookedTexture],
        kept: &[CookedTexture],
        formats: Option<&TextureFormats>,
    ) {
        let mut removed: std::collections::HashSet<_> =
            closed.iter().map(|t| key(t, formats)).collect();
        for texture in kept {
            removed.remove(&key(texture, formats));
        }
        self.entries.retain(|key, _| !removed.contains(key));
    }

    pub(super) fn prepare(
        &mut self,
        texture: &CookedTexture,
        formats: Option<&TextureFormats>,
    ) -> super::Fetch<TextureSource> {
        use super::Fetch;
        // Runtime bundles may use the same id for different maps at once.
        // They must not continually cancel each other's preparation.
        let key = key(texture, formats);
        if let Err(e) = self.start(texture, formats, &key) {
            return Fetch::Failed(e);
        }
        let entry = self.entries.get_mut(&key).unwrap();
        if !entry.poll(&texture.id) {
            return Fetch::Pending;
        }
        match entry.ready.as_ref().unwrap() {
            Ok(source) => Fetch::Ready(source.clone()),
            Err(e) => Fetch::Failed(e.clone()),
        }
    }

    /// Whether `texture` is still being prepared, its work started if it
    /// had none. It copies no prepared source: [`Self::prepare`] answers
    /// a ready one with a copy of its whole chain.
    pub(super) fn pending(
        &mut self,
        texture: &CookedTexture,
        formats: Option<&TextureFormats>,
    ) -> bool {
        let key = key(texture, formats);
        match self.start(texture, formats, &key) {
            Ok(()) => !self.entries.get_mut(&key).unwrap().poll(&texture.id),
            Err(_) => false,
        }
    }

    /// The prepared sources of `textures`, for a caller that puts them in
    /// place and asks no more: each is moved out of the cache with its
    /// entry, not copied, unless its flag says another user wants it after
    /// this one. All or none: while any is being prepared the answer is
    /// `Pending` and no ready one is taken, and a failure takes none.
    pub(super) fn take(
        &mut self,
        textures: &[(&CookedTexture, bool)],
        formats: Option<&TextureFormats>,
    ) -> super::Fetch<Vec<TextureSource>> {
        use super::Fetch;
        let failed = |t: &CookedTexture, e: &str| Fetch::Failed(format!("{}: {e}", t.id));
        let keys: Vec<_> = textures.iter().map(|(t, _)| key(t, formats)).collect();
        for ((t, _), key) in textures.iter().zip(&keys) {
            if let Err(e) = self.start(t, formats, key) {
                return failed(t, &e);
            }
        }
        let mut pending = false;
        for ((t, _), key) in textures.iter().zip(&keys) {
            pending |= !self.entries.get_mut(key).unwrap().poll(&t.id);
        }
        if pending {
            return Fetch::Pending;
        }
        for ((t, _), key) in textures.iter().zip(&keys) {
            if let Some(Err(e)) = &self.entries[key].ready {
                return failed(t, e);
            }
        }
        let mut out: Vec<TextureSource> = Vec::with_capacity(textures.len());
        for (i, ((_, keep), key)) in textures.iter().zip(&keys).enumerate() {
            // Named twice: taken once, and a copy for the other.
            if let Some(first) = keys[..i].iter().position(|k| k == key) {
                out.push(out[first].clone());
                continue;
            }
            let ready = match keep {
                true => self.entries[key].ready.clone(),
                false => self.entries.remove(key).and_then(|mut e| e.ready.take()),
            };
            match ready {
                Some(Ok(source)) => out.push(source),
                _ => unreachable!("every answer arrived and none failed"),
            }
        }
        Fetch::Ready(out)
    }

    /// Queues `texture`'s work on the worker unless it has an entry.
    fn start(
        &mut self,
        texture: &CookedTexture,
        formats: Option<&TextureFormats>,
        key: &(String, u64),
    ) -> Result<(), String> {
        if !self.entries.contains_key(key) {
            let texture = texture.clone();
            let formats = formats.cloned();
            // basis-universal initializes its process-wide tables through a
            // once guard; that first initialization runs on a worker too.
            let work = move || {
                texture
                    .to_texture_source(formats.as_ref())
                    .map_err(|e| e.to_string())
            };
            if self.worker.is_none() {
                let (send, receive) = mpsc::channel::<Job>();
                let shared = Arc::new(Mutex::new(receive));
                let workers = (og_lanes::threads() as usize).clamp(1, 4);
                let mut spawned = 0usize;
                for idx in 0..workers {
                    let rx = shared.clone();
                    if std::thread::Builder::new()
                        .name(format!("og-textures-{idx}"))
                        .spawn(move || {
                            loop {
                                let job = {
                                    let Ok(guard) = rx.lock() else { break };
                                    match guard.recv() {
                                        Ok(job) => job,
                                        Err(_) => break,
                                    }
                                };
                                job();
                            }
                        })
                        .is_ok()
                    {
                        spawned += 1;
                    }
                }
                if spawned > 0 {
                    self.worker = Some(send);
                } else {
                    return Err("texture worker: failed to spawn pool".into());
                }
            }
            let (send, receiver) = mpsc::channel();
            #[allow(clippy::disallowed_methods)] // decode timings for the trace, never the tick
            let queued = Instant::now();
            let start = crate::author::trace::start();
            let cancelled = Arc::new(AtomicBool::new(false));
            let cancel = cancelled.clone();
            let job = Box::new(move || {
                // A dropped receiver cancels work that has not started yet.
                // Sending a result to a dropped engine never keeps it alive.
                if cancel.load(Ordering::Acquire) {
                    return;
                }
                let offset = queued.elapsed().as_secs_f64() * 1000.0;
                #[allow(clippy::disallowed_methods)]
                let began = Instant::now();
                let answer = work();
                let ms = began.elapsed().as_secs_f64() * 1000.0;
                let _ = send.send((answer, offset, ms));
            });
            if self.worker.as_ref().unwrap().send(job).is_err() {
                self.worker = None;
                return Err("texture worker stopped".into());
            }
            self.entries.insert(
                key.clone(),
                Entry {
                    receiver,
                    ready: None,
                    start,
                    cancelled,
                },
            );
        }
        Ok(())
    }
}

fn key(texture: &CookedTexture, formats: Option<&TextureFormats>) -> (String, u64) {
    (texture.id.clone(), texture.prepared_key(formats))
}
