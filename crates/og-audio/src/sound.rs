//! Sounds the mixer plays: a bank of generational handles over QOA files,
//! Opus sounds (or 16-bit PCM) and the blocks decoded from them: a QOA
//! frame (5120 samples per channel) or an Opus block (23,040 at 48 kHz,
//! `opus.rs`), each decoding on its own to the same samples.
//!
//! Nothing is decoded at insert. A QOA file is indexed (its frame table)
//! and its QOA frames (5120 samples per channel, independent of each
//! other) are decoded beside the tick into the sound's frame cache
//! (`decode.rs`): every frame of a short sound, which stays decoded, and
//! the first frame of a long one; then whatever the tick's decode-ahead
//! plans from the playheads. A voice reads the cache, two frames at a
//! time, and decodes a frame nobody has decoded yet itself (a miss), to
//! the same samples, so the mix never depends on when the helper ran.
//!
//! A sound cooked in chunks (`sound { stream true }`, or a long one) is
//! not resident whole: the bank holds its first chunk and whichever others
//! the host put there ([`SoundBank::put_chunk`]), as [`chunks_wanted`]
//! asks for them from the playheads, and drops the rest
//! ([`SoundBank::keep_chunks`]). A QOA frame is self-contained, so a
//! chunk's frames decode exactly as the same frames of the whole file.

use crate::decode::Decoding;
use crate::live_synth::{LiveSynth, LiveSynthDesc, SynthVoice};
use crate::{opus, qoa};
use og_core::IdMap;
use og_core::{Error, ErrorKind, Handle, Pool, Result};
use std::collections::BTreeSet;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock, RwLock};

/// Samples per channel in a full QOA frame.
pub const QOA_FRAME_LEN: u64 = 5120;
const QOA_MAGIC: u32 = 0x716f_6166;

/// How a sound is held.
enum Storage {
    /// Interleaved PCM, `frames * channels` samples (`insert_pcm`).
    Resident(Vec<i16>),
    /// The QOA file and the byte range of each of its frames, decoded into
    /// the sound's frame cache.
    Qoa {
        qoa: Vec<u8>,
        frames: Vec<(usize, usize)>,
    },
    /// No samples: a streamed asset's stand-in until its group loads (the
    /// same rate and length, so the tick side times it the same). The cell
    /// receives the real sound when it arrives, and voices already playing
    /// the stand-in switch to it at the frame they are on.
    Silent(Arc<OnceLock<Arc<SoundData>>>),
    /// Cooked in chunks of `per_chunk` QOA frames: the first always
    /// resident, the others while the host keeps them there.
    Chunked(Chunked),
    /// An Opus sound (`opus.rs`) and the byte range of each of its blocks,
    /// decoded into the sound's frame cache like a QOA file's frames.
    Opus {
        bytes: Vec<u8>,
        blocks: Vec<(usize, usize)>,
    },
    /// Live lock-free PCM stream (`rtrb` SPSC ring) for streaming TTS / voice.
    Stream(Arc<StreamBuffer>),
    /// A live synth: no samples, each voice makes its own as it plays.
    Synth(Arc<LiveSynth>),
}

/// A live PCM stream as its sound holds it: the ring's consumer half,
/// claimed once by its voice's [`Reader`], and what each side knows of it.
pub(crate) struct StreamBuffer {
    consumer: Mutex<Option<rtrb::Consumer<f32>>>,
    /// The game finished it: no more is pushed. The tick's side reads it.
    closed: AtomicBool,
    /// Finished, and every frame pushed is in the ring: the mixer's voice
    /// ends once the ring is empty.
    complete: AtomicBool,
    /// Every frame pushed, whether or not the ring had room for it yet.
    pushed_frames: AtomicU64,
    channels: usize,
}

/// What a decoder beside the tick decodes for one block of a sound.
pub(crate) enum BlockFile {
    /// A one-frame QOA file.
    Qoa(Vec<u8>),
    /// An Opus block's packets, and its samples per channel.
    Opus {
        bytes: Vec<u8>,
        channels: usize,
        len: u64,
    },
}

impl BlockFile {
    /// Decodes it: interleaved samples.
    pub(crate) fn decode(&self) -> Option<Vec<i16>> {
        match self {
            BlockFile::Qoa(file) => qoa::decode(file).ok().map(|d| d.samples),
            BlockFile::Opus {
                bytes,
                channels,
                len,
            } => opus::decode_block(bytes, *channels, *len).ok(),
        }
    }
}

/// An Opus block's raw packet slice: borrowed directly from an in-memory Opus
/// sound or backed by a resident chunk.
pub(crate) enum OpusBlock<'a> {
    Borrowed(&'a [u8]),
    Chunked {
        chunk: Arc<Chunk>,
        range: std::ops::Range<usize>,
    },
}

impl OpusBlock<'_> {
    pub(crate) fn as_slice(&self) -> &[u8] {
        match self {
            OpusBlock::Borrowed(slice) => slice,
            OpusBlock::Chunked { chunk, range } => &chunk.bytes[range.clone()],
        }
    }
}

/// The QOA frames or Opus blocks of one chunk: its bytes and each block's byte range.
pub(crate) struct Chunk {
    bytes: Vec<u8>,
    frames: Vec<(usize, usize)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ChunkCodec {
    Qoa,
    Opus,
}

/// Reads chunk `n` of a chunked sound (its QOA frames or Opus blocks), or None.
pub type ChunkLoader = Arc<dyn Fn(u32) -> Option<Vec<u8>> + Send + Sync>;

struct Chunked {
    codec: ChunkCodec,
    /// QOA frames or Opus blocks per chunk (the last chunk may hold fewer).
    per_chunk: usize,
    count: usize,
    /// Slot 0 is always the first chunk.
    slots: RwLock<Vec<Option<Arc<Chunk>>>>,
    loader: RwLock<Option<ChunkLoader>>,
}

impl Chunked {
    fn chunk(&self, c: usize) -> Option<Arc<Chunk>> {
        self.slots
            .read()
            .expect("chunk lock")
            .get(c)
            .cloned()
            .flatten()
    }

    fn try_chunk(&self, c: usize) -> Option<Arc<Chunk>> {
        self.slots.try_read().ok()?.get(c).cloned().flatten()
    }
}

/// The decoded blocks (QOA frames, Opus blocks) of a QOA, chunked or Opus
/// sound.
pub(crate) struct FrameCache {
    /// Per block, its interleaved samples once decoded.
    pub(crate) slots: Mutex<Vec<Option<Arc<[i16]>>>>,
    /// Every frame stays once decoded (a short sound, as one decoded at
    /// insert used to); otherwise only the first does, and the others while
    /// the decode-ahead wants them.
    pub(crate) pinned: bool,
    /// The bank's decoding (its queue and counters).
    pub(crate) decoding: Arc<Decoding>,
}

impl FrameCache {
    pub(crate) fn get(&self, k: usize) -> Option<Arc<[i16]>> {
        self.slots
            .lock()
            .expect("frame cache")
            .get(k)
            .cloned()
            .flatten()
    }

    /// Non-blocking cache lookup for RT audio callbacks. Returns `None` on
    /// contention or miss so the RT thread never blocks.
    pub(crate) fn try_get(&self, k: usize) -> Option<Arc<[i16]>> {
        self.slots.try_lock().ok()?.get(k).cloned().flatten()
    }

    /// Whether frame `k` stays decoded for good.
    pub(crate) fn pins(&self, k: usize) -> bool {
        self.pinned || k == 0
    }

    pub(crate) fn put(&self, k: usize, samples: Arc<[i16]>) {
        if let Some(slot) = self
            .slots
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get_mut(k)
        {
            *slot = Some(samples);
        }
    }

    pub(crate) fn evict(&self, k: usize) {
        if !self.pins(k)
            && let Some(slot) = self
                .slots
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .get_mut(k)
        {
            *slot = None;
        }
    }

    fn bytes(&self) -> usize {
        self.slots
            .lock()
            .expect("frame cache")
            .iter()
            .flatten()
            .map(|s| s.len() * 2)
            .sum()
    }
}

/// A sound in the bank.
pub struct SoundData {
    /// Where it came from (the asset id).
    pub id: String,
    pub sample_rate: u32,
    /// Channels in the source; the mixer reads the first two.
    pub channels: usize,
    /// Samples per channel.
    pub frames: u64,
    storage: Storage,
    /// Decoded QOA frames (a QOA or chunked sound).
    pub(crate) cache: Option<FrameCache>,
}

impl std::fmt::Debug for SoundData {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SoundData")
            .field("id", &self.id)
            .field("sample_rate", &self.sample_rate)
            .field("channels", &self.channels)
            .field("frames", &self.frames)
            .field("streamed", &self.streamed())
            .finish()
    }
}

