//! Query keys: an untyped [`Key`] of segments, and a [`QueryKey`] that also
//! carries the data and error types, like TanStack's tagged keys.

use std::fmt;
use std::hash::{Hash, Hasher};
use std::marker::PhantomData;
use std::sync::Arc;

pub use swr_core::{IntoSegment, Segment};

/// An ordered list of key segments, like a TanStack array key.
///
/// Used for filters, where a shorter key matches every key it prefixes.
#[derive(Clone, PartialEq, Eq, Hash, Default)]
pub struct Key(Arc<[Segment]>);

impl Key {
    /// A key from its segments.
    pub fn new(segments: Vec<Segment>) -> Self {
        Self(segments.into())
    }

    /// The segments in order.
    pub fn segments(&self) -> &[Segment] {
        &self.0
    }

    /// Whether `prefix` matches the start of this key, as TanStack's
    /// `partialMatchKey` does for array keys.
    pub fn starts_with(&self, prefix: &Key) -> bool {
        self.0.len() >= prefix.0.len() && self.0[..prefix.0.len()] == *prefix.0
    }

    /// Bind this key to data and error types.
    pub fn typed<T, E>(self) -> QueryKey<T, E> {
        QueryKey { key: self, _types: PhantomData }
    }
}

impl fmt::Debug for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut list = f.debug_list();
        for segment in self.0.iter() {
            match segment {
                Segment::Str(s) => list.entry(s),
                Segment::U64(n) => list.entry(n),
                Segment::I64(n) => list.entry(n),
                Segment::Bool(b) => list.entry(b),
                Segment::Bytes(b) => list.entry(b),
            };
        }
        list.finish()
    }
}

/// A [`Key`] tagged with the query's data type `T` and error type `E`.
///
/// Every typed client method takes one, so data read from the cache keeps its type.
pub struct QueryKey<T, E> {
    key: Key,
    _types: PhantomData<fn() -> (T, E)>,
}

impl<T, E> QueryKey<T, E> {
    /// A typed key from its segments.
    pub fn new(segments: Vec<Segment>) -> Self {
        Key::new(segments).typed()
    }

    /// The untyped key, for filters.
    pub fn key(&self) -> &Key {
        &self.key
    }

    /// The segments in order.
    pub fn segments(&self) -> &[Segment] {
        self.key.segments()
    }
}

impl<T, E> Clone for QueryKey<T, E> {
    fn clone(&self) -> Self {
        self.key.clone().typed()
    }
}

impl<T, E> PartialEq for QueryKey<T, E> {
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key
    }
}

impl<T, E> Eq for QueryKey<T, E> {}

impl<T, E> Hash for QueryKey<T, E> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.key.hash(state);
    }
}

impl<T, E> fmt::Debug for QueryKey<T, E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.key.fmt(f)
    }
}

impl<T, E> From<QueryKey<T, E>> for Key {
    fn from(key: QueryKey<T, E>) -> Self {
        key.key
    }
}

impl<T, E> From<&QueryKey<T, E>> for Key {
    fn from(key: &QueryKey<T, E>) -> Self {
        key.key.clone()
    }
}

impl From<&Key> for Key {
    fn from(key: &Key) -> Self {
        key.clone()
    }
}

/// Build a typed [`QueryKey`], with the data and error types inferred from use.
///
/// ```ignore
/// let key: QueryKey<Todo, ApiError> = query_key!["todos", 5u64];
/// ```
#[macro_export]
macro_rules! query_key {
    ($($segment:expr),* $(,)?) => {
        $crate::query::QueryKey::new(::std::vec![$($crate::query::IntoSegment::into_segment($segment)),*])
    };
}

/// Build an untyped [`Key`], for filters such as `invalidate_queries`.
///
/// ```ignore
/// client.invalidate_queries(query_prefix!["todos"]);
/// ```
#[macro_export]
macro_rules! query_prefix {
    ($($segment:expr),* $(,)?) => {
        $crate::query::Key::new(::std::vec![$($crate::query::IntoSegment::into_segment($segment)),*])
    };
}
