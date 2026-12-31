//! What the simulation asks for and a thread makes beside it, ready at a
//! tick: the tiles of a generated world (`tiles.rs`), buildings (`buildings.rs`).
//!
//! **What is asked for is world state** ([`Asks`], in a lazy state block): a
//! request number, the first tick it may be ready at and whether it is. What
//! has been made is not ([`Worker`]): whatever is missing is made again.

use crate::engine::{Engine, engine, running};
use crate::world::uncooked::{Completion, Due, Kind};
use og_core::block_form::BlockForm;
use og_core::bytes::{ByteReader, ByteWriter};
use og_core::{Error, ErrorKind, Result, lock};
use og_ecs::World;
use std::any::Any;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::{Arc, Mutex};

/// What names one thing asked for: no entity and no place in the world.
pub(crate) trait Key: Copy + Ord + Send + Sync + 'static {
    fn write(&self, w: &mut ByteWriter<'_>);
    fn read(r: &mut ByteReader<'_>) -> Result<Self>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum State {
    Asked,
    Ready,
    Failed,
}

/// One thing asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Ask {
    /// Its number among the world's (`LoadCompletion.request`).
    pub request: u32,
    /// The first tick it may be ready at.
    pub due: u64,
    pub state: State,
}

/// Everything asked for and not taken yet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Asks<K> {
    next: u32,
    pub each: BTreeMap<K, Ask>,
}

impl<K> Default for Asks<K> {
    fn default() -> Self {
        Asks {
            next: 0,
            each: BTreeMap::new(),
        }
    }
}

pub(crate) type Shared<K> = Arc<Mutex<Asks<K>>>;

impl<K: Key> Asks<K> {
    /// Asks for `key`, due at `due`, unless it is asked for already.
    pub fn ask(&mut self, key: K, due: u64) {
        if self.each.contains_key(&key) {
            return;
        }
        let request = self.next;
        self.next += 1;
        self.each.insert(
            key,
            Ask {
                request,
                due,
                state: State::Asked,
            },
        );
    }

    fn encode(&self) -> Vec<u8> {
        let mut out = Vec::new();
        let mut w = ByteWriter::new(&mut out);
        w.u32(self.next);
        w.length(self.each.len());
        for (key, a) in &self.each {
            key.write(&mut w);
            w.u32(a.request);
            w.u64(a.due);
            w.u8(a.state as u8);
        }
        out
    }

    fn decode(bytes: &[u8], block: &'static str) -> Result<Self> {
        let mut r = ByteReader::new(bytes, block);
        let mut asks = Asks {
            next: r.u32()?,
            ..Asks::default()
        };
        for _ in 0..r.u32()? {
            let key = K::read(&mut r)?;
            let (request, due) = (r.u32()?, r.u64()?);
            let state = match r.u8()? {
                0 => State::Asked,
                1 => State::Ready,
                2 => State::Failed,
                s => return Err(r.error(format!("{s} is no state of what was asked for"))),
            };
            asks.each.insert(
                key,
                Ask {
                    request,
                    due,
                    state,
                },
            );
        }
        r.finish()?;
        Ok(asks)
    }
}

struct Block<K>(&'static str, Shared<K>);

/// Adds `desk`'s block to `world` if it has none.
pub(crate) fn attach<T: Making>(
    world: &mut World,
    desk: &Desk<T>,
) -> std::result::Result<(), String> {
    let block = Block(T::BLOCK, desk.asks.clone());
    match world.add_state_block(T::BLOCK, Box::new(block)) {
        Err(e) if !e.reason().contains("already added") => Err(e.reason().to_string()),
        _ => Ok(()),
    }
}

impl<K: Key> og_ecs::StateBlock for Block<K> {
    fn scope(&self) -> og_core::StateScope {
        og_core::StateScope::Sim
    }

    fn save(&self, writer: &mut dyn std::io::Write) -> Result<()> {
        writer
            .write_all(&lock(&self.1).encode())
            .map_err(|e| Error::new(ErrorKind::Invalid, e.to_string()))
    }

    fn decode(&self, bytes: &[u8]) -> Result<Box<dyn Any + Send>> {
        Ok(Box::new(Asks::<K>::decode(bytes, self.0)?))
    }

    fn apply(&mut self, decoded: Option<Box<dyn Any + Send>>) {
        *lock(&self.1) = decoded
            .and_then(|d| d.downcast::<Asks<K>>().ok())
            .map(|a| *a)
            .unwrap_or_default();
    }

    /// Keys name no entity ([`Key`]).
    fn form(&self, _bytes: &[u8]) -> Result<BlockForm> {
        Ok(BlockForm::Global)
    }

    /// Nor a place the origin moves.
    fn shift(&mut self, _shift: &og_ecs::Shift) {}
}

/// One kind of thing made beside the simulation.
pub(crate) trait Making: 'static {
    type Key: Key;
    /// What one is made from.
    type Source: Clone + Send + Sync + 'static;
    type Made: Send + Sync + 'static;
    /// Its block's name in snapshots.
    const BLOCK: &'static str;
    /// Its kind in the journal of loads.
    const KIND: Kind;

    /// Makes one, on the web and where no thread does.
    #[cfg(target_arch = "wasm32")]
    fn make(key: Self::Key, source: &Self::Source) -> std::result::Result<Self::Made, String>;
    #[cfg(not(target_arch = "wasm32"))]
    fn worker() -> Worker<Self::Key, Self::Source, Made<Self>>;
    /// What one takes in memory.
    fn bytes(made: &Self::Made) -> usize;
}

