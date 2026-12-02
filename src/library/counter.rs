use std::{
    borrow::Borrow,
    cmp::Reverse,
    collections::{BTreeMap, HashMap, btree_map, hash_map},
    hash::Hash,
    iter::FusedIterator,
    marker::PhantomData,
    num::NonZeroUsize,
    ops::Try,
};

use enum_map::{EnumArray, EnumMap};
use itertools::Itertools;

use super::try_build_iter;

/// The underlying store for the `Counter` type. Implements a simple key-value
/// store.
pub trait CounterStore: Sized {
    /// The item being stored & counted
    type Item;

    /// The type used during iteration over this store. For things like HashMap
    /// this is `&T`, but for things like EnumMap it's `T`
    type IterItem<'a>: Borrow<Self::Item>
    where
        Self: 'a;

    /// The iterator type used by this store. Stores will generally always
    /// iterate over references to the count, so for simplicity we reflect that
    /// here.
    type Iter<'a>: Iterator<Item = (Self::IterItem<'a>, NonZeroUsize)> + Clone
    where
        Self::Item: 'a,
        Self: 'a;

    /// Create a new, empty Counter
    #[must_use]
    fn new() -> Self;

    /// Get the count for a given key
    #[must_use]
    fn get(&self, key: &Self::Item) -> usize;

    /// Add some amount to a given key
    fn add(&mut self, key: Self::Item, count: NonZeroUsize);

    /// Get how many unique keys with nonzero counts are in this store
    #[must_use]
    fn len(&self) -> usize;

    /// Iterate over all keys and their counts.
    #[must_use]
    fn iter(&self) -> Self::Iter<'_>;

    /// Remove all items from this store
    fn clear(&mut self);
}

impl<T: Hash + Eq> CounterStore for HashMap<T, NonZeroUsize> {
    type Item = T;
    type IterItem<'a>
        = &'a T
    where
        T: 'a;
    type Iter<'a>
        = NormalStoreIter<hash_map::Iter<'a, T, NonZeroUsize>>
    where
        T: 'a;

    #[inline]
    fn new() -> Self {
        HashMap::new()
    }

    #[inline]
    fn get(&self, key: &Self::Item) -> usize {
        self.get(key).copied().map(|count| count.get()).unwrap_or(0)
    }

    #[inline]
    fn add(&mut self, key: Self::Item, count: NonZeroUsize) {
        match self.entry(key) {
            hash_map::Entry::Occupied(entry) => {
                let entry = entry.into_mut();
                *entry = entry.checked_add(count.get()).expect("integer overflow")
            }
            hash_map::Entry::Vacant(entry) => {
                entry.insert(count);
            }
        }
    }

    #[inline]
    fn len(&self) -> usize {
        self.len()
    }

    #[inline]
    fn iter(&self) -> Self::Iter<'_> {
        NormalStoreIter { iter: self.iter() }
    }

    #[inline]
    fn clear(&mut self) {
        self.clear()
    }
}

#[derive(Clone, Default)]
pub struct NormalStoreIter<I> {
    iter: I,
}

impl<'a, I, T> Iterator for NormalStoreIter<I>
where
    I: Iterator<Item = (&'a T, &'a NonZeroUsize)>,
    T: 'a,
{
    type Item = (&'a T, NonZeroUsize);

    fn next(&mut self) -> Option<Self::Item> {
        self.iter.next().map(|(item, &count)| (item, count))
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.iter.size_hint()
    }

    fn count(self) -> usize {
        self.iter.count()
    }

    fn fold<B, F>(self, init: B, f: F) -> B
    where
        F: FnMut(B, Self::Item) -> B,
    {
        self.iter.map(|(item, &count)| (item, count)).fold(init, f)
    }

    fn try_fold<B, F, R>(&mut self, init: B, f: F) -> R
    where
        F: FnMut(B, Self::Item) -> R,
        R: Try<Output = B>,
    {
        self.iter
            .by_ref()
            .map(|(item, &count)| (item, count))
            .try_fold(init, f)
    }
}

impl<I> ExactSizeIterator for NormalStoreIter<I>
where
    I: ExactSizeIterator,
    Self: Iterator,
{
    fn len(&self) -> usize {
        self.iter.len()
    }
}

impl<I> FusedIterator for NormalStoreIter<I>
where
    I: FusedIterator,
    Self: Iterator,
{
}

impl<T: Ord> CounterStore for BTreeMap<T, NonZeroUsize> {
    type Item = T;
    type IterItem<'a>
        = &'a T
    where
        T: 'a;
    type Iter<'a>
        = NormalStoreIter<btree_map::Iter<'a, T, NonZeroUsize>>
    where
        T: 'a;

    #[inline]
    fn new() -> Self {
        BTreeMap::new()
    }

    #[inline]
    fn get(&self, key: &Self::Item) -> usize {
        self.get(key).copied().map(|count| count.get()).unwrap_or(0)
    }

    #[inline]
    fn add(&mut self, key: Self::Item, count: NonZeroUsize) {
        match self.entry(key) {
            btree_map::Entry::Occupied(entry) => {
                let entry = entry.into_mut();
                *entry = entry.checked_add(count.get()).expect("integer overflow")
            }
            btree_map::Entry::Vacant(entry) => {
                entry.insert(count);
            }
        }
    }

    #[inline]
    fn len(&self) -> usize {
        self.len()
    }

    #[inline]
    fn iter(&self) -> Self::Iter<'_> {
        NormalStoreIter { iter: self.iter() }
    }

    #[inline]
    fn clear(&mut self) {
        self.clear()
    }
}

