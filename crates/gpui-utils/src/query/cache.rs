//! The query cache and query filters.

use std::any::TypeId;
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use parking_lot::Mutex;

use super::client::ClientShared;
use super::key::{Key, QueryKey};
use super::options::QueryOptions;
use super::query::{CachedQuery, ErasedQuery, Query};
use super::types::FetchStatus;

/// TanStack's `QueryTypeFilter`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum QueryTypeFilter {
    /// Every query. The default.
    #[default]
    All,
    /// Queries with an enabled observer.
    Active,
    /// Queries without one.
    Inactive,
}

/// A filter predicate.
pub type QueryPredicate = Arc<dyn Fn(&dyn CachedQuery) -> bool + Send + Sync>;

/// TanStack's `QueryFilters`.
#[derive(Clone, Default)]
pub struct QueryFilters {
    /// Match keys starting with this key, or equal to it with `exact`.
    pub query_key: Option<Key>,
    /// Match the key exactly.
    pub exact: bool,
    /// Active, inactive, or all queries.
    pub query_type: QueryTypeFilter,
    /// Match only stale or only fresh queries.
    pub stale: Option<bool>,
    /// Match a fetch status.
    pub fetch_status: Option<FetchStatus>,
    /// Match with a function.
    pub predicate: Option<QueryPredicate>,
}

impl QueryFilters {
    /// Every query.
    pub fn all() -> Self {
        Self::default()
    }

    /// Queries under `key`.
    pub fn key(key: impl Into<Key>) -> Self {
        Self { query_key: Some(key.into()), ..Self::default() }
    }

    /// Match the key exactly.
    pub fn exact(mut self) -> Self {
        self.exact = true;
        self
    }

    /// Filter by active or inactive.
    pub fn query_type(mut self, query_type: QueryTypeFilter) -> Self {
        self.query_type = query_type;
        self
    }

    /// Filter by staleness.
    pub fn stale(mut self, stale: bool) -> Self {
        self.stale = Some(stale);
        self
    }

    /// Filter by fetch status.
    pub fn fetch_status(mut self, fetch_status: FetchStatus) -> Self {
        self.fetch_status = Some(fetch_status);
        self
    }

    /// Filter with a function.
    pub fn predicate(mut self, f: impl Fn(&dyn CachedQuery) -> bool + Send + Sync + 'static) -> Self {
        self.predicate = Some(Arc::new(f));
        self
    }

    /// TanStack's `matchQuery`.
    pub fn matches(&self, query: &dyn CachedQuery) -> bool {
        if let Some(key) = &self.query_key {
            if self.exact {
                if query.key() != key {
                    return false;
                }
            } else if !query.key().starts_with(key) {
                return false;
            }
        }
        match self.query_type {
            QueryTypeFilter::All => {}
            QueryTypeFilter::Active if !query.is_active() => return false,
            QueryTypeFilter::Inactive if query.is_active() => return false,
            _ => {}
        }
        if let Some(stale) = self.stale
            && query.is_stale() != stale
        {
            return false;
        }
        if let Some(status) = self.fetch_status
            && query.fetch_status() != status
        {
            return false;
        }
        if let Some(predicate) = &self.predicate
            && !predicate(query)
        {
            return false;
        }
        true
    }
}

impl From<Key> for QueryFilters {
    fn from(key: Key) -> Self {
        Self::key(key)
    }
}

impl From<&Key> for QueryFilters {
    fn from(key: &Key) -> Self {
        Self::key(key.clone())
    }
}

impl<T, E> From<&QueryKey<T, E>> for QueryFilters {
    fn from(key: &QueryKey<T, E>) -> Self {
        Self::key(key.key().clone())
    }
}

/// TanStack's `refetchType` for `invalidate_queries`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum RefetchType {
    /// Refetch active queries. The default.
    #[default]
    Active,
    /// Refetch inactive queries.
    Inactive,
    /// Refetch all matching queries.
    All,
    /// Only mark them stale.
    None,
}

/// TanStack's `InvalidateQueryFilters`.
#[derive(Clone, Default)]
pub struct InvalidateQueryFilters {
    /// Which queries to invalidate.
    pub filters: QueryFilters,
    /// Which of them to refetch. `None` falls back to the filters' type, then active.
    pub refetch_type: Option<RefetchType>,
}