impl SoundData {
    /// Whether it streams: a long QOA, chunked or Opus sound, whose blocks
    /// are decoded as the playheads near them and dropped behind them (a
    /// short one's stay decoded once decoded).
    pub fn streamed(&self) -> bool {
        match &self.storage {
            Storage::Qoa { .. } | Storage::Opus { .. } => {
                self.cache.as_ref().is_some_and(|c| !c.pinned)
            }
            Storage::Chunked(_) | Storage::Stream(_) => true,
            _ => false,
        }
    }

    /// Whether this sound is a live lock-free `rtrb` PCM stream.
    pub fn is_live_stream(&self) -> bool {
        matches!(self.storage, Storage::Stream(_))
    }

    /// The live synth this sound is.
    pub fn live_synth(&self) -> Option<&Arc<LiveSynth>> {
        match &self.storage {
            Storage::Synth(synth) => Some(synth),
            _ => None,
        }
    }

    /// Whether a live stream is finished and all of it is in its ring: what
    /// the ring still holds is the last of it.
    pub fn stream_complete(&self) -> bool {
        match &self.storage {
            Storage::Stream(s) => s.complete.load(Ordering::Acquire),
            _ => false,
        }
    }

    /// Whether it is an Opus sound (whole or chunked).
    pub fn is_opus(&self) -> bool {
        matches!(
            self.storage,
            Storage::Opus { .. }
                | Storage::Chunked(Chunked {
                    codec: ChunkCodec::Opus,
                    ..
                })
        )
    }

    /// Samples per channel in one of its blocks: a QOA frame's 5120, an
    /// Opus block's 23,040.
    pub fn block_len(&self) -> u64 {
        match &self.storage {
            Storage::Opus { .. } => opus::BLOCK_FRAMES,
            Storage::Chunked(c) if c.codec == ChunkCodec::Opus => opus::BLOCK_FRAMES,
            _ => QOA_FRAME_LEN,
        }
    }

    /// Blocks in the sound (QOA frames or Opus blocks; 0 for PCM or a
    /// silent stand-in).
    pub(crate) fn blocks(&self) -> usize {
        match &self.storage {
            Storage::Qoa { .. } | Storage::Chunked(_) | Storage::Opus { .. } => {
                self.frames.div_ceil(self.block_len()) as usize
            }
            _ => 0,
        }
    }

    /// For a chunked sound: sample frames per chunk and the chunk count.
    pub fn chunking(&self) -> Option<(u64, u32)> {
        match &self.storage {
            Storage::Chunked(c) => Some((c.per_chunk as u64 * self.block_len(), c.count as u32)),
            _ => None,
        }
    }

    /// The chunks a chunked sound holds now (ascending; the first always).
    pub fn resident_chunks(&self) -> Vec<u32> {
        match &self.storage {
            Storage::Chunked(c) => c
                .slots
                .read()
                .expect("chunk lock")
                .iter()
                .enumerate()
                .filter(|(_, s)| s.is_some())
                .map(|(i, _)| i as u32)
                .collect(),
            _ => Vec::new(),
        }
    }

    /// Bytes its samples take in memory now: PCM, a QOA sound's file, a
    /// chunked sound's resident chunks, and the QOA frames decoded from
    /// them.
    pub fn resident_bytes(&self) -> usize {
        let held = match &self.storage {
            Storage::Resident(s) => s.len() * 2,
            Storage::Qoa { qoa, .. } => qoa.len(),
            Storage::Opus { bytes, .. } => bytes.len(),
            Storage::Silent(_) | Storage::Stream(_) | Storage::Synth(_) => 0,
            Storage::Chunked(c) => c
                .slots
                .read()
                .expect("chunk lock")
                .iter()
                .flatten()
                .map(|k| k.bytes.len())
                .sum(),
        };
        held + self.cache.as_ref().map_or(0, FrameCache::bytes)
    }

    /// Length in seconds.
    pub fn duration(&self) -> f64 {
        self.frames as f64 / f64::from(self.sample_rate.max(1))
    }

    /// Block `k` as a decoder beside the tick takes it (a one-frame QOA
    /// file, an Opus block's packets); None when its chunk is not resident
    /// (nor read by its loader).
    pub(crate) fn frame_file(&self, k: usize) -> Option<BlockFile> {
        let chunk;
        let (qoa, &(offset, size)) = match &self.storage {
            Storage::Qoa { qoa, frames } => (qoa, frames.get(k)?),
            Storage::Chunked(c) if c.codec == ChunkCodec::Opus => {
                let at = k / c.per_chunk;
                chunk = c.chunk(at).or_else(|| self.load_chunk(c, at))?;
                let &(a, b) = chunk.frames.get(k % c.per_chunk)?;
                return Some(BlockFile::Opus {
                    bytes: chunk.bytes[a..b].to_vec(),
                    channels: self.channels,
                    len: self.frame_len(k),
                });
            }
            Storage::Chunked(c) => {
                let at = k / c.per_chunk;
                chunk = c.chunk(at).or_else(|| self.load_chunk(c, at))?;
                (&chunk.bytes, chunk.frames.get(k % c.per_chunk)?)
            }
            Storage::Opus { bytes, blocks } => {
                let &(a, b) = blocks.get(k)?;
                return Some(BlockFile::Opus {
                    bytes: bytes[a..b].to_vec(),
                    channels: self.channels,
                    len: self.frame_len(k),
                });
            }
            _ => return None,
        };
        Some(BlockFile::Qoa(
            self.one_frame_file(k, &qoa[offset..offset + size]),
        ))
    }

    /// An Opus sound's block `k`: its packets and samples per channel.
    pub(crate) fn opus_block(&self, k: usize) -> Option<(OpusBlock<'_>, u64)> {
        match &self.storage {
            Storage::Opus { bytes, blocks } => {
                let &(a, b) = blocks.get(k)?;
                Some((OpusBlock::Borrowed(&bytes[a..b]), self.frame_len(k)))
            }
            Storage::Chunked(c) if c.codec == ChunkCodec::Opus => {
                let at = k / c.per_chunk;
                let chunk = c.chunk(at).or_else(|| self.load_chunk(c, at))?;
                let &(a, b) = chunk.frames.get(k % c.per_chunk)?;
                Some((OpusBlock::Chunked { chunk, range: a..b }, self.frame_len(k)))
            }
            _ => None,
        }
    }

    /// Samples per channel in block `k`.
    pub(crate) fn frame_len(&self, k: usize) -> u64 {
        let n = self.block_len();
        (self.frames.saturating_sub(k as u64 * n)).min(n)
    }

    /// A QOA frame is self-contained (its own LMS state), so one frame
    /// behind a file header is a valid QOA file of its length.
    fn one_frame_file(&self, k: usize, frame: &[u8]) -> Vec<u8> {
        let len = self.frame_len(k) as u32;
        let mut file = Vec::with_capacity(8 + frame.len());
        file.extend_from_slice(&QOA_MAGIC.to_be_bytes());
        file.extend_from_slice(&len.to_be_bytes());
        file.extend_from_slice(frame);
        file
    }

    /// Decodes block `k` off the real-time audio thread (running `ChunkLoader`
    /// and QOA/Opus codecs safely on the background worker) and populates the
    /// sound's frame cache.
    pub(crate) fn decode_block_off_rt(&self, k: usize) -> Option<Arc<[i16]>> {
        if let Some(hit) = self.cache.as_ref().and_then(|c| c.get(k)) {
            return Some(hit);
        }
        let mut held = Vec::new();
        let decoded: Arc<[i16]> = self.decode_frame(k, &mut held)?.into();
        if let Some(cache) = &self.cache {
            cache.put(k, decoded.clone());
        }
        Some(decoded)
    }

