//! A kind of asset by index: those made outside a tick, numbered as they
//! came, and those a tick made, numbered by the world (`numbers.rs`).
//!
//! A tick that runs again gives an asset the number it had, and finds the
//! one it made before in its place: [`Slots::put`] takes that place.

use std::collections::BTreeMap;

/// The first index a tick gives. Half the 32 bits a handle keeps its index
/// in: no process loads as many.
pub(crate) const TICKS: usize = 1 << 31;

#[derive(Clone, Debug)]
pub(crate) struct Slots<T> {
    loaded: Vec<T>,
    made: BTreeMap<usize, T>,
    puts: u64,
}

impl<T> Default for Slots<T> {
    fn default() -> Self {
        Slots {
            loaded: Vec::new(),
            made: BTreeMap::new(),
            puts: 0,
        }
    }
}

impl<T> Slots<T> {
    /// Adds `value` under `number`, one a tick gives (what was there goes),
    /// or as the next made outside one; answers its index.
    pub fn put(&mut self, number: Option<usize>, value: T) -> usize {
        self.puts += 1;
        match number {
            Some(i) => {
                debug_assert!(i >= TICKS, "{i} is not a number a tick gives");
                self.made.insert(i, value);
                i
            }
            None => {
                self.loaded.push(value);
                self.loaded.len() - 1
            }
        }
    }

    /// How many were put here: past the one a cache saw, an index may name
    /// another asset than it did.
    pub fn puts(&self) -> u64 {
        self.puts
    }

    /// The index the next one made outside a tick takes.
    pub fn next(&self) -> usize {
        self.loaded.len()
    }

    pub fn get(&self, i: usize) -> Option<&T> {
        match i < TICKS {
            true => self.loaded.get(i),
            false => self.made.get(&i),
        }
    }

    pub fn get_mut(&mut self, i: usize) -> Option<&mut T> {
        match i < TICKS {
            true => self.loaded.get_mut(i),
            false => self.made.get_mut(&i),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.loaded.is_empty() && self.made.is_empty()
    }

    /// What `f` makes of each, under the same indices.
    pub fn map<U>(&self, f: impl Fn(&T) -> U) -> Slots<U> {
        Slots {
            loaded: self.loaded.iter().map(&f).collect(),
            made: self.made.iter().map(|(&i, v)| (i, f(v))).collect(),
            puts: self.puts,
        }
    }

    /// Each with its index, by index.
    pub fn iter(&self) -> impl Iterator<Item = (usize, &T)> {
        let made = self.made.iter().map(|(&i, v)| (i, v));
        self.loaded.iter().enumerate().chain(made)
    }

    pub fn iter_mut(&mut self) -> impl Iterator<Item = (usize, &mut T)> {
        let made = self.made.iter_mut().map(|(&i, v)| (i, v));
        self.loaded.iter_mut().enumerate().chain(made)
    }
}

impl<T: PartialEq> Slots<T> {
    /// The index of the first that is `value`.
    pub fn position(&self, value: &T) -> Option<usize> {
        self.iter().find(|(_, v)| *v == value).map(|(i, _)| i)
    }
}

impl<T> std::ops::Index<usize> for Slots<T> {
    type Output = T;
    fn index(&self, i: usize) -> &T {
        self.get(i).expect("an asset by its index")
    }
}

impl<T> std::ops::IndexMut<usize> for Slots<T> {
    fn index_mut(&mut self, i: usize) -> &mut T {
        self.get_mut(i).expect("an asset by its index")
    }
}