impl InvalidateQueryFilters {
    /// Set the refetch type.
    pub fn refetch_type(mut self, refetch_type: RefetchType) -> Self {
        self.refetch_type = Some(refetch_type);
        self
    }
}

impl<F: Into<QueryFilters>> From<F> for InvalidateQueryFilters {
    fn from(filters: F) -> Self {
        Self { filters: filters.into(), refetch_type: None }
    }
}

struct Entry {
    order: u64,
    query: Arc<dyn ErasedQuery>,
}

/// Every query, keyed by key and data type. TanStack's `QueryCache`.
#[derive(Default)]
pub struct QueryCache {
    queries: Mutex<HashMap<(Key, TypeId), Entry>>,
    next: AtomicU64,
}

impl QueryCache {
    pub(crate) fn build<T, E, S>(&self, client: &Arc<ClientShared>, options: &QueryOptions<T, E, S>) -> Arc<Query<T, E>>
    where
        T: Send + Sync + 'static,
        E: Send + Sync + 'static,
    {
        if let Some(query) = self.get(&options.query_key) {
            return query;
        }
        let query = Query::new(client, options);
        let id = (options.query_key.key().clone(), TypeId::of::<(T, E)>());
        let mut queries = self.queries.lock();
        if let Some(existing) = queries.get(&id) {
            // Lost a race with another builder.
            return downcast(existing.query.clone());
        }
        queries.insert(id, Entry { order: self.next.fetch_add(1, Ordering::SeqCst), query: query.clone() });
        query
    }

    /// The query with this key and type.
    pub fn get<T, E>(&self, key: &QueryKey<T, E>) -> Option<Arc<Query<T, E>>>
    where
        T: Send + Sync + 'static,
        E: Send + Sync + 'static,
    {
        let id = (key.key().clone(), TypeId::of::<(T, E)>());
        let query = self.queries.lock().get(&id).map(|entry| entry.query.clone())?;
        Some(downcast(query))
    }

    /// The first query matching `filters`.
    pub fn find(&self, filters: impl Into<QueryFilters>) -> Option<Arc<dyn CachedQuery>> {
        let mut filters = filters.into();
        if filters.query_key.is_some() {
            filters.exact = true;
        }
        self.find_erased(&filters).into_iter().next().map(|query| query as Arc<dyn CachedQuery>)
    }

    /// Every query matching `filters`.
    pub fn find_all(&self, filters: impl Into<QueryFilters>) -> Vec<Arc<dyn CachedQuery>> {
        self.find_erased(&filters.into()).into_iter().map(|query| query as Arc<dyn CachedQuery>).collect()
    }

    pub(crate) fn all(&self) -> Vec<Arc<dyn ErasedQuery>> {
        let queries = self.queries.lock();
        let mut entries: Vec<_> = queries.values().map(|entry| (entry.order, entry.query.clone())).collect();
        drop(queries);
        entries.sort_by_key(|(order, _)| *order);
        entries.into_iter().map(|(_, query)| query).collect()
    }

    pub(crate) fn find_erased(&self, filters: &QueryFilters) -> Vec<Arc<dyn ErasedQuery>> {
        self.all().into_iter().filter(|query| filters.matches(&**query)).collect()
    }

    /// Remove a query if it is still the cached one for its key.
    pub(crate) fn remove(&self, query: &Arc<dyn ErasedQuery>) {
        let removed = {
            let mut queries = self.queries.lock();
            let id = (query.key().clone(), query.types());
            match queries.get(&id) {
                Some(entry) if Arc::ptr_eq(&entry.query, query) => queries.remove(&id),
                _ => None,
            }
        };
        if let Some(entry) = removed {
            entry.query.destroy_erased();
        }
    }

    /// Remove every query.
    pub fn clear(&self) {
        let removed: Vec<_> = self.queries.lock().drain().collect();
        for (_, entry) in removed {
            entry.query.destroy_erased();
        }
    }

    pub(crate) fn on_focus(&self) {
        for query in self.all() {
            query.on_focus_erased();
        }
    }

    pub(crate) fn on_online(&self) {
        for query in self.all() {
            query.on_online_erased();
        }
    }
}

fn downcast<T, E>(query: Arc<dyn ErasedQuery>) -> Arc<Query<T, E>>
where
    T: Send + Sync + 'static,
    E: Send + Sync + 'static,
{
    query.as_any().downcast::<Query<T, E>>().unwrap_or_else(|_| unreachable!("the cache id includes the type id"))
}