    /// Decodes block `k` (interleaved samples) where it is read; None when
    /// it is not resident (a chunk the host has not put there yet).
    fn decode_frame(&self, k: usize, held: &mut Vec<(usize, Arc<Chunk>)>) -> Option<Vec<i16>> {
        let chunk;
        let (qoa, &(offset, size)) = match &self.storage {
            Storage::Opus { .. } => {
                let (block, len) = self.opus_block(k)?;
                return opus::decode_block(block.as_slice(), self.channels, len).ok();
            }
            Storage::Qoa { qoa, frames } => (qoa, frames.get(k)?),
            Storage::Chunked(c) => {
                let at = k / c.per_chunk;
                chunk = match held.first() {
                    Some(h) if h.0 == at => h.1.clone(),
                    _ => {
                        // Entering a chunk: hold it and the next one (when
                        // resident), so a voice fading out after its
                        // playhead is gone keeps its samples while the
                        // bank drops them.
                        let this = match held.iter().find(|h| h.0 == at) {
                            Some(h) => h.1.clone(),
                            None => match c.chunk(at) {
                                Some(x) => x,
                                None => self.load_chunk(c, at)?,
                            },
                        };
                        held.clear();
                        held.push((at, this.clone()));
                        if let Some(next) = c.chunk(at + 1) {
                            held.push((at + 1, next));
                        }
                        this
                    }
                };
                if c.codec == ChunkCodec::Opus {
                    let &(a, b) = chunk.frames.get(k % c.per_chunk)?;
                    return opus::decode_block(
                        &chunk.bytes[a..b],
                        self.channels,
                        self.frame_len(k),
                    )
                    .ok();
                }
                (&chunk.bytes, chunk.frames.get(k % c.per_chunk)?)
            }
            _ => return None,
        };
        let file = self.one_frame_file(k, &qoa[offset..offset + size]);
        qoa::decode(&file).ok().map(|d| d.samples)
    }
}

impl SoundData {
    /// Chunk `k` of a chunked sound from its QOA frames or Opus blocks,
    /// checked against the sound's shape.
    fn make_chunk(&self, c: &Chunked, k: usize, frames: Vec<u8>) -> Result<Arc<Chunk>> {
        if k >= c.count {
            return Err(invalid(&self.id, format!("chunk {k} of {}", c.count)));
        }
        if c.codec == ChunkCodec::Opus {
            let total_blocks = opus::block_count(self.frames);
            let first = k * c.per_chunk;
            let expected = c.per_chunk.min(total_blocks.saturating_sub(first));
            let index = opus::index_chunk(&frames, expected)
                .map_err(|e| invalid(&self.id, format!("chunk {k}: {e}")))?;
            return Ok(Arc::new(Chunk {
                bytes: frames,
                frames: index,
            }));
        }
        let start = (k * c.per_chunk) as u64 * QOA_FRAME_LEN;
        let samples = (c.per_chunk as u64 * QOA_FRAME_LEN).min(self.frames - start);
        let (channels, rate, index) = index_frames(&frames, 0, samples, self.frames - start)
            .map_err(|e| invalid(&self.id, format!("chunk {k}: {e}")))?;
        if index.last().is_none_or(|&(o, n)| o + n != frames.len()) {
            return Err(invalid(
                &self.id,
                format!("chunk {k}: bytes past its frames"),
            ));
        }
        if (channels, rate) != (self.channels, self.sample_rate) {
            return Err(invalid(
                &self.id,
                format!(
                    "chunk {k} is {rate} Hz x{channels}, the sound {} Hz x{}",
                    self.sample_rate, self.channels
                ),
            ));
        }
        Ok(Arc::new(Chunk {
            bytes: frames,
            frames: index,
        }))
    }

    /// A missing chunk read through the sound's loader, and kept.
    fn load_chunk(&self, c: &Chunked, k: usize) -> Option<Arc<Chunk>> {
        let loader = c.loader.read().unwrap_or_else(|e| e.into_inner()).clone()?;
        let made = self.make_chunk(c, k, loader(k as u32)?).ok()?;
        c.slots.write().unwrap_or_else(|e| e.into_inner())[k] = Some(made.clone());
        Some(made)
    }
}

/// A QOA file's frame table: channels, rate, samples per channel, and
/// (byte offset, byte size) per frame.
type QoaIndex = (usize, u32, u64, Vec<(usize, usize)>);

/// Indexes a QOA file's frames from their headers, checking each the way
/// the decoder will.
fn index_qoa(bytes: &[u8]) -> std::result::Result<QoaIndex, String> {
    let total = qoa_header(bytes)?;
    let (channels, rate, frames) = index_frames(bytes, 8, total, total)?;
    Ok((channels, rate, total, frames))
}

/// The samples per channel a QOA file's header declares.
fn qoa_header(bytes: &[u8]) -> std::result::Result<u64, String> {
    let header = bytes
        .get(0..8)
        .map(|b| u64::from_be_bytes(b.try_into().expect("8 bytes")))
        .ok_or("malformed QOA: no header")?;
    if (header >> 32) as u32 != QOA_MAGIC {
        return Err("malformed QOA: wrong magic".into());
    }
    Ok(header & 0xffff_ffff)
}

/// Channels, rate, and (byte offset, byte size) per frame.
type FrameIndex = (usize, u32, Vec<(usize, usize)>);

/// Indexes the QOA frames from byte `pos` that hold `samples` samples per
/// channel, of a file of `total` (a short frame only as the file's last).
fn index_frames(
    bytes: &[u8],
    mut pos: usize,
    samples: u64,
    total: u64,
) -> std::result::Result<FrameIndex, String> {
    let be64 = |at: usize| -> Option<u64> {
        Some(u64::from_be_bytes(bytes.get(at..at + 8)?.try_into().ok()?))
    };
    let mut seen = 0u64;
    let (mut channels, mut rate) = (0usize, 0u32);
    let mut frames = Vec::new();
    while seen < samples {
        let fh = be64(pos).ok_or("malformed QOA: truncated frame header")?;
        let ch = (fh >> 56) as usize;
        let fr = ((fh >> 32) & 0xff_ffff) as u32;
        let len = (fh >> 16) & 0xffff;
        let size = (fh & 0xffff) as usize;
        if ch == 0 || ch > qoa::MAX_CHANNELS || len == 0 || len > QOA_FRAME_LEN {
            return Err("malformed QOA: invalid frame header".into());
        }
        if channels == 0 {
            (channels, rate) = (ch, fr);
        } else if ch != channels || fr != rate {
            return Err("malformed QOA: channel count or rate changes between frames".into());
        }
        let slices = (len as usize).div_ceil(20);
        if size != 8 + 16 * ch + 8 * slices * ch || pos + size > bytes.len() {
            return Err("malformed QOA: frame size does not match its header".into());
        }
        if seen + len < samples && len != QOA_FRAME_LEN {
            return Err("malformed QOA: a short frame before the last".into());
        }
        frames.push((pos, size));
        pos += size;
        seen += len;
    }
    if channels == 0 {
        return Err("malformed QOA: no frames".into());
    }
    if seen != samples || (samples < total && !samples.is_multiple_of(QOA_FRAME_LEN)) {
        return Err(format!(
            "malformed QOA: frames of {seen} samples where {samples} were expected"
        ));
    }
    Ok((channels, rate, frames))
}

fn invalid(id: &str, reason: impl std::fmt::Display) -> Error {
    Error::new(ErrorKind::Invalid, format!("sound '{id}': {reason}"))
}

/// A live PCM stream on the side that pushes it: the ring's producer half,
/// what its sound holds, and the samples pushed that the ring had no room
/// for yet, oldest first.
struct LiveStream {
    prod: rtrb::Producer<f32>,
    buf: Arc<StreamBuffer>,
    waiting: std::collections::VecDeque<f32>,
}

impl LiveStream {
    /// Moves what waits into the ring, as much as it has room for; a
    /// finished stream with nothing left waiting is complete. Answers
    /// whether it is.
    fn hand(&mut self) -> bool {
        while let Some(&s) = self.waiting.front() {
            if self.prod.push(s).is_err() {
                break;
            }
            self.waiting.pop_front();
        }
        let complete = self.waiting.is_empty() && self.buf.closed.load(Ordering::Acquire);
        if complete {
            self.buf.complete.store(true, Ordering::Release);
        }
        complete
    }
}

struct Bank {
    pool: Pool<Arc<SoundData>>,
    resident_seconds: f64,
    decoding: Arc<Decoding>,
    /// Active live PCM streams (`create_stream` / `push_stream`), by handle.
    streams: Mutex<IdMap<u64, LiveStream>>,
}

impl Drop for Bank {
    fn drop(&mut self) {
        // The last clone of the bank is gone: its decode thread ends.
        self.decoding.close();
    }
}

/// The sounds of one engine, shared by its tick system (lengths and rates)
/// and its mixer (samples). Cloning shares the bank.
#[derive(Clone)]
pub struct SoundBank {
    inner: Arc<RwLock<Bank>>,
}

impl Default for SoundBank {
    fn default() -> Self {
        SoundBank::new()
    }
}