pub(crate) type Made<T> = std::result::Result<Arc<<T as Making>::Made>, String>;

/// What an engine has asked for and made of one kind.
pub(crate) struct Desk<T: Making> {
    pub asks: Shared<T::Key>,
    pub maker: RefCell<Maker<T>>,
}

impl<T: Making> Default for Desk<T> {
    fn default() -> Self {
        Desk {
            asks: Shared::default(),
            maker: RefCell::default(),
        }
    }
}

/// What is made and being made. None of it is world state: what it does not
/// hold is made again.
pub(crate) struct Maker<T: Making> {
    /// Made and not taken yet.
    done: BTreeMap<T::Key, Made<T>>,
    /// Taken or left behind, the last used last, with their bytes.
    kept: VecDeque<(T::Key, Arc<T::Made>, usize)>,
    #[cfg(not(target_arch = "wasm32"))]
    worker: Option<Worker<T::Key, T::Source, Made<T>>>,
}

impl<T: Making> Default for Maker<T> {
    fn default() -> Self {
        Maker {
            done: BTreeMap::new(),
            kept: VecDeque::new(),
            #[cfg(not(target_arch = "wasm32"))]
            worker: None,
        }
    }
}

impl<T: Making> Maker<T> {
    /// `key` is wanted.
    fn ask(&mut self, key: T::Key, source: &T::Source) {
        if self.done.contains_key(&key) {
            return;
        }
        if let Some(at) = self.kept.iter().position(|(k, ..)| *k == key) {
            let (_, made, _) = self.kept.remove(at).expect("just found");
            self.done.insert(key, Ok(made));
            return;
        }
        #[cfg(not(target_arch = "wasm32"))]
        self.worker.get_or_insert_with(T::worker).ask(key, source);
        #[cfg(target_arch = "wasm32")]
        let _ = source;
    }

    /// What has been made is put in `done`.
    fn collect(&mut self) {
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(w) = &self.worker {
            self.done.append(&mut w.take());
        }
    }

    /// `key`, waited for.
    pub fn wait(&mut self, key: T::Key, source: &T::Source) -> Made<T> {
        self.ask(key, source);
        self.collect();
        if !self.done.contains_key(&key) {
            #[cfg(not(target_arch = "wasm32"))]
            let made = self.worker.as_ref().expect("asked").wait(key);
            #[cfg(target_arch = "wasm32")]
            let made = T::make(key, source).map(Arc::new);
            self.done.insert(key, made);
        }
        self.done[&key].clone()
    }

    /// Of those not begun, the ones in `nearest` are made in its order,
    /// whenever they were asked for: a traveller who outruns the maker
    /// stands on the next one made. When the simulation sees one does not
    /// follow from it.
    pub fn order(&self, nearest: &[T::Key]) {
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(w) = &self.worker {
            w.order(nearest);
        }
        #[cfg(target_arch = "wasm32")]
        let _ = nearest;
    }

    /// Only `asked` are wanted: the others made are kept up to `most`
    /// bytes, and those not begun are not made.
    fn retain(&mut self, asked: &BTreeSet<T::Key>, most: usize) {
        self.collect();
        let left: Vec<T::Key> = self
            .done
            .keys()
            .filter(|k| !asked.contains(k))
            .copied()
            .collect();
        for key in left {
            if let Some(Ok(made)) = self.done.remove(&key) {
                let size = T::bytes(&made);
                self.kept.push_back((key, made, size));
            }
        }
        let mut total: usize = self.kept.iter().map(|(.., size)| size).sum();
        while total > most {
            let (.., size) = self.kept.pop_front().expect("it holds bytes");
            total -= size;
        }
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(w) = &self.worker {
            w.retain(asked);
        }
    }
}