pub struct EnumStoreIter<'a, T> {
    iter: enum_map::Iter<'a, T, usize>,
}

impl<'a, T> Clone for EnumStoreIter<'a, T>
where
    T: EnumArray<usize>,
{
    fn clone(&self) -> Self {
        Self {
            iter: self.iter.clone(),
        }
    }

    fn clone_from(&mut self, source: &Self) {
        self.iter.clone_from(&source.iter)
    }
}

fn enum_store_iter_adapt<T>((item, &count): (T, &usize)) -> Option<(T, NonZeroUsize)> {
    NonZeroUsize::new(count).map(|count| (item, count))
}

impl<'a, T> Iterator for EnumStoreIter<'a, T>
where
    T: EnumArray<usize>,
{
    type Item = (T, NonZeroUsize);

    fn next(&mut self) -> Option<Self::Item> {
        self.iter.find_map(enum_store_iter_adapt)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let (_min, max) = self.iter.size_hint();
        (0, max)
    }

    fn fold<B, F>(self, init: B, f: F) -> B
    where
        F: FnMut(B, Self::Item) -> B,
    {
        self.iter.filter_map(enum_store_iter_adapt).fold(init, f)
    }

    fn try_fold<B, F, R>(&mut self, init: B, f: F) -> R
    where
        F: FnMut(B, Self::Item) -> R,
        R: Try<Output = B>,
    {
        self.iter
            .by_ref()
            .filter_map(enum_store_iter_adapt)
            .try_fold(init, f)
    }
}

impl<'a, T> FusedIterator for EnumStoreIter<'a, T> where Self: Iterator {}

impl<T: EnumArray<usize> + Copy> CounterStore for EnumMap<T, usize> {
    type Item = T;
    type IterItem<'a>
        = T
    where
        T: 'a;
    type Iter<'a>
        = EnumStoreIter<'a, T>
    where
        T: 'a;

    #[inline]
    fn new() -> Self {
        Self::default()
    }

    #[inline]
    fn get(&self, key: &Self::Item) -> usize {
        self[*key]
    }

    #[inline]
    fn add(&mut self, key: Self::Item, count: NonZeroUsize) {
        self[key] += count.get()
    }

    #[inline]
    fn len(&self) -> usize {
        self.iter().filter(|&(_, &count)| count > 0).count()
    }

    #[inline]
    fn iter(&self) -> Self::Iter<'_> {
        EnumStoreIter { iter: self.iter() }
    }

    #[inline]
    fn clear(&mut self) {
        self.clear()
    }
}

/// A type to count things
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Counter<T, Store: CounterStore<Item = T> = HashMap<T, NonZeroUsize>> {
    counts: Store,
    phantom: PhantomData<T>,
}

impl<T, Store: CounterStore<Item = T>> Counter<T, Store> {
    /// Create a new, empty counter
    #[inline]
    #[must_use]
    pub fn new() -> Self {
        Self {
            counts: Store::new(),
            phantom: PhantomData,
        }
    }

    /// Get the number of unique items with nonzero counts in the counter
    #[inline]
    #[must_use]
    pub fn len(&self) -> usize {
        self.counts.len()
    }

    /// Test if there's at least one of `value` in the store
    #[inline]
    #[must_use]
    pub fn contains(&self, value: &Store::Item) -> bool {
        self.get(value) > 0
    }

    /// Get the count for a given value
    #[inline]
    #[must_use]
    pub fn get(&self, value: &Store::Item) -> usize {
        self.counts.get(value)
    }

