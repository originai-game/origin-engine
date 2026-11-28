//! Deterministic randomness. Every random draw comes from an Rng stream; the sequence for a seed is identical on every host and in the Web scaffold's rng.ts.
//! Inside a system: forking needs og.Rng among the reads (a fork is derived from the seed and the label, and leaves the main stream where it is); drawing from og.Rng itself (next, range, integer, chance, weighted, permutation) moves its state, so it needs og.Rng among the writes. A stream a fork returned is the system's own to draw from.
#![og::module(rng, core(Rng))]

/// One generator stream, forked from the Rng resource for a subsystem that must not perturb the main sequence.
pub trait RngStream {
    /// The stream's derived seed.
    #[og::prop]
    const seed: u32;
    /// Uniform in [0, 1).
    fn next() -> f64;
    /// Uniform in [low, high).
    fn range(
        /// The inclusive lower bound.
        low: f64,
        /// The exclusive upper bound.
        high: f64,
    ) -> f64;
    /// A uniform integer in [low, high].
    fn integer(
        /// The inclusive lower bound.
        low: i32,
        /// The inclusive upper bound.
        high: i32,
    ) -> i32;
    /// True with probability p.
    fn chance(
        /// The probability, between 0 and 1.
        p: f64,
    ) -> bool;
    /// An index drawn in proportion to its weight (one draw): `weighted([1, 3])` is 1 three times in four. Zero, negative and non-finite weights are never drawn; -1 when none is positive.
    fn weighted(
        /// One weight per choice.
        weights: List<f64>,
    ) -> i32;
    /// 0 to n - 1 in a drawn order (Fisher-Yates, n - 1 draws). A shuffled copy of an array is `rng.permutation(a.length).map((i) => a[i])`.
    fn permutation(
        /// How many indices.
        n: u32,
    ) -> List<u32>;
    /// A fresh stream on a seed derived from this stream's seed and a label.
    fn fork(
        /// The subsystem's name; the same label always gives the same stream.
        label: String,
    ) -> RngStream;
}

/// The world's main random stream, seeded from GameDesc.seed (or the replay seed). Its state is part of every snapshot.
#[og::resource]
pub struct Rng {
    /// The seed the stream started from.
    #[og::readonly]
    pub seed: u32,
    /// The generator state; snapshot and restore carry it.
    #[og::readonly]
    pub state: u32,
}

impl Rng {
    /// Uniform in [0, 1).
    #[og::custom]
    pub fn next() -> f64 {}
    /// Uniform in [low, high).
    #[og::custom]
    pub fn range(
        /// The inclusive lower bound.
        low: f64,
        /// The exclusive upper bound.
        high: f64,
    ) -> f64 {
    }
    /// A uniform integer in [low, high].
    #[og::custom]
    pub fn integer(
        /// The inclusive lower bound.
        low: i32,
        /// The inclusive upper bound.
        high: i32,
    ) -> i32 {
    }
    /// True with probability p.
    #[og::custom]
    pub fn chance(
        /// The probability, between 0 and 1.
        p: f64,
    ) -> bool {
    }
    /// An index drawn in proportion to its weight (one draw): `weighted([1, 3])` is 1 three times in four. Zero, negative and non-finite weights are never drawn; -1 when none is positive.
    #[og::custom]
    pub fn weighted(
        /// One weight per choice.
        weights: List<f64>,
    ) -> i32 {
    }
    /// 0 to n - 1 in a drawn order (Fisher-Yates, n - 1 draws). A shuffled copy of an array is `rng.permutation(a.length).map((i) => a[i])`.
    #[og::aliases("shuffle, random order, Fisher-Yates, shuffle a deck")]
    #[og::custom]
    pub fn permutation(
        /// How many indices.
        n: u32,
    ) -> List<u32> {
    }
    /// A stream for a subsystem, derived from the seed and a label, so drawing from it leaves the main sequence alone. The same label gives the same stream every time, on every host, wherever the main stream is; og.Rng among a system's reads is enough.
    #[og::custom]
    pub fn fork(
        /// The subsystem's name, such as `spawner`.
        label: String,
    ) -> RngStream {
    }
    /// Return the stream to its seed's first draw, as a fresh start has it: a game's restart (Retry, Play again) calls it so the restarted world draws what a fresh start draws, which a playtest's `restart` check holds it to. Moves the state, so it needs og.Rng among the writes.
    #[og::aliases("reseed, restart the random sequence, rewind rng")]
    #[og::custom]
    pub fn reset() {}
}