/// As a tick starts: what is due by it is ready. `source` answers what one
/// is made from, `most` the bytes kept of those taken or left behind.
pub(crate) fn before_tick<T: Making>(
    eng: &Engine,
    world: &World,
    desk: &Desk<T>,
    most: usize,
    source: impl Fn(&T::Key) -> Option<T::Source>,
) {
    let tick = world.time().tick;
    let (asked, mut waiting) = {
        let asks = lock(&desk.asks);
        let asked: BTreeSet<T::Key> = asks.each.keys().copied().collect();
        let waiting: Vec<(T::Key, Ask)> = asks
            .each
            .iter()
            .filter(|(_, a)| a.state == State::Asked)
            .map(|(k, a)| (*k, *a))
            .collect();
        (asked, waiting)
    };
    waiting.sort_by_key(|(_, a)| a.request);
    let mut maker = desk.maker.borrow_mut();
    maker.retain(&asked, most);
    if waiting.is_empty() {
        return;
    }
    let waiting: Vec<_> = waiting
        .into_iter()
        .map(|(key, ask)| (key, ask, source(&key)))
        .collect();
    for (key, _, source) in &waiting {
        if let Some(source) = source {
            maker.ask(*key, source);
        }
    }
    let waits = crate::world::stream::cells::in_session(eng, world)
        || !eng.render.borrow().display.kind.displayed();
    let mut free = cfg!(target_arch = "wasm32");
    for (key, ask, source) in waiting {
        let due = eng.assets.borrow().uncooked.due(T::KIND, ask.request);
        let (failed, wait) = match due {
            Due::Never => continue,
            Due::At(at, ..) if at > tick => continue,
            Due::At(_, ok, _) => (!ok, true),
            Due::Free if ask.due > tick => continue,
            Due::Free => (false, waits),
        };
        // No source: a restored world's, whose game has not asked again
        // yet. The tick is due all the same; it is made when it is taken.
        let made = source.is_some()
            && (maker.done.contains_key(&key) || (!wait && std::mem::take(&mut free)));
        if !wait && !made {
            continue;
        }
        let ok = !failed && source.is_none_or(|s| maker.wait(key, &s).is_ok());
        if let Some(a) = lock(&desk.asks).each.get_mut(&key) {
            a.state = if ok { State::Ready } else { State::Failed };
        }
        eng.assets.borrow_mut().uncooked.complete(Completion {
            kind: T::KIND,
            request: ask.request,
            tick,
            ok,
            integrity: String::new(),
        });
    }
}

/// Between ticks, behind a loading screen: the requests before `before` are
/// made ahead of the ticks they are due at, so that none of those waits. How
/// many are not made yet, and whether the game has any still to take. The
/// world is as it was.
pub(crate) fn ahead<T: Making>(
    desk: &Desk<T>,
    before: u32,
    source: impl Fn(&T::Key) -> Option<T::Source>,
) -> (usize, bool) {
    let mut coming: Vec<(T::Key, Ask, T::Source)> = (lock(&desk.asks).each.iter())
        .filter(|(_, a)| a.request < before)
        .filter_map(|(k, a)| Some((*k, *a, source(k)?)))
        .collect();
    coming.sort_by_key(|(_, a, _)| a.request);
    let mut maker = desk.maker.borrow_mut();
    let mut left = 0;
    // The web makes one a call: the page shows how far they are.
    let mut free = cfg!(target_arch = "wasm32");
    for (key, ask, source) in &coming {
        if ask.state != State::Asked {
            continue;
        }
        maker.ask(*key, source);
        maker.collect();
        if maker.done.contains_key(key) {
            continue;
        }
        if std::mem::take(&mut free) {
            let _ = maker.wait(*key, source);
        } else {
            left += 1;
        }
    }
    (left, !coming.is_empty())
}

/// The number the next request gets.
pub(crate) fn next<T: Making>(desk: &Desk<T>) -> u32 {
    lock(&desk.asks).next
}

/// `put` changes the world: now between ticks, as the system returns inside
/// one.
pub(crate) fn change(
    eng: &Engine,
    put: impl FnOnce(&Engine, &mut World) -> std::result::Result<(), String> + 'static,
) -> std::result::Result<(), String> {
    let Some(f) = running(eng.id) else {
        return put(eng, &mut *eng.world()?);
    };
    let id = eng.id;
    // SAFETY: the frame is published while its system runs.
    unsafe { f.ctx() }.defer(move |world| {
        let Ok(eng) = engine(id) else {
            return Ok(());
        };
        put(&eng, world).map_err(|e: String| Error::new(ErrorKind::Invalid, e))
    });
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) use native::Worker;