impl std::fmt::Debug for SoundBank {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "SoundBank({} sounds)", self.len())
    }
}

/// Sounds up to this long stay decoded once decoded (every frame is queued
/// for the decoder at insert); longer ones stream.
pub const DEFAULT_RESIDENT_SECONDS: f64 = 6.0;

impl SoundBank {
    pub fn new() -> SoundBank {
        SoundBank::with_resident_seconds(DEFAULT_RESIDENT_SECONDS)
    }

    /// A bank that keeps sounds up to `seconds` long decoded whole and
    /// streams the rest (0 streams everything).
    pub fn with_resident_seconds(seconds: f64) -> SoundBank {
        SoundBank {
            inner: Arc::new(RwLock::new(Bank {
                pool: Pool::new(),
                resident_seconds: seconds.max(0.0),
                decoding: Arc::new(Decoding::default()),
                streams: Mutex::new(IdMap::new()),
            })),
        }
    }

    /// The bank's decoding: its queue, its in-flight jobs and counters.
    pub(crate) fn decoding(&self) -> Arc<Decoding> {
        self.inner
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .decoding
            .clone()
    }

    /// A frame cache for a sound of `frames` samples in blocks of `block`.
    fn cache(&self, frames: u64, block: u64, pinned: bool) -> Option<FrameCache> {
        Some(FrameCache {
            slots: Mutex::new(vec![None; frames.div_ceil(block) as usize]),
            pinned,
            decoding: self.decoding(),
        })
    }

    fn put(&self, data: SoundData) -> u64 {
        let data = Arc::new(data);
        let handle = {
            let mut bank = self.inner.write().unwrap_or_else(|e| e.into_inner());
            bank.pool.insert(data.clone()).to_bits()
        };
        self.decoding().pin(&data);
        handle
    }

    /// Adds a QOA file: a cooked sound's `qoa` section
    /// (`og_cook::runtime::CookedSound { id, qoa, .. }` →
    /// `insert_qoa(&cooked.id, &cooked.qoa)`). Returns its handle (never 0).
    pub fn insert_qoa(&self, id: &str, bytes: &[u8]) -> Result<u64> {
        let data = self.decode_qoa(id, bytes)?;
        Ok(self.put(data))
    }

    /// A silent sound of a given shape (a streamed sound before its group
    /// is resident): voices play it as silence and the tick side reads the
    /// same rate and length the real one has.
    pub fn insert_silent(
        &self,
        id: &str,
        sample_rate: u32,
        channels: usize,
        frames: u64,
    ) -> Result<u64> {
        if channels == 0 || sample_rate == 0 {
            return Err(invalid(id, "needs 1+ channels and a rate"));
        }
        Ok(self.put(SoundData {
            id: id.to_string(),
            sample_rate,
            channels,
            frames,
            storage: Storage::Silent(Arc::default()),
            cache: None,
        }))
    }

    /// Puts a QOA file's samples behind an existing handle (its group
    /// loaded). The file must have the handle's rate, channels and length,
    /// so nothing the tick side reads changes; voices playing the silent
    /// stand-in continue with the real samples from where they are. False
    /// for a handle not in the bank.
    pub fn replace_qoa(&self, handle: u64, id: &str, bytes: &[u8]) -> Result<bool> {
        let Some(old) = self.get(handle) else {
            return Ok(false);
        };
        let data = self.decode_qoa(id, bytes)?;
        if (data.sample_rate, data.channels, data.frames)
            != (old.sample_rate, old.channels, old.frames)
        {
            return Err(invalid(
                id,
                format!(
                    "{} Hz x{} for {} frames replaces {} Hz x{} for {}",
                    data.sample_rate,
                    data.channels,
                    data.frames,
                    old.sample_rate,
                    old.channels,
                    old.frames
                ),
            ));
        }
        let data = Arc::new(data);
        if let Storage::Silent(cell) = &old.storage {
            let _ = cell.set(data.clone());
        }
        Ok(self.swap(handle, data))
    }

    /// Makes a sound silent again, keeping its handle and shape (its group
    /// unloaded); voices already playing it finish with its samples. False
    /// for a handle not in the bank.
    pub fn silence(&self, handle: u64) -> bool {
        let Some(old) = self.get(handle) else {
            return false;
        };
        self.swap(
            handle,
            Arc::new(SoundData {
                id: old.id.clone(),
                sample_rate: old.sample_rate,
                channels: old.channels,
                frames: old.frames,
                storage: Storage::Silent(Arc::default()),
                cache: None,
            }),
        )
    }

    fn swap(&self, handle: u64, data: Arc<SoundData>) -> bool {
        let swapped = {
            let mut bank = self.inner.write().unwrap_or_else(|e| e.into_inner());
            match bank.pool.get_mut(Handle::from_bits(handle)) {
                Ok(slot) => {
                    *slot = data.clone();
                    true
                }
                Err(_) => false,
            }
        };
        if swapped {
            self.decoding().pin(&data);
        }
        swapped
    }

    /// Whether a handle's sound has samples (not a silent stand-in).
    pub fn audible(&self, handle: u64) -> bool {
        self.get(handle)
            .is_some_and(|s| !matches!(s.storage, Storage::Silent(_)))
    }

    /// A QOA file indexed, not decoded: its frames are checked against
    /// their headers here (as the decoder will read them) and decoded beside
    /// the tick (`decode.rs`).
    fn decode_qoa(&self, id: &str, bytes: &[u8]) -> Result<SoundData> {
        let (channels, sample_rate, frames, index) =
            index_qoa(bytes).map_err(|e| invalid(id, e))?;
        if sample_rate == 0 {
            return Err(invalid(id, "sample rate 0"));
        }
        let resident_seconds = self
            .inner
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .resident_seconds;
        let pinned = frames as f64 <= resident_seconds * f64::from(sample_rate);
        Ok(SoundData {
            id: id.to_string(),
            sample_rate,
            channels,
            frames,
            storage: Storage::Qoa {
                qoa: bytes.to_vec(),
                frames: index,
            },
            cache: self.cache(frames, QOA_FRAME_LEN, pinned),
        })
    }

    /// Adds an Opus sound: a cooked sound's `opus` section
    /// (`og_bundle::opus`). Indexed, not decoded: its blocks are decoded
    /// beside the tick as QOA frames are. Returns its handle (never 0).
    pub fn insert_opus(&self, id: &str, bytes: &[u8]) -> Result<u64> {
        let data = self.opus_data(id, bytes)?;
        Ok(self.put(data))
    }

    /// Puts an Opus sound behind an existing handle (its streaming group
    /// loaded), as [`SoundBank::replace_qoa`] does a QOA file. False for a
    /// handle not in the bank.
    pub fn replace_opus(&self, handle: u64, id: &str, bytes: &[u8]) -> Result<bool> {
        let Some(old) = self.get(handle) else {
            return Ok(false);
        };
        let data = self.opus_data(id, bytes)?;
        if (data.sample_rate, data.channels, data.frames)
            != (old.sample_rate, old.channels, old.frames)
        {
            return Err(invalid(
                id,
                format!(
                    "{} Hz x{} for {} frames replaces {} Hz x{} for {}",
                    data.sample_rate,
                    data.channels,
                    data.frames,
                    old.sample_rate,
                    old.channels,
                    old.frames
                ),
            ));
        }
        let data = Arc::new(data);
        if let Storage::Silent(cell) = &old.storage {
            let _ = cell.set(data.clone());
        }
        Ok(self.swap(handle, data))
    }

    fn opus_data(&self, id: &str, bytes: &[u8]) -> Result<SoundData> {
        let ix = opus::index(bytes).map_err(|e| invalid(id, e))?;
        let resident_seconds = self
            .inner
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .resident_seconds;
        let pinned = ix.frames as f64 <= resident_seconds * f64::from(opus::RATE);
        Ok(SoundData {
            id: id.to_string(),
            sample_rate: opus::RATE,
            channels: ix.channels,
            frames: ix.frames,
            cache: self.cache(ix.frames, opus::BLOCK_FRAMES, pinned),
            storage: Storage::Opus {
                bytes: bytes.to_vec(),
                blocks: ix.blocks,
            },
        })
    }

    /// Adds interleaved 16-bit PCM, always resident (generated tones, tests).
    pub fn insert_pcm(
        &self,
        id: &str,
        sample_rate: u32,
        channels: usize,
        samples: &[i16],
    ) -> Result<u64> {
        if channels == 0 || sample_rate == 0 || !samples.len().is_multiple_of(channels) {
            return Err(invalid(id, "needs 1+ channels, a rate and whole frames"));
        }
        Ok(self.put(SoundData {
            id: id.to_string(),
            sample_rate,
            channels,
            frames: (samples.len() / channels) as u64,
            storage: Storage::Resident(samples.to_vec()),
            cache: None,
        }))
    }