    /// Iterate over all of the items that this counter has at least one of
    #[inline]
    pub fn items(&self) -> impl Iterator<Item = Store::IterItem<'_>> + Clone {
        self.iter().map(|(item, _count)| item)
    }

    /// Iterate over all the items that this counter has at least one of, and
    /// their counts
    #[inline]
    pub fn iter(&self) -> impl Iterator<Item = (Store::IterItem<'_>, NonZeroUsize)> + Clone {
        self.counts.iter()
    }

    /// Add some items to the counter.
    #[inline]
    pub fn add(&mut self, item: Store::Item, count: NonZeroUsize) {
        self.counts.add(item, count)
    }

    /// Remove all items from this counter
    #[inline]
    pub fn clear(&mut self) {
        self.counts.clear()
    }

    /// Return an array of the `N` most plentiful items in the `Counter`. They
    /// are guaranteed to be sorted from most to least plentiful. Returns `None`
    /// if there are fewer than `N` unique items in the Counter.
    #[must_use]
    pub fn top<const N: usize>(&self) -> Option<[(Store::IterItem<'_>, NonZeroUsize); N]> {
        let mut iter = self.iter();
        let mut buffer = try_build_iter(&mut iter)?;

        if N > 1 {
            buffer.sort_unstable_by_key(|&(_, count)| Reverse(count));
        }

        iter.for_each(|(item, count)| {
            if let Some(last) = buffer.last_mut() {
                if last.1 < count {
                    *last = (item, count);

                    if N > 1 {
                        buffer.sort_unstable_by_key(|&(_, count)| Reverse(count));
                    }
                }
            }
        });

        Some(buffer)
    }

    /// Return an array of the `N` least plentiful items in the `Counter` (that
    /// still have at least one entry). They  are guaranteed to be sorted from
    /// least to most plentiful. Returns `None` if there are fewer than `N`
    /// unique items in the Counter.
    #[must_use]
    pub fn bottom<const N: usize>(&self) -> Option<[(Store::IterItem<'_>, NonZeroUsize); N]> {
        let mut iter = self.iter();
        let mut buffer = try_build_iter(&mut iter)?;

        if N > 1 {
            buffer.sort_unstable_by_key(|&(_, count)| count);
        }

        iter.for_each(|(item, count)| {
            if let Some(first @ &mut (_, buf_count)) = buffer.last_mut() {
                if buf_count > count {
                    *first = (item, count);

                    if N > 1 {
                        buffer.sort_unstable_by_key(|&(_, count)| count);
                    }
                }
            }
        });

        Some(buffer)
    }

    /// Get a reference to the underlying store backing this Counter.
    #[inline]
    #[must_use]
    pub fn store(&self) -> &Store {
        &self.counts
    }
}

impl<T, Store: CounterStore<Item = T>> Default for Counter<T, Store> {
    #[inline]
    fn default() -> Self {
        Self::new()
    }
}

impl<T: Eq, Store: CounterStore<Item = T>> Extend<(T, NonZeroUsize)> for Counter<T, Store> {
    #[inline]
    fn extend<I: IntoIterator<Item = (T, NonZeroUsize)>>(&mut self, iter: I) {
        iter.into_iter()
            .coalesce(|(lhs, lhs_count), (rhs, rhs_count)| match lhs == rhs {
                true => Ok((
                    lhs,
                    lhs_count
                        .checked_add(rhs_count.get())
                        .expect("addition overflow"),
                )),
                false => Err(((lhs, lhs_count), (rhs, rhs_count))),
            })
            .for_each(|(item, count)| self.add(item, count))
    }
}

impl<T: Eq, Store: CounterStore<Item = T>> Extend<(T, usize)> for Counter<T, Store> {
    #[inline]
    fn extend<I: IntoIterator<Item = (T, usize)>>(&mut self, iter: I) {
        self.extend(
            iter.into_iter()
                .filter_map(|(item, count)| NonZeroUsize::new(count).map(|count| (item, count))),
        )
    }
}

impl<T: Eq, Store: CounterStore<Item = T>> Extend<T> for Counter<T, Store> {
    #[inline]
    fn extend<I: IntoIterator<Item = T>>(&mut self, iter: I) {
        self.extend(
            iter.into_iter()
                .map(|item| (item, NonZeroUsize::new(1).expect("one is not zero"))),
        )
    }
}

impl<T, Store: CounterStore<Item = T>, U> FromIterator<U> for Counter<T, Store>
where
    Self: Extend<U>,
{
    fn from_iter<I: IntoIterator<Item = U>>(iter: I) -> Self {
        let mut this = Self::new();
        this.extend(iter);
        this
    }
}

pub type HashCounter<T> = Counter<T, HashMap<T, NonZeroUsize>>;
pub type EnumCounter<T> = Counter<T, EnumMap<T, usize>>;