#[cfg(not(target_arch = "wasm32"))]
mod native {
    use super::{Arc, BTreeMap, Mutex, lock};
    use std::collections::{BTreeSet, VecDeque};
    use std::sync::Condvar;

    struct Queue<K, S, M> {
        /// The next to be made first.
        waiting: VecDeque<(K, S)>,
        making: Option<K>,
        done: BTreeMap<K, M>,
        stop: bool,
    }

    struct Desk<K, S, M> {
        queue: Mutex<Queue<K, S, M>>,
        /// Something was asked for, or made.
        turn: Condvar,
    }

    /// A thread that makes an `M` of each key and its source, one at a
    /// time, its parallel stages on `og_lanes::background`; it ends with
    /// the engine, after the one it is on.
    pub(crate) struct Worker<K, S, M>(Arc<Desk<K, S, M>>);

    impl<K, S, M> Drop for Worker<K, S, M> {
        fn drop(&mut self) {
            lock(&self.0.queue).stop = true;
            self.0.turn.notify_all();
        }
    }

    impl<K, S, M> Worker<K, S, M>
    where
        K: super::Key,
        S: Clone + Send + Sync + 'static,
        M: Send + 'static,
    {
        /// `start` answers what makes one, on the thread itself.
        pub fn new<F: FnMut(K, &S) -> M + Send>(
            name: &str,
            start: impl FnOnce() -> F + Send + 'static,
        ) -> Self {
            let desk = Arc::new(Desk {
                queue: Mutex::new(Queue {
                    waiting: VecDeque::new(),
                    making: None,
                    done: BTreeMap::new(),
                    stop: false,
                }),
                turn: Condvar::new(),
            });
            let here = desk.clone();
            std::thread::Builder::new()
                .name(name.into())
                .spawn(move || {
                    let mut make = start();
                    loop {
                        let (key, source) = {
                            let mut q = lock(&here.queue);
                            loop {
                                if q.stop {
                                    return;
                                }
                                if let Some(job) = q.waiting.pop_front() {
                                    q.making = Some(job.0);
                                    break job;
                                }
                                q = here.turn.wait(q).unwrap_or_else(|e| e.into_inner());
                            }
                        };
                        let made = og_lanes::background(|| make(key, &source));
                        drop(source);
                        {
                            let mut q = lock(&here.queue);
                            q.making = None;
                            q.done.insert(key, made);
                        }
                        here.turn.notify_all();
                    }
                })
                .expect("a thread");
            Worker(desk)
        }

        pub fn ask(&self, key: K, source: &S) {
            let mut q = lock(&self.0.queue);
            if q.making == Some(key)
                || q.done.contains_key(&key)
                || q.waiting.iter().any(|(k, _)| *k == key)
            {
                return;
            }
            q.waiting.push_back((key, source.clone()));
            drop(q);
            self.0.turn.notify_all();
        }

        pub fn take(&self) -> BTreeMap<K, M> {
            std::mem::take(&mut lock(&self.0.queue).done)
        }

        /// `key`, asked for and not taken: made next, and waited for.
        pub fn wait(&self, key: K) -> M {
            let mut q = lock(&self.0.queue);
            if let Some(at) = q.waiting.iter().position(|(k, _)| *k == key) {
                let job = q.waiting.remove(at).expect("just found");
                q.waiting.push_front(job);
            }
            loop {
                if let Some(made) = q.done.remove(&key) {
                    return made;
                }
                q = self.0.turn.wait(q).unwrap_or_else(|e| e.into_inner());
            }
        }

        pub fn order(&self, nearest: &[K]) {
            let rank = |k: &K| nearest.iter().position(|n| n == k);
            let mut q = lock(&self.0.queue);
            // The others keep their places among these.
            let mut own: Vec<_> = (q.waiting.iter())
                .filter(|(k, _)| rank(k).is_some())
                .cloned()
                .collect();
            own.sort_by_key(|(k, _)| rank(k));
            let mut own = own.into_iter();
            for job in &mut q.waiting {
                if rank(&job.0).is_some() {
                    *job = own.next().expect("as many as were taken");
                }
            }
        }

        pub fn retain(&self, asked: &BTreeSet<K>) {
            lock(&self.0.queue)
                .waiting
                .retain(|(k, _)| asked.contains(k));
        }
    }
}