    /// Adds a sound cooked in chunks of `per_chunk` QOA frames (`count`
    /// chunks): `head` is a QOA file whose header declares the whole
    /// sound's length, followed by the first chunk's frames only. The
    /// other chunks arrive with [`SoundBank::put_chunk`]; until one does,
    /// its frames play as silence. Returns its handle (never 0).
    pub fn insert_chunked(&self, id: &str, head: &[u8], per_chunk: u32, count: u32) -> Result<u64> {
        let data = self.chunked_data(id, head, per_chunk, count)?;
        Ok(self.put(data))
    }

    /// Puts a sound cooked in chunks behind an existing handle (its
    /// streaming group loaded), as [`SoundBank::insert_chunked`] makes one:
    /// the head must have the handle's rate, channels and length, and
    /// voices playing the silent stand-in go on with its chunks from where
    /// they are, the ones not resident yet as silence until the host puts
    /// them ([`SoundBank::keep_chunks`] asks for them from now on). False
    /// for a handle not in the bank.
    pub fn replace_chunked(
        &self,
        handle: u64,
        id: &str,
        head: &[u8],
        per_chunk: u32,
        count: u32,
    ) -> Result<bool> {
        let Some(old) = self.get(handle) else {
            return Ok(false);
        };
        let data = self.chunked_data(id, head, per_chunk, count)?;
        if (data.sample_rate, data.channels, data.frames)
            != (old.sample_rate, old.channels, old.frames)
        {
            return Err(invalid(
                id,
                format!(
                    "{} Hz x{} for {} frames replaces {} Hz x{} for {}",
                    data.sample_rate,
                    data.channels,
                    data.frames,
                    old.sample_rate,
                    old.channels,
                    old.frames
                ),
            ));
        }
        let data = Arc::new(data);
        if let Storage::Silent(cell) = &old.storage {
            let _ = cell.set(data.clone());
        }
        Ok(self.swap(handle, data))
    }

    fn chunked_data(&self, id: &str, head: &[u8], per_chunk: u32, count: u32) -> Result<SoundData> {
        let total = qoa_header(head).map_err(|e| invalid(id, e))?;
        let qoa_frames = total.div_ceil(QOA_FRAME_LEN);
        let per = u64::from(per_chunk);
        if per == 0 || u64::from(count) != qoa_frames.div_ceil(per).max(1) {
            return Err(invalid(
                id,
                format!("{count} chunks of {per_chunk} QOA frames for {qoa_frames} frames"),
            ));
        }
        let first = (per * QOA_FRAME_LEN).min(total);
        let (channels, sample_rate, frames) =
            index_frames(head, 8, first, total).map_err(|e| invalid(id, e))?;
        if sample_rate == 0 {
            return Err(invalid(id, "sample rate 0"));
        }
        let mut slots = vec![None; count as usize];
        slots[0] = Some(Arc::new(Chunk {
            bytes: head.to_vec(),
            frames,
        }));
        Ok(SoundData {
            id: id.to_string(),
            sample_rate,
            channels,
            frames: total,
            storage: Storage::Chunked(Chunked {
                codec: ChunkCodec::Qoa,
                per_chunk: per_chunk as usize,
                count: count as usize,
                slots: RwLock::new(slots),
                loader: RwLock::new(None),
            }),
            cache: self.cache(total, QOA_FRAME_LEN, false),
        })
    }

    /// Adds a chunked Opus sound (`per_chunk` Opus blocks per chunk, `count`
    /// chunks): `head` is an `ogop` header with the full length followed by
    /// chunk 0's blocks. Chunks `1..` arrive via [`SoundBank::put_chunk`].
    pub fn insert_chunked_opus(
        &self,
        id: &str,
        head: &[u8],
        per_chunk: u32,
        count: u32,
    ) -> Result<u64> {
        let data = self.chunked_opus_data(id, head, per_chunk, count)?;
        Ok(self.put(data))
    }

    /// Puts a chunked Opus sound behind an existing handle (streaming group
    /// loaded), verifying rate, channels, and frame count match.
    pub fn replace_chunked_opus(
        &self,
        handle: u64,
        id: &str,
        head: &[u8],
        per_chunk: u32,
        count: u32,
    ) -> Result<bool> {
        let Some(old) = self.get(handle) else {
            return Ok(false);
        };
        let data = self.chunked_opus_data(id, head, per_chunk, count)?;
        if (data.sample_rate, data.channels, data.frames)
            != (old.sample_rate, old.channels, old.frames)
        {
            return Err(invalid(
                id,
                format!(
                    "{} Hz x{} for {} frames replaces {} Hz x{} for {}",
                    data.sample_rate,
                    data.channels,
                    data.frames,
                    old.sample_rate,
                    old.channels,
                    old.frames
                ),
            ));
        }
        let data = Arc::new(data);
        if let Storage::Silent(cell) = &old.storage {
            let _ = cell.set(data.clone());
        }
        Ok(self.swap(handle, data))
    }

    fn chunked_opus_data(
        &self,
        id: &str,
        head: &[u8],
        per_chunk: u32,
        count: u32,
    ) -> Result<SoundData> {
        let ix = opus::index_head(head).map_err(|e| invalid(id, e))?;
        let total_blocks = opus::block_count(ix.frames);
        let per = per_chunk as usize;
        if per == 0 || count as usize != total_blocks.div_ceil(per).max(1) {
            return Err(invalid(
                id,
                format!("{count} chunks of {per_chunk} Opus blocks for {total_blocks} blocks"),
            ));
        }
        let expected_head = per.min(total_blocks);
        if ix.blocks.len() != expected_head {
            return Err(invalid(
                id,
                format!(
                    "Opus head has {} blocks, expected {expected_head}",
                    ix.blocks.len()
                ),
            ));
        }
        let mut slots = vec![None; count as usize];
        slots[0] = Some(Arc::new(Chunk {
            bytes: head.to_vec(),
            frames: ix.blocks,
        }));
        Ok(SoundData {
            id: id.to_string(),
            sample_rate: opus::RATE,
            channels: ix.channels,
            frames: ix.frames,
            storage: Storage::Chunked(Chunked {
                codec: ChunkCodec::Opus,
                per_chunk: per,
                count: count as usize,
                slots: RwLock::new(slots),
                loader: RwLock::new(None),
            }),
            cache: self.cache(ix.frames, opus::BLOCK_FRAMES, false),
        })
    }

    /// Puts chunk `chunk` of a chunked sound in place: `frames` are its QOA
    /// frames (a cooked chunk's `qoa` section). Voices reaching it decode
    /// it from then on. False for a handle not in the bank, or silent (its
    /// streaming group unloaded while the chunk was on its way); an error
    /// for a sound not chunked, a chunk past its last or frames of another
    /// shape.
    pub fn put_chunk(&self, handle: u64, chunk: u32, frames: &[u8]) -> Result<bool> {
        let Some(s) = self.get(handle) else {
            return Ok(false);
        };
        let c = match &s.storage {
            Storage::Chunked(c) => c,
            Storage::Silent(_) => return Ok(false),
            _ => return Err(invalid(&s.id, "is not chunked")),
        };
        let made = s.make_chunk(c, chunk as usize, frames.to_vec())?;
        c.slots.write().unwrap_or_else(|e| e.into_inner())[chunk as usize] = Some(made);
        Ok(true)
    }

    /// Gives a chunked sound a loader: a chunk a voice reaches that is not
    /// resident is read through it there and then (natively, a file read)
    /// instead of playing silence, so the mix never depends on when the
    /// host fed the bank. False for a handle that is not a chunked sound.
    pub fn set_chunk_loader(&self, handle: u64, loader: ChunkLoader) -> bool {
        match self.get(handle).as_deref().map(|s| &s.storage) {
            Some(Storage::Chunked(c)) => {
                *c.loader.write().unwrap_or_else(|e| e.into_inner()) = Some(loader);
                true
            }
            _ => false,
        }
    }

    /// Keeps, of every chunked sound, its first chunk and the chunks
    /// `wanted` names for it ([`chunks_wanted`]), dropping the others
    /// (a voice decoding one keeps its current frame). Returns the chunks
    /// wanted but not resident, as (handle, sound id, chunk), for the host
    /// to read and [`SoundBank::put_chunk`].
    pub fn keep_chunks(&self, wanted: &IdMap<u64, BTreeSet<u32>>) -> Vec<(u64, String, u32)> {
        let sounds: Vec<(u64, Arc<SoundData>)> = {
            let bank = self.inner.read().unwrap_or_else(|e| e.into_inner());
            bank.pool
                .iter()
                .filter(|(_, s)| matches!(s.storage, Storage::Chunked(_)))
                .map(|(h, s)| (h.to_bits(), s.clone()))
                .collect()
        };
        let mut missing = Vec::new();
        for (h, s) in sounds {
            let Storage::Chunked(c) = &s.storage else {
                continue;
            };
            let want = wanted.get(&h);
            let mut slots = c.slots.write().unwrap_or_else(|e| e.into_inner());
            for (k, slot) in slots.iter_mut().enumerate().skip(1) {
                let keep = want.is_some_and(|w| w.contains(&(k as u32)));
                if !keep {
                    if slot.take().is_some()
                        && let Some(cache) = &s.cache
                    {
                        // Its decoded frames go with it: a voice reaching
                        // them plays what a chunk not there plays.
                        for f in k * c.per_chunk..(k + 1) * c.per_chunk {
                            cache.evict(f);
                        }
                    }
                } else if slot.is_none() {
                    missing.push((h, s.id.clone(), k as u32));
                }
            }
        }
        missing
    }

    /// Bytes every sound's samples take in memory now
    /// ([`SoundData::resident_bytes`]).
    pub fn resident_bytes(&self) -> usize {
        let bank = self.inner.read().unwrap_or_else(|e| e.into_inner());
        bank.pool.iter().map(|(_, s)| s.resident_bytes()).sum()
    }

    /// Non-blocking lookup of a sound handle for RT audio callbacks.
    pub fn try_get(&self, handle: u64) -> Option<Arc<SoundData>> {
        if handle == 0 {
            return None;
        }
        let bank = self.inner.try_read().ok()?;
        bank.pool.get(Handle::from_bits(handle)).ok().cloned()
    }

    /// The sound of a handle, while it is in the bank.
    pub fn get(&self, handle: u64) -> Option<Arc<SoundData>> {
        if handle == 0 {
            return None;
        }
        let bank = self.inner.read().unwrap_or_else(|e| e.into_inner());
        bank.pool.get(Handle::from_bits(handle)).ok().cloned()
    }

    /// (sample rate, frames) of a handle: what the tick side needs.
    pub fn info(&self, handle: u64) -> Option<(u32, u64)> {
        self.get(handle).map(|s| {
            let frames = match &s.storage {
                Storage::Stream(buf) => {
                    if buf.closed.load(Ordering::Acquire) {
                        buf.pushed_frames.load(Ordering::Acquire).max(1)
                    } else {
                        u64::MAX / 2
                    }
                }
                _ => s.frames,
            };
            (s.sample_rate, frames)
        })
    }

    /// Drops a sound; voices playing it keep their reference until they end.
    pub fn remove(&self, handle: u64) -> bool {
        let mut bank = self.inner.write().unwrap_or_else(|e| e.into_inner());
        bank.streams
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(&handle);
        bank.pool.remove(Handle::from_bits(handle)).is_ok()
    }

    /// Adds a live synth ([`crate::live_synth`]): a mono sound with no end
    /// that each voice makes as it plays. Its rate is nominal: a voice runs
    /// at its mixer's.
    pub fn insert_synth(&self, id: &str, desc: &LiveSynthDesc) -> u64 {
        self.put(SoundData {
            id: id.to_string(),
            sample_rate: crate::synth::RATE,
            channels: 1,
            frames: u64::MAX / 2,
            storage: Storage::Synth(Arc::new(LiveSynth::new(desc))),
            cache: None,
        })
    }

    /// Turns knob `param` of the live synth `handle`; false when `handle`
    /// is no live synth or it has no such knob.
    pub fn set_synth(&self, handle: u64, param: usize, value: f32) -> bool {
        self.get(handle)
            .is_some_and(|s| s.live_synth().is_some_and(|synth| synth.set(param, value)))
    }

    /// Creates a live lock-free `rtrb` PCM stream sound (1 or 2 channels, interleaved f32).
    pub fn create_stream(
        &self,
        id: impl Into<String>,
        sample_rate: u32,
        channels: usize,
        capacity_frames: usize,
    ) -> Result<u64> {
        let id = id.into();
        if sample_rate == 0 || !(1..=2).contains(&channels) {
            return Err(invalid(
                &id,
                format!(
                    "stream requires sample_rate > 0 and 1..=2 channels, got {sample_rate} Hz x{channels}"
                ),
            ));
        }
        let cap = capacity_frames.max(256) * channels;
        let (prod, cons) = rtrb::RingBuffer::<f32>::new(cap);
        let buf = Arc::new(StreamBuffer {
            consumer: Mutex::new(Some(cons)),
            closed: AtomicBool::new(false),
            complete: AtomicBool::new(false),
            pushed_frames: AtomicU64::new(0),
            channels,
        });
        // Eagerly initialize the OS mutex primitive on the main thread so
        // `try_lock()` in `Reader::with_rt` performs 0 heap allocations on macOS.
        drop(buf.consumer.try_lock());
        let sound = Arc::new(SoundData {
            id,
            sample_rate,
            channels,
            frames: u64::MAX / 2,
            storage: Storage::Stream(buf.clone()),
            cache: None,
        });
        let mut bank = self.inner.write().unwrap_or_else(|e| e.into_inner());
        let handle = bank.pool.insert(sound).to_bits();
        bank.streams
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(
                handle,
                LiveStream {
                    prod,
                    buf,
                    waiting: std::collections::VecDeque::new(),
                },
            );
        Ok(handle)
    }

    /// Pushes interleaved `f32` PCM samples into a live stream without
    /// blocking: every whole frame is taken, and the count of their samples
    /// answered. What the ring has no room for waits on this side and
    /// follows as the mixer drains it ([`Self::pump_streams`]), so neither
    /// the answer nor the stream's length depends on the mixer.
    pub fn push_stream(&self, handle: u64, samples: &[f32]) -> Result<usize> {
        let bank = self.inner.read().unwrap_or_else(|e| e.into_inner());
        let mut streams = bank.streams.lock().unwrap_or_else(|e| e.into_inner());
        let Some(stream) = streams.get_mut(&handle) else {
            return Err(Error::new(
                ErrorKind::Invalid,
                format!("stream {handle} is not open"),
            ));
        };
        if stream.buf.closed.load(Ordering::Acquire) {
            return Err(Error::new(
                ErrorKind::Invalid,
                format!("stream {handle} is already finished"),
            ));
        }
        // Whole frames only: half a stereo frame would swap the channels of
        // everything pushed after it.
        let ch = stream.buf.channels.max(1);
        let frames = samples.len() / ch;
        let taken = frames * ch;
        stream.waiting.extend(samples[..taken].iter().map(|&s| {
            if s.is_finite() {
                s.clamp(-1.0, 1.0)
            } else {
                0.0
            }
        }));
        stream
            .buf
            .pushed_frames
            .fetch_add(frames as u64, Ordering::Release);
        stream.hand();
        Ok(taken)
    }

    /// Marks a live stream finished: its source ends once every frame pushed
    /// has played.
    pub fn finish_stream(&self, handle: u64) -> Result<()> {
        let bank = self.inner.read().unwrap_or_else(|e| e.into_inner());
        let Ok(sound) = bank.pool.get(Handle::from_bits(handle)) else {
            return Err(Error::new(
                ErrorKind::Invalid,
                format!("stream {handle} not found"),
            ));
        };
        let Storage::Stream(buf) = &sound.storage else {
            return Err(Error::new(
                ErrorKind::Invalid,
                format!("stream {handle} not found"),
            ));
        };
        buf.closed.store(true, Ordering::Release);
        let mut streams = bank.streams.lock().unwrap_or_else(|e| e.into_inner());
        if streams.get_mut(&handle).is_some_and(|s| s.hand()) {
            streams.remove(&handle);
        }
        Ok(())
    }

    /// Once a tick: hands each live stream's waiting samples on to its ring,
    /// and lets go of a finished one that has none left. `heard`: a mixer
    /// is draining the rings; with none (headless, a replay) what waits is
    /// dropped, since nothing will ever play it, while the stream's length
    /// stays every frame pushed.
    pub fn pump_streams(&self, heard: bool) {
        let bank = self.inner.read().unwrap_or_else(|e| e.into_inner());
        let mut streams = bank.streams.lock().unwrap_or_else(|e| e.into_inner());
        let mut complete = Vec::new();
        for (handle, stream) in streams.iter_mut() {
            if !heard {
                stream.waiting.clear();
            }
            if stream.hand() {
                complete.push(*handle);
            }
        }
        for handle in complete {
            streams.remove(&handle);
        }
    }

    /// A live stream as the tick sees it: the frames pushed so far and
    /// whether it is finished. None for any other sound.
    pub fn live_stream(&self, handle: u64) -> Option<(u64, bool)> {
        let sound = self.get(handle)?;
        match &sound.storage {
            Storage::Stream(buf) => Some((
                buf.pushed_frames.load(Ordering::Acquire),
                buf.closed.load(Ordering::Acquire),
            )),
            _ => None,
        }
    }

    /// Whether `handle` refers to a live PCM stream sound.
    pub fn is_live_stream(&self, handle: u64) -> bool {
        self.get(handle).is_some_and(|s| s.is_live_stream())
    }

    pub fn len(&self) -> usize {
        self.inner
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .pool
            .len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// A voice's view of a sound: stereo frames by index, two QOA frames at a
/// time from the sound's frame cache, decoding one nobody decoded yet (or
/// posting a non-blocking [`DecodeRequest`] when running in RT mode).
pub(crate) struct Reader {
    data: Arc<SoundData>,
    /// Samples per channel in one of the sound's blocks.
    block: u64,
    slots: [Option<(usize, Arc<[i16]>)>; 2],
    evict: usize,
    /// A chunked sound's chunk being read and the next (inline: 0 heap allocs).
    held: [Option<(usize, Arc<Chunk>)>; 2],
    /// The block the last frame was read from: its first frame, its
    /// frames (0: none) and its slot, so the next frame in it is read
    /// without finding its block again.
    hot: (u64, u64, usize),
    /// When `true`, the reader operates in strict RT-safe mode: cache misses
    /// never perform synchronous decode or `ChunkLoader` I/O and instead push
    /// a non-blocking request onto the RT decode producer.
    rt_mode: bool,
    /// This voice of a live synth (`Storage::Synth`).
    synth: SynthVoice,
    /// Wait-free `rtrb` consumer owned directly by this voice for `Storage::Stream`.
    stream_cons: Option<rtrb::Consumer<f32>>,
    stream_prev: (f32, f32),
    stream_next: (f32, f32),
    stream_have_next: bool,
    stream_frac: f64,
}

/// Borrowed non-blocking decode producer passed into [`Reader`] during RT renders.
pub(crate) struct RtDecodeTx<'a> {
    pub tx: &'a mut rtrb::Producer<crate::rt::DecodeRequest>,
    pub dropped: &'a std::sync::atomic::AtomicU64,
}

const SCALE: f32 = 1.0 / 32768.0;

impl Reader {
    pub fn with_rt(data: Arc<SoundData>, rt_mode: bool) -> Reader {
        let stream_cons = match &data.storage {
            Storage::Stream(buf) => buf.consumer.try_lock().ok().and_then(|mut g| g.take()),
            _ => None,
        };
        Reader {
            block: data.block_len(),
            data,
            slots: [None, None],
            evict: 0,
            held: [None, None],
            hot: (0, 0, 0),
            rt_mode,
            synth: SynthVoice::new(0),
            stream_cons,
            stream_prev: (0.0, 0.0),
            stream_next: (0.0, 0.0),
            stream_have_next: false,
            stream_frac: 0.0,
        }
    }

    #[inline]
    pub(crate) fn is_live_stream(&self) -> bool {
        self.data.is_live_stream()
    }

    #[inline]
    pub(crate) fn is_synth(&self) -> bool {
        matches!(self.data.storage, Storage::Synth(_))
    }

    /// Starts this voice's noise from `seed`, so two voices of one live
    /// synth do not play the same noise.
    pub(crate) fn seed_synth(&mut self, seed: u32) {
        self.synth = SynthVoice::new(seed);
    }

    /// The next frames of a live synth at `sample_rate` and `pitch` (no
    /// allocation, no lock: its knobs are atomics).
    #[inline]
    pub(crate) fn render_synth(&mut self, sample_rate: f32, pitch: f32, out: &mut [(f32, f32)]) {
        if let Storage::Synth(synth) = &self.data.storage {
            self.synth.render(synth, sample_rate, pitch, out);
        }
    }

    #[inline]
    pub(crate) fn stream_is_done(&self) -> bool {
        if !self.data.stream_complete() {
            return false;
        }
        let ch = self.data.channels.max(1);
        self.stream_cons.as_ref().is_none_or(|c| c.slots() < ch) && !self.stream_have_next
    }

    #[inline]
    fn pop_raw_stream_frame(&mut self) -> Option<(f32, f32)> {
        let ch = self.data.channels;
        let cons = self.stream_cons.as_mut()?;
        if ch == 1 {
            let s = cons.pop().ok()?;
            Some((s, s))
        } else if cons.slots() >= ch {
            let l = cons.pop().ok()?;
            let r = cons.pop().ok()?;
            Some((l, r))
        } else {
            None
        }
    }

    /// Pulls the next resampled stereo frame from a live `rtrb` PCM stream
    /// (wait-free, zero allocations, zero locks).
    #[inline]
    pub(crate) fn next_stream_frame(&mut self, step: f64) -> (f32, f32) {
        if !self.stream_have_next {
            if let Some(f) = self.pop_raw_stream_frame() {
                self.stream_next = f;
                self.stream_have_next = true;
            } else {
                return (0.0, 0.0);
            }
        }
        let t = self.stream_frac as f32;
        let out = (
            self.stream_prev.0 + (self.stream_next.0 - self.stream_prev.0) * t,
            self.stream_prev.1 + (self.stream_next.1 - self.stream_prev.1) * t,
        );
        self.stream_frac += step;
        while self.stream_frac >= 1.0 {
            self.stream_frac -= 1.0;
            self.stream_prev = self.stream_next;
            if let Some(f) = self.pop_raw_stream_frame() {
                self.stream_next = f;
            } else {
                // Dry: the held sample is where the next frame starts from.
                self.stream_have_next = false;
                self.stream_frac = 0.0;
                break;
            }
        }
        out
    }

    /// Frame `i` as (left, right); past the end is silence.
    #[inline]
    pub(crate) fn frame(&mut self, i: u64, rt_decode: Option<&mut RtDecodeTx<'_>>) -> (f32, f32) {
        let ch = self.data.channels;
        if i >= self.data.frames {
            return (0.0, 0.0);
        }
        let (lo, len, slot) = self.hot;
        if i.wrapping_sub(lo) < len
            && let Some((_, buf)) = &self.slots[slot]
        {
            return sample(buf, (i - lo) as usize * ch, ch);
        }
        let (buf, at): (&[i16], usize) = match &self.data.storage {
            Storage::Resident(s) => (s, i as usize * ch),
            Storage::Stream(_) | Storage::Synth(_) => return (0.0, 0.0),
            Storage::Silent(cell) => match cell.get() {
                Some(real) => {
                    self.block = real.block_len();
                    self.data = real.clone();
                    self.slots = [None, None];
                    self.hot = (0, 0, 0);
                    return self.frame(i, rt_decode);
                }
                None => return (0.0, 0.0),
            },
            Storage::Qoa { .. } | Storage::Chunked(_) | Storage::Opus { .. } => {
                let k = (i / self.block) as usize;
                let off = (i % self.block) as usize * ch;
                let slot = if self.slots[0].as_ref().is_some_and(|s| s.0 == k) {
                    0
                } else if self.slots[1].as_ref().is_some_and(|s| s.0 == k) {
                    1
                } else {
                    let Some(decoded) = self.load(k, rt_decode) else {
                        // A chunk not resident yet plays silence, and is
                        // looked for again on the next frame.
                        return (0.0, 0.0);
                    };
                    let s = self.evict;
                    self.evict ^= 1;
                    self.slots[s] = Some((k, decoded));
                    s
                };
                // The slot the next miss evicts is the one not just used.
                self.evict = slot ^ 1;
                self.hot = (k as u64 * self.block, self.block, slot);
                (&self.slots[slot].as_ref().expect("slot just filled").1, off)
            }
        };
        sample(buf, at, ch)
    }

    /// Frame `i` as [`Reader::frame`] reads it, then the frames after it
    /// in the same block (decoded or resident), up to `max` in all, each
    /// into `push`; the frames read (at least 1).
    #[inline]
    pub(crate) fn frames(
        &mut self,
        i: u64,
        max: u64,
        rt_decode: Option<&mut RtDecodeTx<'_>>,
        mut push: impl FnMut((f32, f32)),
    ) -> u64 {
        push(self.frame(i, rt_decode));
        let ch = self.data.channels;
        let (buf, lo, len): (&[i16], u64, u64) = match &self.data.storage {
            Storage::Resident(s) => (s, 0, self.data.frames),
            _ => match &self.slots[self.hot.2] {
                Some((_, s)) => (s, self.hot.0, self.hot.1),
                None => return 1,
            },
        };
        let end = (lo + len).min(self.data.frames).min(i.saturating_add(max));
        if i < lo || i + 1 >= end {
            return 1;
        }
        let from = (i + 1 - lo) as usize * ch;
        let Some(run) = buf.get(from..(end - lo) as usize * ch) else {
            // A short last block: frame by frame, silence past its samples.
            for j in i + 1..end {
                push(sample(buf, (j - lo) as usize * ch, ch));
            }
            return end - i;
        };
        if ch == 1 {
            for &s in run {
                let x = f32::from(s) * SCALE;
                push((x, x));
            }
        } else {
            for f in run.chunks_exact(ch) {
                push((f32::from(f[0]) * SCALE, f32::from(f[1]) * SCALE));
            }
        }
        end - i
    }

    /// QOA/Opus block `k`: decoded beside the tick, or (a miss) decoded here
    /// in driven mode; in RT mode (`rt_mode`), never blocks or decodes
    /// synchronously — posts a lock-free `DecodeRequest` to the background
    /// worker and returns `None` (silence) until resident.
    fn load(&mut self, k: usize, rt_decode: Option<&mut RtDecodeTx<'_>>) -> Option<Arc<[i16]>> {
        let cache = self.data.cache.as_ref();
        if self.rt_mode {
            if let Some(hit) = cache.and_then(|c| c.try_get(k)) {
                let _ = self.hold_chunk_rt(k);
                return Some(hit);
            }
            if let Some(rt) = rt_decode
                && rt
                    .tx
                    .push(crate::rt::DecodeRequest {
                        sound: self.data.clone(),
                        block: k,
                    })
                    .is_err()
            {
                rt.dropped
                    .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            }
            return None;
        }
        if let Some(hit) = cache.and_then(|c| c.get(k)) {
            // A chunked sound's chunk is held as a decode here would hold
            // it (a voice fading out keeps the frames after this one).
            let _ = self.hold_chunk(k);
            return Some(hit);
        }
        let mut held_vec: Vec<(usize, Arc<Chunk>)> = self.held.iter().flatten().cloned().collect();
        let decoded: Arc<[i16]> = self.data.decode_frame(k, &mut held_vec)?.into();
        self.held = [held_vec.first().cloned(), held_vec.get(1).cloned()];
        if let Some(c) = cache {
            c.decoding.missed();
            if c.pins(k) {
                c.put(k, decoded.clone());
            }
        }
        Some(decoded)
    }

    fn hold_chunk_rt(&mut self, k: usize) -> Option<()> {
        let Storage::Chunked(c) = &self.data.storage else {
            return None;
        };
        let at = k / c.per_chunk;
        if self.held[0].as_ref().is_some_and(|h| h.0 == at) {
            return Some(());
        }
        let this = if let Some(h) = self.held.iter().flatten().find(|h| h.0 == at) {
            h.1.clone()
        } else {
            c.try_chunk(at)?
        };
        let next = c.try_chunk(at + 1).map(|n| (at + 1, n));
        self.held = [Some((at, this)), next];
        Some(())
    }

    /// For a chunked sound: holds the chunk frame `k` is in and the next,
    /// as entering it by decoding does.
    fn hold_chunk(&mut self, k: usize) -> Option<()> {
        let Storage::Chunked(c) = &self.data.storage else {
            return None;
        };
        let at = k / c.per_chunk;
        if self.held[0].as_ref().is_some_and(|h| h.0 == at) {
            return Some(());
        }
        let this = if let Some(h) = self.held.iter().flatten().find(|h| h.0 == at) {
            h.1.clone()
        } else {
            c.chunk(at)?
        };
        let next = c.chunk(at + 1).map(|n| (at + 1, n));
        self.held = [Some((at, this)), next];
        Some(())
    }
}

/// The frame at sample `at` of interleaved `buf` as (left, right); a mono
/// sound's in both, past the end silence.
#[inline]
fn sample(buf: &[i16], at: usize, ch: usize) -> (f32, f32) {
    let l = buf.get(at).copied().unwrap_or(0);
    let r = if ch > 1 {
        buf.get(at + 1).copied().unwrap_or(0)
    } else {
        l
    };
    (f32::from(l) * SCALE, f32::from(r) * SCALE)
}

/// Seconds of a chunked sound kept behind each playhead (a free-running
/// device may still be rendering them) and ahead of it beyond the chunk
/// it is in (what a host has to fetch before the playhead gets there).
pub const CHUNK_BEHIND_SECONDS: f64 = 0.5;
pub const CHUNK_AHEAD_SECONDS: f64 = 4.0;

/// The chunks each chunked sound needs now, from the world's playheads
/// (`og.AudioPlayback`): per playing voice, from [`CHUNK_BEHIND_SECONDS`]
/// behind its cursor to [`CHUNK_AHEAD_SECONDS`] ahead at its pitch, and
/// for a loop the chunk its loop start is in. The first chunk is always
/// resident and not listed. Read at a tick boundary; it never changes the
/// world. The keys of [`chunk_distances`].
pub fn chunks_wanted(world: &og_ecs::World, bank: &SoundBank) -> IdMap<u64, BTreeSet<u32>> {
    chunk_distances(world, bank)
        .into_iter()
        .map(|(h, chunks)| (h, chunks.into_keys().collect()))
        .collect()
}

/// [`chunks_wanted`] with, per chunk, how soon a playhead needs it: the
/// seconds (of the device, at the voice's pitch) until the nearest voice
/// reaches the chunk's first frame; 0 for a chunk a playhead is in or has
/// just left (a free-running device may still be rendering it); for a
/// loop's start chunk and the next, the time to the loop's wrap plus their
/// offset from the loop start. A host fetching chunks fetches the smallest
/// first (og-runtime's streaming fetches).
pub fn chunk_distances(world: &og_ecs::World, bank: &SoundBank) -> IdMap<u64, IdMap<u32, f64>> {
    let mut out: IdMap<u64, IdMap<u32, f64>> = IdMap::new();
    let Ok(rows) = world.query(&og_ecs::QueryDesc::new().read::<crate::schema::AudioPlayback>())
    else {
        return out;
    };
    let mut entities: Vec<og_ecs::Entity> = Vec::new();
    for a in rows {
        entities.extend_from_slice(a.entities());
    }
    for e in entities {
        let Ok(p) = world.get::<crate::schema::AudioPlayback>(e) else {
            continue;
        };
        let Some(s) = bank.get(p.sound) else { continue };
        let Some((per, count)) = s.chunking() else {
            continue;
        };
        let rate = f64::from(s.sample_rate.max(1));
        let pitch = f64::from(p.pitch.clamp(1.0 / 16.0, 16.0));
        // Frames of the sound a second of the device plays.
        let speed = rate * pitch;
        let lo = (p.cursor - CHUNK_BEHIND_SECONDS * speed).max(0.0);
        let hi = p.cursor.max(0.0) + CHUNK_AHEAD_SECONDS * speed;
        let last = u64::from(count - 1);
        let set = out.entry(p.sound).or_default();
        let mut want = |chunk: u64, seconds: f64| {
            let d = set.entry(chunk.min(last) as u32).or_insert(f64::INFINITY);
            *d = d.min(seconds.max(0.0));
        };
        let (a, b) = ((lo as u64 / per).min(last), (hi as u64 / per).min(last));
        for c in a..=b {
            want(c, ((c * per) as f64 - p.cursor) / speed);
        }
        if p.flags & 1 != 0 {
            // The wrap: the loop start's chunk, and the one after it when
            // the playhead is within reach of the loop's end.
            let end = if p.loop_end > 0 {
                f64::from(p.loop_end)
            } else {
                s.frames as f64
            };
            let wrap = (end - p.cursor).max(0.0) / speed;
            let start = u64::from(p.loop_start) / per;
            want(start, wrap);
            let next = ((start + 1) * per) as f64 - f64::from(p.loop_start);
            want(start + 1, wrap + next / speed);
        }
        set.remove(&0);
    }
    out
}
